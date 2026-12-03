package com.herbertcisneros.herbsdownloadmanager.browser

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.content.Intent
import android.net.Uri
import androidx.core.content.ContextCompat
import com.herbertcisneros.herbsdownloadmanager.AppModel
import org.json.JSONObject
import org.mozilla.geckoview.AllowOrDeny
import org.mozilla.geckoview.Autocomplete
import org.mozilla.geckoview.GeckoResult
import org.mozilla.geckoview.GeckoSession
import org.mozilla.geckoview.GeckoSession.PromptDelegate
import org.mozilla.geckoview.GeckoSession.PromptDelegate.PromptResponse
import org.mozilla.geckoview.StorageController
import org.mozilla.geckoview.TranslationsController

/** A question a page asks (layout.md [77–80, 89]), answered once: the Browse tab shows it while it's open. */
class PagePrompt(val prompt: PromptDelegate.BasePrompt, private val result: GeckoResult<PromptResponse>, val page: Page) {
    private var done = false
    fun answer(response: PromptResponse) {
        if (done) return
        done = true
        if (page.prompt === this) page.prompt = null
        result.complete(response)
    }
    fun dismiss() = answer(prompt.dismiss())
}

/** A link for another app (layout.md [82]): the app's name when the phone tells it, and the link to hand over. */
data class AppLink(val intent: Intent, val app: String?, val uri: String) {
    companion object {
        private val ours = setOf("http", "https", "about", "data", "blob", "file", "resource", "moz-extension", "javascript", "chrome", "view-source")

        fun isForAnApp(uri: String): Boolean {
            val scheme = Uri.parse(uri).scheme?.lowercase() ?: return false
            return scheme !in ours
        }

        private fun intentOf(uri: String): Intent? = runCatching {
            if (uri.startsWith("intent:")) Intent.parseUri(uri, Intent.URI_INTENT_SCHEME) else Intent(Intent.ACTION_VIEW, Uri.parse(uri))
        }.getOrNull()?.apply {
            // A page may only open what any app's link may: no component, no selector.
            addCategory(Intent.CATEGORY_BROWSABLE)
            component = null
            selector = null
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }

        /** The link's app, or null when no app on the phone takes it (its fallback page opens instead, or a note). */
        fun of(ctx: Context, uri: String): AppLink? {
            val intent = intentOf(uri) ?: return null
            val pm = ctx.packageManager
            val info = runCatching { pm.resolveActivity(intent, 0) }.getOrNull()
            if (info == null && intent.`package` == null && fallback(uri) != null) return null
            val name = info?.loadLabel(pm)?.toString()?.takeIf { info.activityInfo?.packageName != "android" }
            return AppLink(intent, name, uri)
        }

        /** An intent: link's page for phones without the app (`S.browser_fallback_url`). */
        fun fallback(uri: String): String? =
            if (!uri.startsWith("intent:")) null
            else runCatching { Intent.parseUri(uri, Intent.URI_INTENT_SCHEME).getStringExtra("browser_fallback_url") }.getOrNull()
                ?.takeIf { it.startsWith("http") }
    }

    /** Open: hands the link to the app; false when no app took it. */
    fun open(ctx: Context): Boolean = runCatching { ctx.startActivity(intent); true }.getOrDefault(false)
}

/** A site asking for a permission (layout.md [91]): what for, and the answer to give Gecko. */
class PermissionAsk(val host: String, val kind: String, val answer: (allow: Boolean, remember: Boolean) -> Unit) {
    val words get() = when (kind) {
        SitePermissions.LOCATION -> "your location"
        SitePermissions.NOTIFICATIONS -> "notifications"
        SitePermissions.CAMERA -> "your camera"
        SitePermissions.MICROPHONE -> "your microphone"
        else -> "your camera and microphone"
    }
}

/** Translating a page (layout.md [71]): from and to, and where it stands. */
data class Translation(val from: String, val to: String, val state: State, val error: String? = null) {
    enum class State { Working, Done, Failed }
}

