package com.dnklhrzmnn.herbsdownloadmanager.ui

import androidx.compose.ui.text.style.TextAlign
import android.content.ClipData
import android.content.ClipboardManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.FolderOpen
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TriStateCheckbox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.dnklhrzmnn.herbsdownloadmanager.isRunning
import com.dnklhrzmnn.herbsdownloadmanager.core.CoreException
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadDetail
import com.dnklhrzmnn.herbsdownloadmanager.core.TorrentDetailsInfo
import com.dnklhrzmnn.herbsdownloadmanager.core.TorrentFileInfo
import com.dnklhrzmnn.herbsdownloadmanager.core.TorrentInfo
import com.dnklhrzmnn.herbsdownloadmanager.core.bytesText
import com.dnklhrzmnn.herbsdownloadmanager.core.findLinks
import com.dnklhrzmnn.herbsdownloadmanager.t
import com.dnklhrzmnn.herbsdownloadmanager.tn
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

/** A torrent (Part I §19): a magnet link, or a link or file whose path ends in `.torrent` (the core's is_torrent_link). */
fun isTorrentLink(link: String): Boolean {
    val l = link.trim()
    if (l.startsWith("magnet:", ignoreCase = true)) return true
    val path = runCatching { java.net.URI(l).path }.getOrNull() ?: l
    return path.lowercase().endsWith(".torrent")
}

/** A torrent's files as a tree: folders first, each with the files under it. */
internal sealed interface Node {
    val name: String
    val size: ULong
    val files: List<TorrentFileInfo>

    data class Dir(override val name: String, val path: String, val children: List<Node>) : Node {
        override val files get() = children.flatMap { it.files }
        override val size get() = files.sumOf { it.size }
    }

    data class Leaf(val file: TorrentFileInfo) : Node {
        override val name get() = file.path.substringAfterLast('/')
        override val size get() = file.size
        override val files get() = listOf(file)
    }
}

internal fun treeOf(files: List<TorrentFileInfo>, prefix: String = ""): List<Node> {
    val dirs = linkedMapOf<String, MutableList<TorrentFileInfo>>()
    val leaves = mutableListOf<Node>()
    for (f in files) {
        val rest = f.path.removePrefix(prefix)
        val slash = rest.indexOf('/')
        if (slash < 0) leaves += Node.Leaf(f) else dirs.getOrPut(rest.substring(0, slash)) { mutableListOf() } += f
    }
    return dirs.map { (name, under) -> Node.Dir(name, "$prefix$name/", treeOf(under, "$prefix$name/")) } + leaves
}

private fun stateOf(node: Node, chosen: Set<UInt>): ToggleableState {
    val n = node.files.count { it.index in chosen }
    return when (n) {
        0 -> ToggleableState.Off
        node.files.size -> ToggleableState.On
        else -> ToggleableState.Indeterminate
    }
}

/** The file's type as the mockups' tile shows it: its ending in capitals ("MP4"), up to four letters. */
@Composable
private fun TypeTile(name: String) {
    val ext = name.substringAfterLast('.', "").uppercase().take(4)
    Box(
        Modifier.size(width = 30.dp, height = 36.dp).border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(3.dp)),
        contentAlignment = Alignment.Center,
    ) { Text(ext, fontSize = 8.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1) }
}

/**
 * The tree of a torrent's files with checkboxes (the add sheet, and the Files tab while it runs): ▾/▸ opens a folder,
 * a folder's box ticks all of it. `line` is what shows under a name; `bar` a file's or folder's progress.
 */
