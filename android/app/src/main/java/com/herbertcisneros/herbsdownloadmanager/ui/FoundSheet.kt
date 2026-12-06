package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.material.icons.filled.Done
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.rememberTooltipState
import androidx.compose.foundation.layout.widthIn
import com.herbertcisneros.herbsdownloadmanager.t
import androidx.compose.material.icons.outlined.Close
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.util.Base64
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.InsertDriveFile
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.outlined.ArrowDropDown
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.herbertcisneros.herbsdownloadmanager.browser.Gecko
import com.herbertcisneros.herbsdownloadmanager.browser.Page
import com.herbertcisneros.herbsdownloadmanager.browser.PageFile
import com.herbertcisneros.herbsdownloadmanager.browser.YouTube
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.URL

/** The desktop list's kinds (popup.js KIND). */
private val KIND get() = mapOf("stream" to t("found.kind.videoStream"), "dash" to t("found.kind.videoStream"),
                                "page-dash" to t("found.kind.video"), "youtube" to t("found.kind.youtube"),
                                "video" to t("found.kind.video"), "audio" to t("found.kind.sound"))
private val STREAMED = setOf("stream", "dash", "page-dash", "youtube")

/** "At least" (popup.html): the smallest file Files on this page shows. */
private val AT_LEAST get() = listOf(0L to t("found.any"), 102_400L to "100 KB", 1_000_000L to "1 MB", 10_000_000L to "10 MB", 50_000_000L to "50 MB",
                              100_000_000L to "100 MB", 500_000_000L to "500 MB", 1_000_000_000L to "1 GB")

/** A listed item's picture and length, made as the page would ask for it (its cookies, the page as Referer). */
private class Preview(val picture: Bitmap?, val seconds: Double?)

