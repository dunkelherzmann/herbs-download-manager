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