@Composable
internal fun FileTree(
    nodes: List<Node>, chosen: Set<UInt>, onChoose: (Set<UInt>) -> Unit, depth: Int = 0,
    open: MutableMap<String, Boolean>, line: (Node, Boolean) -> String, bar: ((Node) -> Float?)? = null,
) {
    for (node in nodes) {
        val dir = node as? Node.Dir
        val isOpen = dir != null && open[dir.path] != false
        val state = stateOf(node, chosen)
        val on = state != ToggleableState.Off
        Row(
            Modifier.fillMaxWidth().padding(start = (depth * 24).dp).padding(vertical = 4.dp).testTag("file:${node.name}"),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.width(32.dp), contentAlignment = Alignment.Center) {
                if (dir != null) {
                    val word = if (isOpen) t("torrentUi.closeFolder", "name" to dir.name) else t("torrentUi.openFolder", "name" to dir.name)
                    TipButton(if (isOpen) Icons.Outlined.KeyboardArrowDown else Icons.AutoMirrored.Outlined.KeyboardArrowRight, word, word) { open[dir.path] = !isOpen }
                }
            }
            TriStateCheckbox(state, {
                val ids = node.files.map { it.index }
                onChoose(if (state == ToggleableState.On) chosen - ids.toSet() else chosen + ids)
            }, Modifier.semanticsLabel(t("torrentUi.download", "name" to node.name)))
            Box(Modifier.width(32.dp), contentAlignment = Alignment.Center) { if (dir != null) SmallIcon(Icons.Outlined.Folder) else TypeTile(node.name) }
            Column(Modifier.weight(1f).padding(start = 8.dp)) {
                val name = if (dir != null && !isOpen) t("torrentUi.folderFiles", "name" to dir.name, "files" to tn("torrentUi.fileCount", dir.files.size)) else node.name
                Text(name, style = MaterialTheme.typography.bodyLarge, color = if (on) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant)
                bar?.invoke(node)?.let { f ->
                    LinearProgressIndicator({ f }, Modifier.fillMaxWidth().padding(vertical = 3.dp), color = if (f >= 1f) Done else MaterialTheme.colorScheme.primary, drawStopIndicator = {})
                }
                Secondary(line(node, on))
            }
        }
        HorizontalDivider(Modifier.padding(start = (depth * 24 + 72).dp))
        if (dir != null && isOpen) FileTree(dir.children, chosen, onChoose, depth + 1, open, line, bar)
    }
}

private fun chosenSize(files: List<TorrentFileInfo>, chosen: Set<UInt>) = files.filter { it.index in chosen }.sumOf { it.size }

/** "12 of 14 files · 3.8 GB" under the tree (the core's words). */
private fun chosenLine(files: List<TorrentFileInfo>, chosen: Set<UInt>) =
    tn("torrent.files", files.size, "chosen" to chosen.size, "size" to bytesText(chosenSize(files, chosen)))

/** Whether the torrent gets a folder of its own (several files, or one inside a folder), as the core names it. */
private fun ownFolder(d: TorrentDetailsInfo) = d.files.size > 1 || d.files.any { '/' in it.path }