/**
 * Found on this page [44]: the desktop extension's list as a bottom sheet that ends at its last line. Played on this
 * page (a card per video or sound the page played or streams: picture, kind badge, name, facts · server, a quality
 * picker for streams, Add to Queue and Download) and Files on this page (a scan of the page: a checkbox per file,
 * name, size · server, the At least filter), with "N selected · Add to Queue · Download" once files are ticked.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FoundSheet(ui: Ui, page: Page, onClose: () -> Unit) {
    val scope = rememberCoroutineScope()
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val picked = remember { mutableStateListOf<String>() }
    val previews = remember { mutableStateMapOf<String, Preview>() }
    val shown = page.foundFiles
    val items = page.foundItems
    val files = page.files.filter { it.url !in page.removed }
    // ✕ on one item: "Removed from the list" with Undo, just above the selection bar, for a few seconds [106].
    var undo by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(undo) { if (undo != null) { kotlinx.coroutines.delay(8000); undo = null } }
    fun remove(key: String) {
        page.removed.add(key)
        picked.remove(key)
        undo = key
    }
    LaunchedEffect(page.url) { page.refreshItems() }

    val starting = remember { mutableStateListOf<String>() }

    fun add(item: JSONObject, start: Boolean, quality: String? = null, format: String = "mp4") = scope.launch {
        // A tab whose page came back (Page.revive) has its tab id again a moment later; the extension names the file
        // by its tab, and adds an item it is handed without one.
        val tab = page.tabId ?: kotlinx.coroutines.withTimeoutOrNull(10_000) {
            while (page.tabId == null) kotlinx.coroutines.delay(200)
            page.tabId
        } ?: -1
        // A YouTube video downloads from its player's own stream: the player must play first (it doesn't by itself on
        // a phone). Starting it takes up to 30 s: a second tap meanwhile adds nothing.
        if (item.optString("kind") == "youtube") {
            if (tab < 0) return@launch
            val key = item.optString("url")
            if (key in starting) return@launch
            starting.add(key)
            ui.model.showNote(t("found.startingPlayer"))
            val playing = try { YouTube.startPlayer(tab, mute = false) } finally { starting.remove(key) }
            if (!playing) {
                ui.model.showNote(t("found.playerFailed"))
                return@launch
            }
        }
        val message = JSONObject().put("type", "add").put("tabId", tab).put("item", item).put("start", start)
        // The format chosen (Part III, Format): MKV, the sound alone as AAC (as the site sent it), or as MP3 (kept
        // as it came when it is MP3, else converted by the app at the sound's own quality, Part I §15).
        when (format) {
            "mkv" -> message.put("mkv", true)
            "aac" -> message.put("soundOnly", true)
            "mp3" -> message.put("mp3", true)
        }
        if (!quality.isNullOrEmpty() && format !in setOf("aac", "mp3")) message.put("quality", quality)
        val answer = Gecko.ask(message, 120) as? JSONObject
        val ok = answer?.optBoolean("ok") == true
        ui.model.refresh()
        // (An add says so itself, with a tick of the phone: Gecko.added.)
        if (!ok) ui.model.showNote(answer?.optString("error")?.ifEmpty { null } ?: t("found.addFailed"))
    }

    // Over the page, below the address row (layout.md [44]): at most 80% of the screen, its list scrolling.
    val most = (androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp * 0.8f).dp
    ModalBottomSheet(onDismissRequest = onClose, sheetState = sheet) {
        Column(Modifier.fillMaxWidth().heightIn(max = most)) {
            // The title and Delete All stay at the top while the list scrolls under them.
            Row(Modifier.padding(horizontal = 20.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(t("found.title", "n" to foundCount(page)), Modifier.weight(1f), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold)
                    // Delete All [106]: every item off this tab's list until Reload or another page, with Undo.
                    TipText(t("found.deleteAll"), t("found.deleteAllTip"),
                            enabled = items.isNotEmpty() || files.isNotEmpty()) {
                        val gone = items.map { Page.foundKey(it) } + files.map { it.url }
                        page.removed.addAll(gone)
                        picked.clear()
                        onClose()
                        ui.model.showNote(t("found.emptied"), t("common.undo")) { page.removed.removeAll(gone.toSet()) }
                    }
            }
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp)) {
                if (items.isNotEmpty()) {
                    Heading(t("found.played"))
                    items.forEach { item -> PlayedCard(page, item, previews, ::add) { remove(Page.foundKey(item)) } }
                }
                if (files.isNotEmpty()) {
                    Row(Modifier.fillMaxWidth().padding(top = 16.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(t("found.files"), Modifier.weight(1f), color = MaterialTheme.colorScheme.primary,
                             style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                        AtLeast(page.minSize) { size ->
                            page.minSize = size
                            page.minSizeKnown = true
                            picked.removeAll { url -> page.files.any { it.url == url && it.size != null && it.size < size.toULong() } }
                            scope.launch { Gecko.ask(JSONObject().put("type", "set-min-size").put("minSize", size), 10) }
                        }
                    }
                    if (shown.isEmpty()) Secondary(t("found.noFiles", "size" to AT_LEAST.first { it.first == page.minSize }.second))
                    shown.forEach { f -> FileRow(page, f, f.url in picked, onRemove = { remove(f.url) }) { on -> if (on) picked.add(f.url) else picked.remove(f.url) } }
                }
                when {
                    items.isNotEmpty() || files.isNotEmpty() -> {}
                    page.scanning -> Secondary(t("found.looking"), Modifier.padding(vertical = 16.dp))
                    else -> Text(t("found.nothing"), Modifier.padding(vertical = 16.dp),
                                 style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Spacer(Modifier.padding(6.dp))
            }
            undo?.let { key ->
                Surface(color = MaterialTheme.colorScheme.inverseSurface, shape = RoundedCornerShape(8.dp), modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp)) {
                    Row(Modifier.padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(t("found.removed"), Modifier.weight(1f), color = MaterialTheme.colorScheme.inverseOnSurface)
                        androidx.compose.material3.TextButton(onClick = { page.removed.remove(key); undo = null }) {
                            Text(t("common.undo"), color = MaterialTheme.colorScheme.inversePrimary)
                        }
                    }
                }
            }
            if (picked.isNotEmpty()) {
                HorizontalDivider()
                Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(t("found.selected", "n" to picked.size), Modifier.weight(1f), style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                    fun addPicked(start: Boolean) {
                        page.files.filter { it.url in picked }.forEach { add(fileItem(it), start) }
                        picked.clear()
                    }
                    OutlinedButton(onClick = { addPicked(false) }, modifier = Modifier.testTag("queue-selected")) { Text(t("found.addToQueue")) }
                    Button(onClick = { addPicked(true) }, modifier = Modifier.testTag("download-selected")) { Text(t("found.download")) }
                }
            }
            // The bubble after Download, and a note when it failed, show here too: the sheet covers the browser's.
            AddedBubble(ui, Modifier.padding(start = 20.dp, bottom = 6.dp))
            NoteSnack(ui, Modifier.padding(horizontal = 4.dp))
        }
    }
}

@Composable
private fun Heading(text: String) =
    Text(text, Modifier.padding(top = 16.dp, bottom = 4.dp), color = MaterialTheme.colorScheme.primary,
         style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)

/** A found file's type badge: its extension (JPG, ZIP…), HLS for a stream, FILE when its name has none. */
internal fun typeBadge(f: PageFile): String = if (f.stream) "HLS"
    else Regex("\\.([a-z0-9]{2,5})$", RegexOption.IGNORE_CASE).find(f.name)?.groupValues?.get(1)?.uppercase() ?: t("found.badge.file")