/** Settings ▸ Browser (layout.md [86–95]), kept with the app's other preferences. */
object BrowserSettings {
    private fun prefs(ctx: Context) = ctx.getSharedPreferences("hdm", Context.MODE_PRIVATE)

    /** The search engines offered [87], with each one's search address. */
    val engines = listOf(
        "Google" to "https://www.google.com/search?q=",
        "DuckDuckGo" to "https://duckduckgo.com/?q=",
        "Bing" to "https://www.bing.com/search?q=",
        "Startpage" to "https://www.startpage.com/do/search?q=",
        "Ecosia" to "https://www.ecosia.org/search?q=",
        "Wikipedia" to "https://en.wikipedia.org/w/index.php?search=",
    )

    fun engine(ctx: Context): String = prefs(ctx).getString("searchEngine", "Google") ?: "Google"
    fun setEngine(ctx: Context, name: String) = prefs(ctx).edit().putString("searchEngine", name).apply()
    fun searchUrl(ctx: Context): String = engines.firstOrNull { it.first == engine(ctx) }?.second ?: engines[0].second

    /** Text size in percent [88], 100 as the phone's. */
    fun textSize(ctx: Context): Int = prefs(ctx).getInt("textSize", 100)
    fun setTextSize(ctx: Context, percent: Int) {
        prefs(ctx).edit().putInt("textSize", percent).apply()
        Gecko.applyTextSize(percent)
    }

    fun savePasswords(ctx: Context): Boolean = prefs(ctx).getBoolean("savePasswords", true)
    fun setSavePasswords(ctx: Context, on: Boolean) = prefs(ctx).edit().putBoolean("savePasswords", on).apply()

    fun httpsOnly(ctx: Context): Boolean = prefs(ctx).getBoolean("httpsOnly", false)
    fun setHttpsOnly(ctx: Context, on: Boolean) = prefs(ctx).edit().putBoolean("httpsOnly", on).apply()

    /** Sites whose passwords are never saved (Never for This Site), and those saved from Browse. */
    fun neverSave(ctx: Context): Set<String> = prefs(ctx).getStringSet("neverSavePasswords", emptySet()) ?: emptySet()
    fun addNeverSave(ctx: Context, site: String) = prefs(ctx).edit().putStringSet("neverSavePasswords", neverSave(ctx) + site).apply()
    fun removeNeverSave(ctx: Context, site: String) = prefs(ctx).edit().putStringSet("neverSavePasswords", neverSave(ctx) - site).apply()
    fun fromBrowse(ctx: Context): Set<String> = prefs(ctx).getStringSet("signInsFromBrowse", emptySet()) ?: emptySet()
    fun markFromBrowse(ctx: Context, site: String) = prefs(ctx).edit().putStringSet("signInsFromBrowse", fromBrowse(ctx) + site).apply()

    /**
     * Delete Browsing Data [95]: cookies and site data, the cache, site permissions and translation languages, as
     * chosen (open tabs are the Ui's). Favorites, sign-ins, History and downloads stay.
     */
    fun deleteData(ctx: Context, cookies: Boolean, cache: Boolean, permissions: Boolean, languages: Boolean): GeckoResult<Void> {
        var flags = 0L
        if (cookies) flags = flags or StorageController.ClearFlags.COOKIES or StorageController.ClearFlags.SITE_DATA or StorageController.ClearFlags.DOM_STORAGES
        if (cache) flags = flags or StorageController.ClearFlags.ALL_CACHES
        if (permissions) SitePermissions.forgetAll(ctx)
        if (languages) TranslationsController.RuntimeTranslation.manageLanguageModel(
            TranslationsController.RuntimeTranslation.ModelManagementOptions.Builder()
                .operation(TranslationsController.RuntimeTranslation.DELETE)
                .operationLevel(TranslationsController.RuntimeTranslation.ALL).build()
        )
        if (flags == 0L) return GeckoResult.fromValue(null)
        Gecko.start(ctx)
        return Gecko.runtime.storageController.clearData(flags)
    }
}