/**
 * New download for a torrent (Part I §19, layout: torrent-sheet): the link, then "Getting the torrent's details from
 * peers…" while a magnet link waits for one (up to a minute), then the torrent's name and size, its files to tick,
 * Save to, and Cancel · Add to queue · Download.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TorrentSheet(ui: Ui, request: NewRequest, link: String, onLink: (String) -> Unit, onClose: () -> Unit) {
    val model = ui.model
    val ctx = LocalContext.current
    var details by remember { mutableStateOf<TorrentDetailsInfo?>(null) }
    var problem by remember { mutableStateOf<String?>(null) }
    var chosen by remember { mutableStateOf(emptySet<UInt>()) }
    var folder by remember { mutableStateOf(model.saveFolder()) }
    var folderProblem by remember { mutableStateOf<String?>(null) }
    val open = remember { mutableStateMapOf<String, Boolean>() }
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    LaunchedEffect(link) {
        details = null
        problem = null
        val url = link.trim()
        // A magnet link waits for a peer to send the details, up to a minute: off the main thread.
        val read = withContext(Dispatchers.IO) { runCatching { model.core.torrentDetails(url) } }
        read.onSuccess { d -> details = d; chosen = d.files.map { it.index }.toSet() }
        read.onFailure { problem = (it as? CoreException)?.text() ?: it.message.orEmpty() }
    }

    val pickFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        uri ?: return@rememberLauncherForActivityResult
        val path = treeUriToPath(uri)
        when {
            path == null -> folderProblem = t("sheets.onlyPhoneStorage")
            !canWriteIn(path) -> folderProblem = t("sheets.folderNotAllowed", "folder" to folderName(path))
            else -> { folder = path; model.rememberFolder(path) }
        }
    }

    val d = details
    // A new torrent never writes over what's there (Part I §19): said here, before it's added, with what to do (the
    // folder is in the field above it).
    val inUse = d?.let { if (File(folder, it.name).exists()) t("torrentUi.inUseHere", "name" to it.name) else null }
    val ready = d != null && chosen.isNotEmpty() && inUse == null

    fun add(start: Boolean) {
        val det = details ?: return
        val all = chosen.size == det.files.size
        ui.adding {
            runCatching { model.core.addTorrent(det.hash, folder, if (all) null else chosen.sorted(), start && !model.heldForWifi, false) }
                .onFailure { model.showNote((it as? CoreException)?.text() ?: it.message.orEmpty()) }
            if (start && model.heldForWifi) model.showNote(t("model.waitingForWifi"))
            model.refresh()
            onClose()
        }
    }

    ModalBottomSheet(onDismissRequest = onClose, sheetState = sheet) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).imePadding().navigationBarsPadding().padding(horizontal = 20.dp)) {
            Text(t("sheets.title"), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
            if (request.from != null) Secondary(t("sheets.from", "from" to request.from), Modifier.padding(top = 2.dp))
            Spacer(Modifier.padding(4.dp))
            if (d == null) {
                // The whole link, wrapping a line at a time: never cut with "…" (mockups README).
                OutlinedTextField(
                    link, onLink, label = { Text(t("sheets.link")) }, modifier = Modifier.fillMaxWidth().testTag("link"),
                    trailingIcon = {
                        TipButton(Icons.Outlined.ContentPaste, t("sheets.pasteLink"), t("sheets.pasteTip")) {
                            findLinks(clipboardText(ctx)).firstOrNull()?.let(onLink)
                        }
                    },
                )
                Column(Modifier.fillMaxWidth().padding(vertical = 32.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    val p = problem
                    if (p == null) {
                        CircularProgressIndicator(Modifier.size(32.dp))
                        Spacer(Modifier.height(16.dp))
                        if (link.trim().startsWith("magnet:", ignoreCase = true)) {
                            Text(t("torrentUi.gettingDetails"), style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.Center)
                            Secondary(t("torrentUi.upToAMinute"))
                        } else Text(t("torrentUi.reading"), style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.Center)
                    } else Text(p, color = MaterialTheme.colorScheme.error, modifier = Modifier.testTag("torrentProblem"))
                }
            } else {
                Text(d.name, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                Secondary(t("torrentUi.sizeFiles", "size" to bytesText(d.size), "files" to tn("torrentUi.fileCount", d.files.size)))
                HorizontalDivider(Modifier.padding(top = 8.dp))
                FileTree(treeOf(d.files), chosen, { chosen = it }, open = open, line = { node, _ -> bytesText(node.size) })
                Secondary(chosenLine(d.files, chosen), Modifier.padding(top = 8.dp).testTag("chosen"))
                // Why Add to queue and Download are dimmed (the desktop's words).
                if (chosen.isEmpty()) Secondary(t("torrentWindow.noneChosenWhy"), Modifier.testTag("noneChosen"))
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    if (ownFolder(d)) "${folderName(folder)}/${d.name}" else folderName(folder), {}, readOnly = true, label = { Text(t("sheets.saveTo")) },
                    modifier = Modifier.fillMaxWidth().testTag("saveTo"), isError = inUse != null, supportingText = inUse?.let { { Text(it) } },
                    trailingIcon = { TipButton(Icons.Outlined.FolderOpen, t("sheets.chooseFolder"), t("sheets.chooseFolderTip")) { pickFolder.launch(null) } },
                )
            }
            HorizontalDivider(Modifier.padding(top = 16.dp))
            // One row at large text too (narrower padding); if it must wrap, the lines stand 8 dp apart, and the sheet
            // keeps clear of the navigation bar.
            val pad = PaddingValues(horizontal = 14.dp, vertical = 8.dp)
            FlowRow(
                Modifier.fillMaxWidth().padding(vertical = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End), verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                TextButton(onClick = onClose, contentPadding = pad) { Text(t("common.cancel"), color = MaterialTheme.colorScheme.onSurface) }
                OutlinedButton(onClick = { add(false) }, enabled = ready, contentPadding = pad) { Text(t("sheets.addToQueue")) }
                Button(onClick = { add(true) }, enabled = ready, contentPadding = pad) { Text(t("sheets.download")) }
            }
        }
    }
    folderProblem?.let { p -> Notice(t("sheets.cantSaveThere"), p) { folderProblem = null } }
}

// --- A torrent's screen (layout: torrent-files, torrent-options) ------------------------------------------------------

/** A torrent's tabs in place of Connections and Mirrors: Info · Files · Peers · Trackers · Options. */
fun torrentTabNames() = listOf(t("detail.tabs.info"), t("torrentUi.files"), t("torrentUi.peers"), t("torrentUi.trackers"), t("detail.tabs.options"))