/** A file a scan found, as the desktop list adds it (popup.js showFound). */
private fun fileItem(f: PageFile) = JSONObject().put("url", f.url).put("name", f.name).put("size", f.size?.toLong() ?: 0)
    .put("kind", if (f.stream) "stream" else "file").put("stream", f.stream).put("found", f.kind)

private fun hostOf(url: String) = runCatching { Uri.parse(url).host }.getOrNull().orEmpty()

/** "2:07", "1:02:03" (popup.js length). */
fun lengthText(seconds: Double?): String {
    if (seconds == null || seconds <= 0) return ""
    val s = Math.round(seconds)
    val (h, m, sec) = Triple(s / 3600, (s % 3600) / 60, s % 60)
    return if (h > 0) "%d:%02d:%02d".format(h, m, sec) else "%d:%02d".format(m, sec)
}

/** "4.0 GB" (popup.js size: thousands, as the desktop list counts). */
fun sizeText(bytes: Long): String {
    if (bytes <= 0) return ""
    val units = listOf("bytes", "KB", "MB", "GB")
    var n = bytes.toDouble()
    var u = 0
    while (n >= 1000 && u < units.size - 1) { n /= 1000; u++ }
    return if (u == 0) "${bytes} bytes" else "%.1f %s".format(n, units[u])
}

/** The item's name in the list (popup.js title, and a stream after its page). */
private fun labelOf(item: JSONObject, page: Page): String {
    val kind = item.optString("kind")
    if (kind == "youtube") return item.optString("title")
    val url = item.optString("url")
    if (kind in STREAMED) return page.title.ifEmpty { hostOf(url) }
    item.optString("name").takeIf { it.isNotEmpty() }?.let { return it }
    val last = Uri.decode(url.substringBefore('?').substringBefore('#').substringAfterLast('/'))
    if (!Regex("\\.[a-z0-9]{2,5}$", RegexOption.IGNORE_CASE).containsMatchIn(last) && page.title.isNotEmpty()) return page.title
    return last.ifEmpty { hostOf(url) }
}

/** The kind's short badge before a name: HLS, DASH, MP4, MP3… (popup.js badge). */
private fun badgeOf(item: JSONObject, label: String): String = when (item.optString("kind")) {
    "stream" -> "HLS"
    "youtube" -> "YOUTUBE"
    "dash", "page-dash" -> "DASH"
    else -> Regex("\\.([a-z0-9]{2,5})$", RegexOption.IGNORE_CASE).find(label)?.groupValues?.get(1)?.uppercase()
        ?: when (item.optString("kind")) { "audio" -> t("found.badge.sound"); "video" -> t("found.badge.video"); else -> t("found.badge.file") }
}

