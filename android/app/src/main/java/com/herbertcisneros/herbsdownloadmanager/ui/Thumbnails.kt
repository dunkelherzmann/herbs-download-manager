package com.herbertcisneros.herbsdownloadmanager.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.MediaMetadataRetriever
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.core.FileKind
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.sync.withPermit
import java.io.File

/**
 * Thumbnails in the downloads list (enhancements.md 2026-12-03, Settings ▸ Show Thumbnails): a picture itself, a
 * frame of a video, an audio file's embedded cover. Made off the main thread, small (about the icon's size), and kept
 * in memory by path, size and date, so a file replaced under the same name gets a new one.
 */
object Thumbnails {
    private const val EDGE = 96
    private val cache = object : LruCache<String, Any>(200) {}
    private val NONE = Any()

    private fun key(f: File) = "${f.path}|${f.length()}|${f.lastModified()}"

    /** The thumbnail of a finished file of these kinds, or null when it has none (no picture, unreadable, too big). */
    fun of(path: String, kind: FileKind): Bitmap? {
        val f = File(path)
        if (!f.isFile) return null
        val k = key(f)
        cache.get(k)?.let { return it as? Bitmap }
        val made = runCatching {
            when (kind) {
                FileKind.PICTURES -> picture(f)
                FileKind.VIDEO -> media(f) { it.getFrameAtTime(1_000_000, MediaMetadataRetriever.OPTION_CLOSEST_SYNC) ?: it.frameAtTime }
                FileKind.MUSIC -> media(f) { r -> r.embeddedPicture?.let { decode(it) } }
                else -> null
            }
        }.getOrNull()
        cache.put(k, made ?: NONE)
        return made
    }

    fun has(kind: FileKind) = kind == FileKind.PICTURES || kind == FileKind.VIDEO || kind == FileKind.MUSIC

    private val remoteCache = LruCache<String, Any>(200)
    /** At most three pages' files fetched at once: a page can list dozens. */
    private val fetching = kotlinx.coroutines.sync.Semaphore(3)
    /** A picture bigger than this isn't fetched for its thumbnail (its icon shows). */
    private const val MOST = 15L shl 20

    /**
     * The thumbnail of a file on a page (Found on this page), asked for as the page would: [headers] carry its cookies,
     * Referer and user agent. A picture is fetched (up to 15 MB), a video or song read by Android's media reader, which
     * reads only the parts it needs.
     */
    suspend fun ofUrl(url: String, kind: FileKind, size: Long?, headers: Map<String, String>): Bitmap? {
        remoteCache.get(url)?.let { return it as? Bitmap }
        if (!has(kind) || (kind == FileKind.PICTURES && size != null && size > MOST)) return null
        val made = fetching.withPermit {
            withContext(Dispatchers.IO) {
                runCatching {
                    when (kind) {
                        FileKind.PICTURES -> fetch(url, headers)?.let { decode(it) }
                        FileKind.VIDEO -> remoteMedia(url, headers) { it.getFrameAtTime(1_000_000, MediaMetadataRetriever.OPTION_CLOSEST_SYNC) ?: it.frameAtTime }
                        else -> remoteMedia(url, headers) { r -> r.embeddedPicture?.let { decode(it) } }
                    }
                }.getOrNull()
            }
        }
        remoteCache.put(url, made ?: NONE)
        return made
    }

    private fun fetch(url: String, headers: Map<String, String>): ByteArray? {
        val c = java.net.URL(url).openConnection() as java.net.HttpURLConnection
        try {
            c.connectTimeout = 15_000; c.readTimeout = 20_000
            headers.forEach { (k, v) -> c.setRequestProperty(k, v) }
            if (c.responseCode !in 200..299) return null
            val out = java.io.ByteArrayOutputStream()
            c.inputStream.use { input ->
                val buf = ByteArray(64 shl 10)
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    out.write(buf, 0, n)
                    if (out.size() > MOST) return null
                }
            }
            return out.toByteArray()
        } finally {
            c.disconnect()
        }
    }

    private fun remoteMedia(url: String, headers: Map<String, String>, take: (MediaMetadataRetriever) -> Bitmap?): Bitmap? {
        val r = MediaMetadataRetriever()
        return try {
            r.setDataSource(url, headers)
            take(r)?.let(::shrink)
        } finally {
            runCatching { r.release() }
        }
    }

    /** A file's kind from its name, as the list sorts them (by its type's MIME). */
    fun kindOfName(name: String): FileKind {
        val ext = name.substringAfterLast('.', "").lowercase()
        val mime = android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext).orEmpty()
        return when {
            mime.startsWith("image/") -> FileKind.PICTURES
            mime.startsWith("video/") || ext in setOf("mkv", "webm", "m4v", "mov", "ts") -> FileKind.VIDEO
            mime.startsWith("audio/") || ext in setOf("m4a", "aac", "opus", "flac") -> FileKind.MUSIC
            ext in setOf("zip", "rar", "7z", "gz", "tgz", "xz", "bz2", "tar", "zst") -> FileKind.COMPRESSED
            ext in setOf("apk", "exe", "msi", "dmg", "pkg", "deb", "rpm", "appimage", "xapk") -> FileKind.PROGRAMS
            mime.startsWith("text/") || ext in setOf("pdf", "doc", "docx", "odt", "rtf", "epub", "xls", "xlsx", "ppt", "pptx") -> FileKind.DOCUMENTS
            else -> FileKind.OTHER
        }
    }

    private fun picture(f: File): Bitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(f.path, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        val opts = BitmapFactory.Options().apply { inSampleSize = sample(bounds.outWidth, bounds.outHeight) }
        return BitmapFactory.decodeFile(f.path, opts)?.let(::shrink)
    }

    private fun decode(bytes: ByteArray): Bitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        if (bounds.outWidth <= 0) return null
        val opts = BitmapFactory.Options().apply { inSampleSize = sample(bounds.outWidth, bounds.outHeight) }
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)?.let(::shrink)
    }

    private fun media(f: File, take: (MediaMetadataRetriever) -> Bitmap?): Bitmap? {
        val r = MediaMetadataRetriever()
        return try {
            r.setDataSource(f.path)
            take(r)?.let(::shrink)
        } finally {
            runCatching { r.release() }
        }
    }

    private fun sample(w: Int, h: Int): Int {
        var s = 1
        while (w / (s * 2) >= EDGE && h / (s * 2) >= EDGE) s *= 2
        return s
    }

    /** Cut to a square in the middle, EDGE pixels wide. */
    private fun shrink(b: Bitmap): Bitmap {
        val side = minOf(b.width, b.height)
        val square = Bitmap.createBitmap(b, (b.width - side) / 2, (b.height - side) / 2, side, side)
        return if (side <= EDGE) square else Bitmap.createScaledBitmap(square, EDGE, EDGE, true)
    }
}

/** The row's thumbnail, 40 dp with rounded corners; [fallback] (the file-type icon) until it's made or when there's none. */
@Composable
fun RowThumbnail(path: String, kind: FileKind, fallback: @Composable () -> Unit) {
    val image by produceState<ImageBitmap?>(null, path, kind) {
        value = withContext(Dispatchers.IO) { Thumbnails.of(path, kind)?.asImageBitmap() }
    }
    val now = image
    if (now == null) fallback()
    else Image(now, contentDescription = null, contentScale = ContentScale.Crop,
        modifier = Modifier.size(40.dp).clip(RoundedCornerShape(6.dp)).testTag("thumbnail"))
}