/**
 * Site permissions (layout.md [91, 92]): a site that wants the location, camera, microphone or notifications asks
 * first; an answer kept for the site is used again. Players may start by themselves: muted anywhere, with sound only
 * on a page in sight.
 */
object SitePermissions {
    const val LOCATION = "location"
    const val NOTIFICATIONS = "notifications"
    const val CAMERA = "camera"
    const val MICROPHONE = "microphone"
    const val CAMERA_MICROPHONE = "camera and microphone"

    /** Android's own permission an answer needs, asked when a site is allowed (the Ui asks Android). */
    var askAndroid: ((List<String>, (Boolean) -> Unit) -> Unit)? = null

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("hdm-site-permissions", Context.MODE_PRIVATE)

    /** Every site answered: host → kind → allowed. */
    fun all(ctx: Context): Map<String, Map<String, Boolean>> =
        prefs(ctx).all.mapNotNull { (host, v) -> runCatching { JSONObject(v as String) }.getOrNull()?.let { o -> host to o.keys().asSequence().associateWith { o.getBoolean(it) } } }.toMap()

    fun answered(ctx: Context, host: String, kind: String): Boolean? =
        runCatching { JSONObject(prefs(ctx).getString(host, null) ?: return null) }.getOrNull()?.takeIf { it.has(kind) }?.getBoolean(kind)

    fun remember(ctx: Context, host: String, kind: String, allow: Boolean) {
        val o = runCatching { JSONObject(prefs(ctx).getString(host, "{}")!!) }.getOrDefault(JSONObject())
        prefs(ctx).edit().putString(host, o.put(kind, allow).toString()).apply()
    }

    /** ✕ on a site in Settings: forgotten (Undo puts its answers back). */
    fun forget(ctx: Context, host: String): String? = prefs(ctx).getString(host, null).also { prefs(ctx).edit().remove(host).apply() }
    fun restore(ctx: Context, host: String, saved: String) = prefs(ctx).edit().putString(host, saved).apply()
    fun forgetAll(ctx: Context) = prefs(ctx).edit().clear().apply()

    private val phonePermissions: Map<String, List<String>> = mapOf(
        LOCATION to listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION),
        CAMERA to listOf(Manifest.permission.CAMERA),
        MICROPHONE to listOf(Manifest.permission.RECORD_AUDIO),
        CAMERA_MICROPHONE to listOf(Manifest.permission.CAMERA, Manifest.permission.RECORD_AUDIO),
    )

    /** Asks the site's question (or answers it from what was kept), then Android's own permission when allowed. */
    private fun ask(page: Page, uri: String, kind: String, answer: (Boolean) -> Unit) {
        val host = Uri.parse(uri).host
        if (page.hidden || host == null) return answer(false)
        val ctx = page.context
        val kept = if (page.incognito) null else answered(ctx, host, kind)
        fun withAndroid(allow: Boolean) {
            val needed = phonePermissions[kind].orEmpty().filter { ContextCompat.checkSelfPermission(ctx, it) != PackageManager.PERMISSION_GRANTED }
            val ask = askAndroid
            if (!allow || needed.isEmpty() || ask == null) return answer(allow)
            ask(needed) { granted -> answer(granted) }
        }
        if (kept != null) return withAndroid(kept)
        page.permission = PermissionAsk(host, kind) { allow, keep ->
            page.permission = null
            if (keep && !page.incognito) remember(ctx, host, kind, allow)
            withAndroid(allow)
        }
    }

    fun delegate(page: Page) = object : GeckoSession.PermissionDelegate {
        override fun onContentPermissionRequest(session: GeckoSession, perm: GeckoSession.PermissionDelegate.ContentPermission): GeckoResult<Int> {
            val allow = GeckoSession.PermissionDelegate.ContentPermission.VALUE_ALLOW
            val deny = GeckoSession.PermissionDelegate.ContentPermission.VALUE_DENY
            val kind = when (perm.permission) {
                GeckoSession.PermissionDelegate.PERMISSION_AUTOPLAY_INAUDIBLE -> return GeckoResult.fromValue(allow)
                GeckoSession.PermissionDelegate.PERMISSION_AUTOPLAY_AUDIBLE -> return GeckoResult.fromValue(if (page.hidden) deny else allow)
                GeckoSession.PermissionDelegate.PERMISSION_GEOLOCATION -> LOCATION
                GeckoSession.PermissionDelegate.PERMISSION_DESKTOP_NOTIFICATION -> NOTIFICATIONS
                else -> return GeckoResult.fromValue(deny)
            }
            val result = GeckoResult<Int>()
            ask(page, perm.uri, kind) { result.complete(if (it) allow else deny) }
            return result
        }

        override fun onMediaPermissionRequest(
            session: GeckoSession, uri: String,
            video: Array<out GeckoSession.PermissionDelegate.MediaSource>?, audio: Array<out GeckoSession.PermissionDelegate.MediaSource>?,
            callback: GeckoSession.PermissionDelegate.MediaCallback,
        ) {
            val kind = when {
                !video.isNullOrEmpty() && !audio.isNullOrEmpty() -> CAMERA_MICROPHONE
                !video.isNullOrEmpty() -> CAMERA
                !audio.isNullOrEmpty() -> MICROPHONE
                else -> return callback.reject()
            }
            ask(page, uri, kind) { allow -> if (allow) callback.grant(video?.firstOrNull(), audio?.firstOrNull()) else callback.reject() }
        }

        override fun onAndroidPermissionsRequest(session: GeckoSession, permissions: Array<out String>?, callback: GeckoSession.PermissionDelegate.Callback) {
            val ask = askAndroid
            if (permissions.isNullOrEmpty() || ask == null) return callback.reject()
            ask(permissions.toList()) { if (it) callback.grant() else callback.reject() }
        }
    }
}