@Composable
fun TorrentTab(ui: Ui, d: DownloadDetail, torrent: TorrentInfo, tab: Int) = when (tab) {
    0 -> TorrentInfoTab(ui, d, torrent)
    1 -> TorrentFilesTab(ui, d, torrent)
    2 -> PeersTab(torrent, d.row.status.isRunning)
    3 -> TrackersTab(torrent)
    else -> TorrentOptionsTab(ui, d)
}

/** A side by side run of parts the torrent has, `start until end` of `map`'s parts (the bar joins them into one). */
internal fun haveRuns(map: List<Boolean>): List<IntRange> {
    val runs = mutableListOf<IntRange>()
    var i = 0
    while (i < map.size) {
        if (!map[i]) { i++; continue }
        val start = i
        while (i < map.size && map[i]) i++
        runs += start until i
    }
    return runs
}

/**
 * A torrent's bar (layout: torrent-files): the track, and green where it has the pieces, one part per piece or run of
 * pieces (the core's piece map), as the desktop's Download window draws it.
 */
@Composable
fun PieceMapBar(map: List<Boolean>, modifier: Modifier = Modifier, height: Int = 10) {
    val track = MaterialTheme.colorScheme.surfaceVariant
    // The same shape as SegmentBar's (a round track, square parts), so the bar keeps it once the torrent finishes.
    Canvas(modifier.fillMaxWidth().height(height.dp).testTag("pieceMap")) {
        drawRoundRect(track, cornerRadius = CornerRadius(size.height / 2))
        val part = size.width / map.size.coerceAtLeast(1)
        for (run in haveRuns(map)) {
            // At least a pixel wide, so a lone piece of thousands still shows.
            val x0 = run.first * part
            drawRect(Done, Offset(x0, 0f), Size(maxOf((run.last + 1) * part - x0, 1f), size.height))
        }
    }
}

/**
 * A row of the Info tab: its label over its value, and a button beside some. Every row is at least a button high, so
 * rows with and without one stand 12 dp apart alike (Designer, #369).
 */
@Composable
private fun Field(label: String, value: String, trailing: @Composable (() -> Unit)? = null) {
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("field"), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
            Secondary(label)
            Text(value, style = MaterialTheme.typography.bodyMedium)
        }
        trailing?.invoke()
    }
}

@Composable
private fun CopyButton(text: String, label: String, tip: String, copied: String, ui: Ui) {
    val ctx = LocalContext.current
    TipButton(Icons.Outlined.ContentCopy, label, tip) {
        ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText(label, text))
        ui.model.showNote(copied)
    }
}

@Composable
private fun TorrentInfoTab(ui: Ui, d: DownloadDetail, torrent: TorrentInfo) {
    val row = d.row
    Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp)) {
        Field(t("detail.link"), row.url) { CopyButton(row.url, t("detail.copyLink"), t("detail.copyLinkTip"), t("detail.linkCopied"), ui) }
        Field(t("detail.folder"), folderName(row.folder))
        Field(t("detail.size"), chosenLine(torrent.files, torrent.files.filter { it.chosen }.map { it.index }.toSet()))
        Field(t("torrentUi.hash"), torrent.hash) { CopyButton(torrent.hash, t("torrentUi.copyHash"), t("torrentUi.copyHashTip"), t("torrentUi.hashCopied"), ui) }
        Field(t("torrentUi.pieces"), t("torrentUi.piecesOf", "have" to "%,d".format(torrent.piecesHave.toLong()), "total" to "%,d".format(torrent.pieces.toLong())))
        Field(t("torrentUi.shared"), t("torrentUi.sharedRatio", "bytes" to bytesText(torrent.uploaded), "ratio" to "%.2f".format(torrent.ratio)))
        if (torrent.sharing) {
            // 2 dp over the button's own 4 dp of touch room: the same 12 dp as between the rows.
            OutlinedButton(onClick = { ui.model.core.stopSharing(row.id); ui.model.refresh() }, Modifier.padding(top = 2.dp)) { Text(t("torrentUi.stopSharing")) }
        }
    }
}