/** The card's facts (popup.js show), then its length once its preview knows it, then its server. */
private fun factsOf(item: JSONObject, preview: Preview?): String {
    val kind = item.optString("kind")
    val qualities = item.optJSONArray("qualities") ?: JSONArray()
    val best = if (qualities.length() > 0) "${qualities.getJSONObject(0).optInt("lines")}p" else ""
    val seconds = item.optDouble("seconds").takeIf { !it.isNaN() && it > 0 } ?: preview?.seconds
    val facts = when (kind) {
        "page-dash" -> listOf(if (item.optBoolean("sound")) t("found.kind.videoSound") else t("found.kind.video"), item.optString("quality"), lengthText(seconds))
        "youtube" -> listOf(KIND["youtube"], item.optString("author"), lengthText(seconds))
        else -> listOf(KIND[kind] ?: t("found.kind.file"), best, lengthText(seconds), sizeText(item.optLong("size")))
    }
    return (facts + hostOf(item.optString("url"))).filterNotNull().filter { it.isNotEmpty() }.joinToString(" · ")
}

@Composable
private fun PlayedCard(page: Page, item: JSONObject, previews: MutableMap<String, Preview>, add: (JSONObject, Boolean, String?, String) -> Unit, onRemove: () -> Unit) {
    val ctx = LocalContext.current
    val key = item.optString("url").ifEmpty { item.optString("manifest").take(200) }
    val label = labelOf(item, page)
    val kind = item.optString("kind")
    val preview = previews[key]
    LaunchedEffect(key) {
        if (key !in previews) previews[key] = withContext(Dispatchers.IO) { runCatching { makePreview(ctx.cacheDir, page, item) }.getOrNull() ?: Preview(null, null) }
    }
    val qualities = item.optJSONArray("qualities") ?: JSONArray()
    val choices = (0 until qualities.length()).map { qualities.getJSONObject(it) }.map { q ->
        val lines = q.optInt("lines")
        val size = q.optLong("size")
        "$lines" to (if (size > 0) "${lines}p · ${sizeText(size)}" else "${lines}p")
    }
    var quality by remember(key) { mutableStateOf(choices.firstOrNull()?.first) }
    // A video's format (Herbert, 2026-12-04): MP4 or MKV, or its sound alone as AAC or MP3, never re-encoded; one it
    // can't have is shown dimmed with the reason. A sound's file has nothing to choose.
    val formats = remember(key, item.optString("audio")) { formatsOf(item) }
    var format by remember(key) { mutableStateOf("mp4") }
    val sound = format == "aac" || format == "mp3"
    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp).testTag("played:$label")) {
        Row(verticalAlignment = Alignment.Top) {
            Box(
                Modifier.size(width = 96.dp, height = 64.dp).clip(RoundedCornerShape(8.dp)).background(MaterialTheme.colorScheme.surfaceVariant),
                contentAlignment = Alignment.Center,
            ) {
                val picture = preview?.picture
                if (picture != null) {
                    Image(picture.asImageBitmap(), contentDescription = t("found.pictureOf", "name" to label), contentScale = ContentScale.Crop,
                          modifier = Modifier.matchParentSize().testTag("picture"))
                } else {
                    Icon(if (kind == "audio") Icons.AutoMirrored.Outlined.PlaylistPlay else Icons.Outlined.PlayArrow, contentDescription = null,
                         tint = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Surface(color = MaterialTheme.colorScheme.secondaryContainer, shape = RoundedCornerShape(4.dp)) {
                        Text(badgeOf(item, label), Modifier.padding(horizontal = 5.dp, vertical = 1.dp), fontSize = 11.sp, fontWeight = FontWeight.Bold,
                             color = MaterialTheme.colorScheme.onSecondaryContainer)
                    }
                    Spacer(Modifier.width(6.dp))
                    Text(label, style = MaterialTheme.typography.bodyLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
                Secondary(factsOf(item, preview), Modifier.padding(top = 4.dp))
            }
            TipButton(Icons.Outlined.Close, t("found.removeLabel", "name" to label), t("found.removeTip"), modifier = Modifier.size(36.dp), onClick = onRemove)
        }
        // The buttons at the same right edge on every card, at their full size; a stream's quality picker at the left
        // in the width left over (a long "2160p · 712.4 MB" squeezed Download into a column of letters).
        // The pickers on their own row when there's a format to choose: with the buttons they don't fit a phone's width.
        val qualityPicker = choices.size > 1 && !sound
        if (formats != null) {
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) {
                    if (qualityPicker) Picker(choices.firstOrNull { it.first == quality }?.second ?: "", choices.map { it.second }, "Quality to download") { i ->
                        quality = choices[i].first
                    }
                }
                Spacer(Modifier.width(8.dp))
                FormatPicker(format, formats) { format = it }
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) {
                if (formats == null && qualityPicker) Picker(choices.firstOrNull { it.first == quality }?.second ?: "", choices.map { it.second }, "Quality to download") { i ->
                    quality = choices[i].first
                }
            }
            Spacer(Modifier.width(8.dp))
            OutlinedButton(onClick = { add(item, false, quality.takeIf { qualityPicker }, format) }) { Text(t("found.addToQueue")) }
            Spacer(Modifier.width(8.dp))
            Button(onClick = { add(item, true, quality.takeIf { qualityPicker }, format) }) { Text(t("found.download")) }
        }
    }
}