/** The app's Sign-ins as Gecko's login store: Browse fills saved passwords on their sites once Sign-ins are unlocked [89]. */
object Logins : Autocomplete.StorageDelegate {
    lateinit var context: Context

    private fun model() = runCatching { AppModel.get(context) }.getOrNull()

    override fun onLoginFetch(domain: String): GeckoResult<Array<Autocomplete.LoginEntry>> {
        val rows = runCatching { model()?.core?.signIns() }.getOrNull().orEmpty()
        val host = domain.removePrefix("www.")
        val logins = rows.filter { r -> r.password != null && r.user.isNotEmpty() && siteHost(r.site).removePrefix("www.") == host }.map { r ->
            Autocomplete.LoginEntry.Builder().guid(r.site).origin(origin(r.site)).formActionOrigin(origin(r.site))
                .username(r.user).password(r.password!!).build()
        }
        return GeckoResult.fromValue(logins.toTypedArray())
    }

    /** A sign-in's site as an origin ("https://example.org"). */
    fun origin(site: String) = if (site.contains("://")) site.substringBefore('/', site).let { Uri.parse(site).let { u -> "${u.scheme}://${u.host}" } } else "https://$site"
    fun siteHost(site: String) = (if (site.contains("://")) Uri.parse(site).host else site.substringBefore('/')).orEmpty()
}