@Composable
private fun TorrentFilesTab(ui: Ui, d: DownloadDetail, torrent: TorrentInfo) {
    val open = remember(d.row.id) { mutableStateMapOf<String, Boolean>() }
    val chosen = torrent.files.filter { it.chosen }.map { it.index }.toSet()
    fun fraction(node: Node): Float {
        val size = node.files.sumOf { it.size }
        return if (size == 0uL) 1f else (node.files.sumOf { it.have }.toDouble() / size.toDouble()).toFloat()
    }
    Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 8.dp, vertical = 4.dp)) {
        FileTree(
            treeOf(torrent.files), chosen,
            { now ->
                if (now.isEmpty()) ui.model.showNote(t("torrentUi.oneFileAtLeast"))
                else runCatching { ui.model.core.chooseTorrentFiles(d.row.id, now.sorted()) }
                    .onFailure { ui.model.showNote((it as? CoreException)?.text() ?: it.message.orEmpty()) }
                ui.model.refresh()
            },
            open = open,
            line = { node, on -> if (on) "${bytesText(node.size)} · ${(fraction(node) * 100).toInt()}%" else "${bytesText(node.size)} · ${t("torrentUi.skipped")}" },
            bar = { node -> if (stateOf(node, chosen) == ToggleableState.Off) null else fraction(node) },
        )
    }
}

@Composable
private fun PeersTab(torrent: TorrentInfo, running: Boolean) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp)) {
        if (torrent.peers.isEmpty()) Secondary(t(if (running) "torrentUi.noPeers" else "torrentUi.noPeersNow"), lines = 3)
        for (p in torrent.peers) {
            Column(Modifier.padding(vertical = 6.dp)) {
                Text(p.address, style = MaterialTheme.typography.bodyMedium)
                // Its speeds first: a long client name is cut on a line of its own, never them.
                Secondary("↓ ${bytesText(p.down)}/s · ↑ ${bytesText(p.up)}/s")
                p.client?.takeIf { it.isNotEmpty() }?.let { Secondary(it) }
            }
            HorizontalDivider()
        }
        // librqbit can't reach them yet (Part I §19).
        Secondary(t("torrentUi.encryptedLeftOut"), Modifier.padding(top = 12.dp), lines = 3)
    }
}

@Composable
private fun TrackersTab(torrent: TorrentInfo) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp)) {
        if (torrent.trackers.isEmpty()) Secondary(t("torrentUi.noTrackers"), lines = 3)
        for (address in torrent.trackers) {
            Text(address, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(vertical = 8.dp))
            HorizontalDivider()
        }
    }
}

/** Options for a torrent: the speed limit only; no checksum, and the line saying why (layout: torrent-options). */
@Composable
private fun TorrentOptionsTab(ui: Ui, d: DownloadDetail) {
    val model = ui.model
    val id = d.row.id
    var limitOn by remember(id) { mutableStateOf(d.speedLimit != null) }
    var unit by remember(id) { mutableIntStateOf(if ((d.speedLimit ?: 0uL) >= 1_000_000uL) 1 else 0) }
    var amount by remember(id) { mutableStateOf(d.speedLimit?.let { (it / SPEED_UNITS[unit].second).toString() } ?: "500") }
    fun applyLimit() = model.core.setSpeedLimit(id, if (limitOn) limitBytes(amount, unit) else null)
    Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(t("detail.speedLimit"), Modifier.weight(1f))
            Switch(limitOn, { limitOn = it; applyLimit() }, Modifier.semanticsLabel(t("detail.speedLimit")))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(amount, { amount = it.filter(Char::isDigit); applyLimit() }, singleLine = true, enabled = limitOn, modifier = Modifier.weight(1f),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), label = { Text(t("detail.limitTo")) })
            Choice(t("detail.unit"), SPEED_UNITS[unit].first, SPEED_UNITS.map { it.first }, enabled = limitOn, modifier = Modifier.weight(1f)) { unit = it; applyLimit() }
        }
        Secondary(t("torrentUi.noChecksum"), Modifier.padding(top = 16.dp), lines = 3)
    }
}