/**
 * A file the scan found: its box, its thumbnail (a picture, a video's frame, a song's cover, fetched as the page would)
 * or its type's icon, its type's badge (JPG, ZIP, PDF…) and name, size and server (enhancements.md 2026-12-03).
 */
@Composable
private fun FileRow(page: Page, f: PageFile, checked: Boolean, onRemove: () -> Unit, onCheck: (Boolean) -> Unit) {
    val kind = remember(f.name) { Thumbnails.kindOfName(f.name) }
    val picture by androidx.compose.runtime.produceState<Bitmap?>(null, f.url) {
        if (Thumbnails.has(kind) && !f.stream) value = Thumbnails.ofUrl(f.url, kind, f.size?.toLong(), buildMap {
            Gecko.cookiesFor(f.url).takeIf { it.isNotEmpty() }?.let { put("Cookie", it) }
            if (page.url.startsWith("http")) put("Referer", page.url)
            put("User-Agent", page.userAgent)
        })
    }
    Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).clickable { onCheck(!checked) }.testTag("file:${f.name}"), verticalAlignment = Alignment.CenterVertically) {
        Checkbox(checked, onCheck)
        Box(Modifier.size(40.dp).clip(RoundedCornerShape(6.dp)).background(MaterialTheme.colorScheme.surfaceVariant), contentAlignment = Alignment.Center) {
            val now = picture
            if (now != null) Image(now.asImageBitmap(), contentDescription = t("found.pictureOf", "name" to f.name), contentScale = ContentScale.Crop,
                                   modifier = Modifier.matchParentSize().testTag("file-picture"))
            else Icon(kindIcon(kind), contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(22.dp))
        }
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Surface(color = MaterialTheme.colorScheme.secondaryContainer, shape = RoundedCornerShape(4.dp)) {
                    Text(typeBadge(f), Modifier.padding(horizontal = 5.dp, vertical = 1.dp).testTag("file-type"), fontSize = 11.sp, fontWeight = FontWeight.Bold,
                         color = MaterialTheme.colorScheme.onSecondaryContainer)
                }
                Spacer(Modifier.width(6.dp))
                Text(f.name, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Secondary(listOf(f.size?.let { sizeText(it.toLong()) }.orEmpty(), hostOf(f.url)).filter { it.isNotEmpty() }.joinToString(" · "))
        }
        TipButton(Icons.Outlined.Close, t("found.removeLabel", "name" to f.name), t("found.removeTip"), modifier = Modifier.size(36.dp), onClick = onRemove)
    }
}