/** The page's own questions, translation and sharing (layout.md [71, 77–80, 89]). */
internal fun Page.installFeatures() {
    val page = this
    session.promptDelegate = object : PromptDelegate {
        private fun ask(p: PromptDelegate.BasePrompt): GeckoResult<PromptResponse> {
            if (hidden) return GeckoResult.fromValue(p.dismiss())
            val result = GeckoResult<PromptResponse>()
            prompt?.dismiss()
            prompt = PagePrompt(p, result, page)
            return result
        }
        private fun box(p: PromptDelegate.BasePrompt): GeckoResult<PromptResponse> {
            if (quiet) return GeckoResult.fromValue(p.dismiss())
            dialogs++
            return ask(p)
        }
        override fun onAlertPrompt(session: GeckoSession, prompt: PromptDelegate.AlertPrompt) = box(prompt)
        override fun onButtonPrompt(session: GeckoSession, prompt: PromptDelegate.ButtonPrompt) = box(prompt)
        override fun onTextPrompt(session: GeckoSession, prompt: PromptDelegate.TextPrompt) = box(prompt)
        override fun onAuthPrompt(session: GeckoSession, prompt: PromptDelegate.AuthPrompt) = ask(prompt)
        override fun onChoicePrompt(session: GeckoSession, prompt: PromptDelegate.ChoicePrompt) = ask(prompt)
        override fun onDateTimePrompt(session: GeckoSession, prompt: PromptDelegate.DateTimePrompt) = ask(prompt)
        override fun onColorPrompt(session: GeckoSession, prompt: PromptDelegate.ColorPrompt) = ask(prompt)
        override fun onFilePrompt(session: GeckoSession, prompt: PromptDelegate.FilePrompt) = ask(prompt)
        // Pop-ups a page opens by itself stay blocked [60].
        override fun onPopupPrompt(session: GeckoSession, prompt: PromptDelegate.PopupPrompt): GeckoResult<PromptResponse> =
            GeckoResult.fromValue(prompt.confirm(AllowOrDeny.DENY))
        override fun onBeforeUnloadPrompt(session: GeckoSession, prompt: PromptDelegate.BeforeUnloadPrompt): GeckoResult<PromptResponse> =
            GeckoResult.fromValue(prompt.confirm(AllowOrDeny.ALLOW))
        override fun onSharePrompt(session: GeckoSession, prompt: PromptDelegate.SharePrompt): GeckoResult<PromptResponse> {
            val text = listOfNotNull(prompt.text, prompt.uri).joinToString("\n")
            val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text).putExtra(Intent.EXTRA_SUBJECT, prompt.title)
            context.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            return GeckoResult.fromValue(prompt.confirm(PromptDelegate.SharePrompt.Result.SUCCESS))
        }
        // A page's sign-in form, once sent: "Save password for SITE?" [89], unless saving is off, incognito, or never.
        override fun onLoginSave(session: GeckoSession, request: PromptDelegate.AutocompleteRequest<Autocomplete.LoginSaveOption>): GeckoResult<PromptResponse> {
            val host = Uri.parse(url).host.orEmpty()
            if (incognito || !BrowserSettings.savePasswords(context) || host in BrowserSettings.neverSave(context)) return GeckoResult.fromValue(request.dismiss())
            return ask(request)
        }
        override fun onLoginSelect(session: GeckoSession, request: PromptDelegate.AutocompleteRequest<Autocomplete.LoginSelectOption>): GeckoResult<PromptResponse> =
            if (request.options.size == 1) GeckoResult.fromValue(request.confirm(request.options[0])) else ask(request)
    }
    session.translationsSessionDelegate = object : TranslationsController.SessionTranslation.Delegate {
        override fun onTranslationStateChange(session: GeckoSession, state: TranslationsController.SessionTranslation.TranslationState?) {
            state?.detectedLanguages?.docLangTag?.let { pageLanguage = it }
            val now = translation ?: return
            when {
                state?.error != null -> translation = now.copy(state = Translation.State.Failed, error = state.error)
                state?.requestedTranslationPair != null && state.isEngineReady == true -> translation = now.copy(state = Translation.State.Done)
            }
        }
    }
}

/** Translate [71]: the page from `from` to `to`, downloading the language once. */
fun Page.translate(from: String, to: String) {
    translation = Translation(from, to, Translation.State.Working)
    val options = TranslationsController.SessionTranslation.TranslationOptions.Builder().downloadModel(true).build()
    val pair = TranslationsController.SessionTranslation.TranslationPair(from, to)
    session.sessionTranslation?.translate(pair, options)?.accept({ translation = translation?.copy(state = Translation.State.Done) },
        { e -> translation = translation?.copy(state = Translation.State.Failed, error = e?.message) })
        ?: run { translation = translation?.copy(state = Translation.State.Failed, error = "This page can't be translated") }
}

/** Show Original [71]. */
fun Page.showOriginal() {
    session.sessionTranslation?.restoreOriginalPage()
    translation = null
}
