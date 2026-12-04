package com.herbertcisneros.herbsdownloadmanager.ui

import com.herbertcisneros.herbsdownloadmanager.t
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.provider.DocumentsContract
import android.webkit.MimeTypeMap
import android.widget.Toast
import androidx.core.content.FileProvider
import java.io.File

/** A file as a content link other apps may read (through the app's FileProvider). */
fun fileUri(ctx: Context, path: String): Uri =
    FileProvider.getUriForFile(ctx, "${ctx.packageName}.files", File(path))

fun mimeOf(path: String): String =
    MimeTypeMap.getSingleton().getMimeTypeFromExtension(File(path).extension.lowercase()) ?: "application/octet-stream"

/** Opens a finished file in the app the phone uses for its kind, or says no app can. */
fun openFile(ctx: Context, path: String) {
    val intent = Intent(Intent.ACTION_VIEW).setDataAndType(fileUri(ctx, path), mimeOf(path))
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
        ctx.startActivity(intent)
    } catch (_: ActivityNotFoundException) {
        Toast.makeText(ctx, t("files.noApp", "name" to File(path).name), Toast.LENGTH_LONG).show()
    }
}

/** Share Link: a download's address (before, during or after it downloads) to Android's Sharesheet. */
fun shareLink(ctx: Context, url: String, name: String) {
    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, url).putExtra(Intent.EXTRA_SUBJECT, name)
    ctx.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}

/** Share (the desktop's Show in Finder): hands finished files to Android's Sharesheet. */
fun shareFiles(ctx: Context, paths: List<String>) {
    if (paths.isEmpty()) return
    val uris = ArrayList(paths.map { fileUri(ctx, it) })
    val intent = if (uris.size == 1) Intent(Intent.ACTION_SEND).putExtra(Intent.EXTRA_STREAM, uris[0]).setType(mimeOf(paths[0]))
    else Intent(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris).setType("*/*")
    intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    ctx.startActivity(Intent.createChooser(intent, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}

/**
 * The folder Android's folder picker chose, as a path the core can write to: only folders on the phone's own storage
 * ("primary") have one. Null for an SD card or a cloud folder.
 */
fun treeUriToPath(uri: Uri): String? {
    val id = runCatching { DocumentsContract.getTreeDocumentId(uri) }.getOrNull() ?: return null
    val (volume, rel) = id.split(':', limit = 2).let { it[0] to it.getOrElse(1) { "" } }
    if (volume != "primary") return null
    return File(Environment.getExternalStorageDirectory(), rel).path
}

/**
 * A folder's own name, the last part of its path ("Download"): only for one-line rows with no room for the path
 * (Trash, Add Links). Everywhere else folderName() shows where the folder is.
 */
fun shortFolder(path: String): String = File(path.trimEnd('/')).name.ifEmpty { path }

/** A folder's name to show: "Download", or the path under the phone's storage ("Download/Videos"). */
fun folderName(path: String): String {
    val root = Environment.getExternalStorageDirectory().path
    return if (path.startsWith("$root/")) path.removePrefix("$root/") else File(path).name.ifEmpty { path }
}

/** Android lets an app write only in some shared folders (Download, Documents and the media folders): try it. */
fun canWriteIn(path: String): Boolean {
    val dir = File(path)
    if (!dir.exists() && !dir.mkdirs()) return false
    val probe = File(dir, ".hdm-${System.nanoTime()}.tmp")
    return runCatching { probe.writeText(""); probe.delete(); true }.getOrDefault(false)
}