/** A text button with a tooltip on long press (Delete All). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TipText(text: String, tip: String, enabled: Boolean, onClick: () -> Unit) =
    androidx.compose.material3.TooltipBox(
        positionProvider = androidx.compose.material3.TooltipDefaults.rememberPlainTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(tip) } },
        state = androidx.compose.material3.rememberTooltipState(),
    ) { androidx.compose.material3.TextButton(onClick = onClick, enabled = enabled, modifier = Modifier.testTag("delete-all")) { Text(text, fontWeight = FontWeight.Bold) } }

@Composable
private fun AtLeast(min: Long, onChoose: (Long) -> Unit) {
    val current = AT_LEAST.firstOrNull { it.first == min }?.second ?: t("found.any")
    Picker(t("found.atLeast", "size" to current), AT_LEAST.map { it.second }, "Smallest file to show") { i -> onChoose(AT_LEAST[i].first) }
}

/** A chip that drops down a list of choices. */
/**
 * A format's name in the Format picker: the extension's words, but the sound alone stays "AAC sound" here, where the
 * extension now says M4A (Herbert, 2026-12-06: only "the extension buttons and text where acc is mentioned to the user").
 */
private fun formatWord(format: String): String = t(if (format == "aac") "found.format.aac" else "extension.format.$format")

/** The formats MP4, MKV, AAC and MP3, each with the reason it can't be had (`null` when it can). */
private val FORMATS = listOf("mp4", "mkv", "aac", "mp3")

/**
 * What a found video can be saved as, as the extension answers its helper's menu (background.js `formatsOf`): a
 * stream is joined into MP4 or MKV, or its sound kept alone as the site sent it (AAC only when it isn't MP3), or as an
 * MP3 (converted by the app when the sound isn't MP3); a whole MP4 file is downloaded, then written again as MKV or its
 * sound (AAC or MP3); any other whole video file is saved as it comes.
 * `null` for a sound or a picture: nothing to choose.
 */
internal fun formatsOf(item: JSONObject): Map<String, String?>? {
    val kind = item.optString("kind")
    if (kind != "video" && kind !in STREAMED && !item.optBoolean("stream")) return null
    val stream = kind in STREAMED || item.optBoolean("stream")
    val whole = !stream && wholeMp4(item)
    val mp3 = stream && item.optString("audio") == "mp3"
    val no = if (stream || whole) null else t("extension.format.wholeFile")
    return mapOf(
        "mp4" to null,
        "mkv" to no,
        "aac" to (no ?: if (mp3) t("extension.format.notAac") else null),
        "mp3" to no,
    )
}

/** Endings of a media file's name, as background.js's `MEDIA_EXT`. */
private val MEDIA_EXT = Regex("""\.(mp4|m4v|webm|mkv|mov|avi|flv|3gp|ogv|mp3|m4a|ogg|oga|opus|flac|wav)$""", RegexOption.IGNORE_CASE)

/**
 * A whole MP4 video file at its own address, as background.js's `wholeMp4`: its name's ending says MP4, or with none
 * its type says nothing else (`extensionFor`). A page's own copy (`pageFile`) is saved as it is.
 */
internal fun wholeMp4(item: JSONObject): Boolean {
    val url = item.optString("url")
    if (item.optString("kind") != "video" || item.optBoolean("pageFile") || !url.matches(Regex("(?i)^https?:.*"))) return false
    // The name from the address as written (a raw space made java.net.URI refuse it, and a .webm passed for MP4).
    val path = url.substringBefore('#').substringBefore('?').substringAfter("://").substringAfter('/', "")
    val last = runCatching { java.net.URLDecoder.decode(path.substringAfterLast('/').replace("+", "%2B"), "UTF-8") }.getOrDefault(path.substringAfterLast('/'))
    val ext = if (MEDIA_EXT.containsMatchIn(last)) last.substringAfterLast('.').lowercase() else {
        val mime = item.optString("mime")
        when {
            "webm" in mime -> "webm"
            "ogg" in mime || "opus" in mime -> "ogg"
            "quicktime" in mime -> "mov"
            else -> "mp4"
        }
    }
    return ext == "mp4" || ext == "m4v"
}

