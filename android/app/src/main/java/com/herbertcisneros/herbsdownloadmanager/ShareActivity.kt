package com.herbertcisneros.herbsdownloadmanager

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import java.io.File

/**
 * Herb's DM in Android's Sharesheet (layout.md, Share) and Open with (Part III §5.1): hands what was shared or opened
 * to the app's own window. One shared link opens in a new web tab there, since some links only work once a browser has
 * opened their page (a site's cookies, a player's token), and the page's media is found from there; several links open
 * Add Links. A web link, a magnet link or a .torrent file opened with the app opens New download.
 */
class ShareActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val main = Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (intent.action == Intent.ACTION_VIEW) {
            val link = openedLink(intent.data)
            if (link != null) startActivity(main.setAction(MainActivity.ACTION_OPEN).putExtra(MainActivity.EXTRA_LINK, link))
            else android.widget.Toast.makeText(this, t("torrentUi.notOpened"), android.widget.Toast.LENGTH_LONG).show()
        } else {
            startActivity(
                main.setAction(MainActivity.ACTION_LINKS)
                    .putStringArrayListExtra(MainActivity.EXTRA_LINKS, ArrayList(MainActivity.sharedLinks(intent)))
                    .putExtra(MainActivity.EXTRA_FROM, t("share.sharedText"))
                    .putExtra(MainActivity.EXTRA_BROWSE, true),
            )
        }
        finish()
    }

    /**
     * The link handed over: a web or magnet link as it is; a .torrent file (a file manager's, a browser's download) copied
     * into the app's cache, since only this activity may read it, and its path given (the core reads a .torrent by path).
     */
    private fun openedLink(uri: Uri?): String? {
        uri ?: return null
        return when (uri.scheme?.lowercase()) {
            "http", "https", "magnet" -> uri.toString()
            "content" -> runCatching { copyTorrent(uri) }.getOrNull()
            else -> null
        }
    }

    private fun copyTorrent(uri: Uri): String? {
        val shown = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        } ?: uri.lastPathSegment
        // Only its last part, ending in .torrent, so the name can't reach outside the folder and the core takes it.
        val name = File(shown ?: "opened").name.ifEmpty { "opened" }.let { if (it.lowercase().endsWith(".torrent")) it else "$it.torrent" }
        // Each copy in a folder of its own: two files of the same name (a browser's "download.torrent") never overwrite
        // each other. Copies older than a day go; the core has read them by then.
        val opened = File(cacheDir, "opened")
        val day = System.currentTimeMillis() - 86_400_000L
        opened.listFiles()?.filter { it.lastModified() < day }?.forEach { it.deleteRecursively() }
        val bytes = contentResolver.openInputStream(uri)?.use { input ->
            // A .torrent is small: anything past 20 MB isn't one, and isn't kept.
            val out = java.io.ByteArrayOutputStream()
            val buf = ByteArray(64 shl 10)
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                out.write(buf, 0, n)
                if (out.size() > MAX_TORRENT) return null
            }
            out.toByteArray()
        } ?: return null
        // Its folder only once it's read: a refused one leaves nothing behind.
        val file = File(File(opened, System.nanoTime().toString()).apply { mkdirs() }, name)
        file.writeBytes(bytes)
        return file.path
    }

    private companion object {
        const val MAX_TORRENT = 20 shl 20
    }
}
