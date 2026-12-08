package com.herbertcisneros.herbsdownloadmanager

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Log
import com.herbertcisneros.herbsdownloadmanager.core.NewSignIn
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The cookies and address a page gave its downloads, per site, kept between sessions so a download resumed after the
 * app restarts still gets in (SPECIFICATION.md Part III). No user names or passwords: those are the phone's password
 * manager's, and a server's login is asked for each session. They're kept in `site-cookies` in the app's own storage,
 * encrypted (AES-GCM) under a key of the phone's keystore that never leaves it. Incognito pages' cookies never come here.
 */
object SiteCookies {
    private const val TAG = "SiteCookies"
    private const val ALIAS = "hdm-site-cookies"
    private const val FILE = "site-cookies"
    private val lock = Any()

    private fun file(model: AppModel) = File(model.dataDir, FILE)

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256).build()
        )
        return gen.generateKey()
    }

    /** site → (cookies, referer), as last saved. A file that can't be read (a new phone, a key gone) is none. */
    private fun read(model: AppModel): MutableMap<String, Pair<String, String>> {
        val f = file(model)
        if (!f.exists()) return mutableMapOf()
        return runCatching {
            val bytes = f.readBytes()
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, 12))
            val list = JSONArray(String(cipher.doFinal(bytes, 12, bytes.size - 12)))
            (0 until list.length()).map { list.getJSONObject(it) }
                .associateTo(mutableMapOf()) { it.getString("site") to (it.getString("cookies") to it.optString("referer")) }
        }.getOrElse { Log.w(TAG, "the kept cookies can't be read: ${it.javaClass.simpleName}"); mutableMapOf() }
    }

    /** Whether they were saved. */
    private fun write(model: AppModel, sites: Map<String, Pair<String, String>>): Boolean {
        val list = JSONArray()
        for ((site, v) in sites.toSortedMap()) list.put(JSONObject().put("site", site).put("cookies", v.first).put("referer", v.second))
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val sealed = cipher.iv + cipher.doFinal(list.toString().toByteArray())
        val tmp = File(model.dataDir, "$FILE.tmp")
        tmp.writeBytes(sealed)
        if (tmp.renameTo(file(model))) return true
        Log.w(TAG, "the kept cookies weren't saved")
        tmp.delete()
        return false
    }

    /** Keeps a page's cookies for the sites of `urls` (replacing older ones) and hands them to this session's downloads. */
    fun keep(model: AppModel, urls: List<String>, cookies: String, referer: String) {
        if (cookies.isBlank()) return
        val sites = urls.map { com.herbertcisneros.herbsdownloadmanager.core.siteOf(it) }.filter { it.isNotEmpty() }.distinct()
        if (sites.isEmpty()) return
        runCatching {
            synchronized(lock) {
                val all = read(model)
                for (site in sites) all[site] = cookies to referer
                write(model, all)
            }
        }.onFailure { Log.w(TAG, "the page's cookies weren't kept: ${it.javaClass.simpleName}") }
    }

    /**
     * As the app starts: the kept cookies go to this session's downloads. Site logins an earlier build saved in
     * `sign-ins.json` keep their cookies and lose their passwords (bugs.md 2026-12-08), said once; encrypted ones can't be
     * read without the Administrator Password they had, so they go whole.
     */
    fun restore(model: AppModel) {
        runCatching {
            synchronized(lock) {
                val all = read(model)
                val old = File(model.dataDir, "sign-ins.json")
                if (old.exists()) {
                    runCatching {
                        val sites = JSONObject(old.readText()).optJSONArray("sites") ?: JSONArray()
                        for (i in 0 until sites.length()) {
                            val s = sites.getJSONObject(i)
                            val cookies = s.optJSONObject("secret")?.optJSONObject("plain")?.optString("cookies").orEmpty()
                            if (cookies.isNotBlank()) all.putIfAbsent(s.getString("site"), cookies to s.optString("referer"))
                        }
                    }.onFailure { Log.w(TAG, "the old site logins can't be read: ${it.javaClass.simpleName}") }
                    // The old file goes only once its cookies are kept: otherwise the next start tries again.
                    if (all.isEmpty() || write(model, all)) {
                        old.delete()
                        com.herbertcisneros.herbsdownloadmanager.browser.BrowserSettings.forgetSignInMarks(model.ctx)
                        model.showNote(t("signIns.gone"))
                    }
                }
                for ((site, v) in all) model.core.useSignInForSession(NewSignIn(site, "", "", v.first, v.second))
            }
        }.onFailure { Log.w(TAG, "the kept cookies weren't restored: ${it.javaClass.simpleName}") }
    }

    /** Delete Browsing Data ▸ Cookies: downloads keep none either (this session's go when the app quits). */
    fun forget(model: AppModel) = synchronized(lock) { file(model).delete() }
}