/** The format picker: each format's name, and under a dimmed one why it can't be chosen. */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun FormatPicker(format: String, formats: Map<String, String?>, onPick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        TooltipBox(positionProvider = BelowInside, tooltip = { PlainTooltip { Text(t("found.formatTip")) } }, state = rememberTooltipState()) {
            // One width for every format (the longest's), so the button doesn't resize as the choice changes.
            OutlinedButton(onClick = { open = true }, modifier = Modifier.widthIn(min = 150.dp).testTag("Format to download").semanticsLabel(t("found.formatLabel", "format" to formatWord(format)))) {
                Text(formatWord(format), maxLines = 1)
                Icon(Icons.Outlined.ArrowDropDown, contentDescription = null)
            }
        }
        DropdownMenu(open, { open = false }) {
            FORMATS.forEach { f ->
                val why = formats[f]
                DropdownMenuItem(
                    text = {
                        Column {
                            Text(formatWord(f))
                            if (why != null) Text(why, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    },
                    onClick = { open = false; onPick(f) },
                    enabled = why == null,
                    // The chosen one ticked (design/android/found-format.svg).
                    trailingIcon = if (f == format) { { Icon(Icons.Filled.Done, contentDescription = null) } } else null,
                    modifier = Modifier.testTag("format:$f").widthIn(max = 300.dp),
                )
            }
        }
    }
}

@Composable
private fun Picker(text: String, options: List<String>, label: String, onPick: (Int) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        OutlinedButton(onClick = { open = true }, modifier = Modifier.testTag(label)) {
            Text(text, Modifier.weight(1f, fill = false), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Icon(Icons.Outlined.ArrowDropDown, contentDescription = null)
        }
        DropdownMenu(open, { open = false }) {
            options.forEachIndexed { i, o -> DropdownMenuItem(text = { Text(o) }, onClick = { open = false; onPick(i) }) }
        }
    }
}

/**
 * A listed item's picture and length, asked for as its page would ask (the TikTok preview bug): a video file read by
 * Android's media reader with the site's cookies and the page as Referer; a stream's first picture made by the core
 * (the extension's "preview", with the same cookies); a YouTube video's own picture.
 */
private suspend fun makePreview(cache: File, page: Page, item: JSONObject): Preview? {
    val kind = item.optString("kind")
    val url = item.optString("url")
    when (kind) {
        "youtube" -> {
            val id = item.optString("videoId").ifEmpty { return null }
            val bytes = URL("https://i.ytimg.com/vi/$id/mqdefault.jpg").openStream().use { it.readBytes() }
            return Preview(BitmapFactory.decodeByteArray(bytes, 0, bytes.size), null)
        }
        "video", "audio" -> {
            val headers = buildMap {
                Gecko.cookiesFor(url).takeIf { it.isNotEmpty() }?.let { put("Cookie", it) }
                if (page.url.startsWith("http")) put("Referer", page.url)
                put("User-Agent", page.userAgent)
            }
            return read { setDataSource(url, headers) }
        }
        else -> {
            val tab = page.tabId ?: return null
            val answer = Gecko.ask(JSONObject().put("type", "preview").put("tabId", tab).put("item", item), 30) as? JSONObject ?: return null
            val p = answer.optJSONObject("preview") ?: return null
            val file = File(cache, "preview-${System.nanoTime()}.mp4")
            file.writeBytes(Base64.decode(p.optString("mp4"), Base64.DEFAULT))
            try {
                val made = read { setDataSource(file.path) }
                return Preview(made?.picture, p.optDouble("seconds").takeIf { !it.isNaN() } ?: made?.seconds)
            } finally {
                file.delete()
            }
        }
    }
}

private fun read(open: MediaMetadataRetriever.() -> Unit): Preview? {
    val r = MediaMetadataRetriever()
    return try {
        r.open()
        val seconds = r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toDoubleOrNull()?.div(1000)
        Preview(r.getFrameAtTime(0), seconds)
    } catch (_: Exception) {
        null
    } finally {
        r.release()
    }
}
