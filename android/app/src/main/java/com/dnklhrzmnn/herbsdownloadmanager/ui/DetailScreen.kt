package com.dnklhrzmnn.herbsdownloadmanager.ui

import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.DisposableEffect
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadRow
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadStatus
import androidx.compose.foundation.layout.Box
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.selection.selectable
import androidx.compose.ui.draw.alpha
import androidx.compose.material3.ListItem
import androidx.compose.material3.Button
import com.dnklhrzmnn.herbsdownloadmanager.core.proxyOf
import com.dnklhrzmnn.herbsdownloadmanager.core.proxyParts
import androidx.compose.material3.Icon
import android.content.ClipData
import android.content.ClipboardManager
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.ui.platform.testTag
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.PlaylistRemove
import androidx.compose.material.icons.outlined.DeleteForever
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Pause
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Remove
import androidx.compose.material.icons.outlined.RestartAlt
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PrimaryScrollableTabRow
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.dnklhrzmnn.herbsdownloadmanager.core.ChecksumAlgorithm
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadDetail
import com.dnklhrzmnn.herbsdownloadmanager.core.bytesText
import com.dnklhrzmnn.herbsdownloadmanager.core.checksumAlgorithmOf
import com.dnklhrzmnn.herbsdownloadmanager.isFailed
import com.dnklhrzmnn.herbsdownloadmanager.isFinished
import com.dnklhrzmnn.herbsdownloadmanager.isPaused
import com.dnklhrzmnn.herbsdownloadmanager.isRunning
import com.dnklhrzmnn.herbsdownloadmanager.isWaiting
import com.dnklhrzmnn.herbsdownloadmanager.t
import com.dnklhrzmnn.herbsdownloadmanager.tn
import kotlinx.coroutines.delay
import java.io.File
import java.text.DateFormat
import java.util.Date

private fun tabNames() = listOf(t("detail.tabs.info"), t("detail.tabs.connections"), t("detail.tabs.mirrors"), t("detail.tabs.options"))

/** A download's own screen (layout.md): bar of segments, figures, its row of commands and four tabs. */
@Composable
fun DetailScreen(ui: Ui, id: ULong) {
    val model = ui.model
    val ctx = LocalContext.current
    var detail by remember { mutableStateOf(model.core.detail(id)) }
    var tab by remember { mutableIntStateOf(model.detailTab) }
    // A torrent's own figures and tabs (Part I §19): Files, Peers and Trackers in place of Connections and Mirrors.
    var torrent by remember { mutableStateOf(model.core.torrent(id)) }
    LaunchedEffect(id) {
        while (true) {
            detail = model.core.detail(id)
            torrent = model.core.torrent(id)
            delay(500)
        }
    }
    val d = detail ?: run {
        // Removed meanwhile (Delete from ☰ ▸ Tasks): back to the list.
        LaunchedEffect(Unit) { ui.back() }
        return
    }
    val row = d.row
    TabScaffold(ui, row.name, stateText(row, torrent?.sharing == true), foot = {
        CommandRow {
            when {
                row.status.isRunning || row.status.isWaiting -> Command(Icons.Outlined.Pause, t("detail.pause")) { ui.pause(listOf(id)) }
                else -> Command(Icons.Outlined.PlayArrow, t("detail.resume"), row.status.isPaused || row.status.isFailed) { model.resume(listOf(id)) }
            }
            Command(Icons.Outlined.RestartAlt, t("detail.restart")) { ui.ask = Ask.Restart(listOf(id)) }
            Command(Icons.Outlined.Share, t("common.share"), row.status.isFinished && row.path?.let { File(it).exists() } == true) { shareFiles(ctx, listOfNotNull(row.path)) }
            Command(Icons.Outlined.PlaylistRemove, t("common.remove")) { ui.ask = Ask.Remove(listOf(id)) }
            Command(Icons.Outlined.Delete, t("detail.trash")) { ui.ask = Ask.Trash(listOf(id)) }
            Command(Icons.Outlined.DeleteForever, t("common.delete")) { ui.ask = Ask.Delete(listOf(id)) }
        }
    }) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            Column(Modifier.padding(horizontal = 16.dp)) {
                // A torrent draws the pieces it has, like the desktop's Download window (torrent-files mockup).
                val map = torrent?.pieceMap?.takeIf { it.isNotEmpty() && !row.status.isFinished }
                if (map != null) PieceMapBar(map, Modifier.padding(vertical = 8.dp), height = 10)
                else SegmentBar(d.segments, row.size, row.fraction ?: if (row.status.isFinished) 1.0 else null, Modifier.padding(vertical = 8.dp), height = 10)
                // The mockup's figures: the percentage large, the sizes and (while it runs) speed and time left beside it.
                Row(verticalAlignment = Alignment.CenterVertically) {
                    row.fraction?.let {
                        Text("${(it * 100).toInt()}%", style = MaterialTheme.typography.headlineLarge, fontWeight = FontWeight.Bold)
                        Spacer(Modifier.width(12.dp))
                    }
                    Column {
                        Text(row.sizeText, style = MaterialTheme.typography.titleMedium)
                        // A torrent's speeds are on its own line below, so its figures don't say a second one.
                        val speed = row.speedText.takeIf { torrent == null }
                        if (row.status.isRunning) Secondary(listOfNotNull(speed, timeLeft(row)).filter { it.isNotEmpty() }.joinToString(" · "))
                        torrent?.line?.takeIf { it.isNotEmpty() }?.let { PartsText(it, MaterialTheme.typography.bodySmall, MaterialTheme.colorScheme.onSurfaceVariant) }
                    }
                }
                if (row.status.isFailed) Secondary(row.statusText, color = MaterialTheme.colorScheme.error)
            }
            PrimaryScrollableTabRow(selectedTabIndex = tab, edgePadding = 0.dp, minTabWidth = 72.dp) {
                (if (torrent != null) torrentTabNames() else tabNames()).forEachIndexed { i, title ->
                    Tab(
                        selected = tab == i, onClick = { tab = i; model.detailTab = i },
                        selectedContentColor = MaterialTheme.colorScheme.primary, unselectedContentColor = MaterialTheme.colorScheme.onSurfaceVariant,
                        text = { Text(title, maxLines = 1, softWrap = false) })
                }
            }
            val tor = torrent
            if (tor != null) TorrentTab(ui, d, tor, tab)
            else when (tab) {
                0 -> InfoTab(ui, d)
                1 -> ConnectionsTab(ui, d)
                2 -> MirrorsTab(ui, d)
                else -> OptionsTab(ui, d)
            }
        }
    }
}

@Composable
private fun Field(label: String, value: String, trailing: @Composable (() -> Unit)? = null) {
    Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Secondary(label)
            Text(value, style = MaterialTheme.typography.bodyMedium)
        }
        trailing?.invoke()
    }
}

private fun dateText(seconds: ULong?): String =
    seconds?.let { DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT, java.util.Locale.forLanguageTag(com.dnklhrzmnn.herbsdownloadmanager.Words.code)).format(Date(it.toLong() * 1000)) } ?: "—"

@Composable
private fun InfoTab(ui: Ui, d: DownloadDetail) {
    val row = d.row
    Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp)) {
        if (row.status.isFinished && row.path?.let { File(it).exists() } != true) {
            Text(t("detail.fileGone"), color = MaterialTheme.colorScheme.error)
        }
        // Copy link sits here, by the link (enhancements.md 2026-12-08: the bottom row gave its place to Remove).
        Field(t("detail.link"), row.url) {
            val ctx = LocalContext.current
            TipButton(Icons.Outlined.ContentCopy, t("detail.copyLink"), t("detail.copyLinkTip")) {
                ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Link", row.url))
                ui.model.showNote(t("detail.linkCopied"))
            }
        }
        Field(t("detail.folder"), folderName(row.folder))
        val total = row.size?.let { bytesText(it) } ?: t("detail.unknown")
        Field(t("detail.size"), if (row.resumable) t("detail.sizeResumable", "size" to total) else t("detail.sizeNoResume", "size" to total))
        Field(t("detail.addedFinished"), "${dateText(row.added)} · ${dateText(row.finished)}")
        // The checksum and its result, "none" until one is set (layout.md).
        Field(t("detail.checksum"), listOfNotNull(
            if (d.checksumAlgorithm == null) t("detail.none") else listOfNotNull(d.checksumAlgorithm?.title(), d.checksumValue).joinToString(" "),
            d.verified,
        ).joinToString(" · "))
        Field(t("detail.note"), row.note.ifEmpty { t("detail.none") }) {
            TipButton(Icons.Outlined.Edit, t("detail.editNote"), t("detail.editNoteTip")) { ui.ask = Ask.Note(row.id) }
        }
        if (row.status.isFinished) ArchiveField(ui, row)
    }
}

/**
 * The Archive row at the end of Info (§20; gd3-features P2 and P4): "Zip · not unpacked" with a tonal Unpack at its end,
 * "Unpacking 45%" over a slim bar meanwhile (no Unpack), "Unpacked into Photos" after, or why it failed, in red.
 */
@Composable
private fun ArchiveField(ui: Ui, row: DownloadRow) {
    val kind = com.dnklhrzmnn.herbsdownloadmanager.core.archiveKind(row.name) ?: return
    val percent = row.unpackPercent
    val folder = row.unpacked?.let { File(it).name }
    // Whether Unpack can run reads the disk (a torrent's folder may be big): asked off the main thread, again
    // whenever the row's state changes, never while composing.
    val canUnpack by androidx.compose.runtime.produceState(false, row.id, row.statusText, row.unpacked, row.unpackFailed, percent) {
        value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { ui.model.core.canUnpack(row.id) }
    }
    Row(Modifier.fillMaxWidth().padding(vertical = 6.dp).testTag("archive-field"), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Secondary(t("unpackUi.archive"))
            when {
                percent != null -> {
                    Text(row.statusText, style = MaterialTheme.typography.bodyMedium)
                    androidx.compose.material3.LinearProgressIndicator(
                        progress = { percent.toFloat() / 100f }, drawStopIndicator = {}, gapSize = 0.dp,
                        modifier = Modifier.fillMaxWidth().padding(top = 6.dp).height(4.dp),
                    )
                }
                folder != null && File(row.unpacked!!).exists() -> Text(t("unpackUi.unpackedInto", "folder" to folder), style = MaterialTheme.typography.bodyMedium)
                row.unpackFailed -> Text(unpackFailure(row), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error)
                else -> Text(t("unpackUi.notUnpacked", "kind" to kind), style = MaterialTheme.typography.bodyMedium)
            }
        }
        if (percent == null && (folder == null || !File(row.unpacked!!).exists()) && canUnpack) {
            androidx.compose.material3.FilledTonalButton(onClick = { ui.unpack(row.id) },
                // 48 dp at any font size (a 40 dp button grew only to 43 at 1.3; design.md 16).
                modifier = Modifier.padding(start = 12.dp).heightIn(min = 48.dp).testTag("unpack-button")) {
                Text(t("unpackUi.unpack"))
            }
        }
    }
}

@Composable
private fun ConnectionsTab(ui: Ui, d: DownloadDetail) {
    val row = d.row
    val model = ui.model
    Column(Modifier.padding(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            // Auto speed-up's line while it decides the number (P22): how many are in use and why it stopped adding.
            Text(d.speedUp ?: connectionsWorking(row.activeConnections, row.allowedConnections), Modifier.weight(1f).testTag("connections-line"))
            Stepper(row.allowedConnections) { model.core.setConnections(row.id, it); model.refresh() }
        }
        LazyColumn {
            items(d.connections, key = { it.id.toInt() }) { c ->
                // One node per row: TalkBack reads a connection whole, and a test reads its state.
                Column(Modifier.padding(vertical = 6.dp).semantics(mergeDescendants = true) {}.testTag("connection-row")) {
                    Text(c.host, style = MaterialTheme.typography.bodyMedium)
                    // Two lines at large text, so the speed at its end isn't cut (Designer, A3 round 3).
                    Secondary(listOf(c.state, c.rangeText, c.downloadedText, c.speedText).filter { it.isNotEmpty() }.joinToString(" · "), lines = 2)
                }
                HorizontalDivider()
            }
        }
    }
}

/** "1 connection", "3 connections". */
fun connectionCount(n: UInt) = tn("detail.connectionCount", n.toLong())

/** "14 of 32 connections working", "1 of 1 connection working": the noun follows the total. */
fun connectionsWorking(active: UInt, allowed: UInt) = tn("detail.connectionsWorking", allowed.toLong(), "active" to active)

@Composable
private fun MirrorsTab(ui: Ui, d: DownloadDetail) {
    val model = ui.model
    var picked by remember { mutableStateOf<String?>(null) }
    val pick = d.sources.firstOrNull { it.url == picked }
    Column(Modifier.padding(vertical = 8.dp)) {
        LazyColumn(Modifier.weight(1f, fill = false)) {
            items(d.sources, key = { it.url }) { s ->
                val bad = s.failed
                Row(
                    Modifier.fillMaxWidth()
                        .background(if (s.url == picked) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surface)
                        .clickable { picked = s.url }.padding(end = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(s.enabled, { on -> model.core.setSourceEnabled(d.row.id, s.url, on) },
                        modifier = Modifier.semanticsLabel(t("detail.use", "url" to s.url)))
                    Column(Modifier.weight(1f)) {
                        Text(if (s.isOriginal) t("detail.mainLink", "url" to s.url) else s.url, maxLines = 1, style = MaterialTheme.typography.bodyMedium)
                        Secondary(
                            listOf(s.statusText, if (s.active > 0u) connectionCount(s.active) else "", s.speedText).filter { it.isNotEmpty() }.joinToString(" · "),
                            color = if (bad) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            // Three framed buttons on one line each: less inner padding than Material's 24 dp, so they fit a phone.
            val pad = PaddingValues(horizontal = 14.dp)
            OutlinedButton(onClick = { pick?.let { model.core.makeMain(d.row.id, it.url) } }, enabled = pick != null && !pick.isOriginal, contentPadding = pad) { Text(t("detail.makeMainLink"), maxLines = 1, softWrap = false) }
            OutlinedButton(onClick = { pick?.let { model.core.removeSource(d.row.id, it.url); picked = null } }, enabled = pick != null && !pick.isOriginal, contentPadding = pad) { Text(t("common.remove"), maxLines = 1, softWrap = false) }
            OutlinedButton(onClick = { ui.ask = Ask.AddMirror(d.row.id) }, contentPadding = pad) { Text(t("detail.addMirror"), maxLines = 1, softWrap = false) }
        }
        // The hint under the buttons, as the mockup has it.
        Secondary(t("detail.mirrorHint"), Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
    }
}

/** What a value of no known length gets: the lengths that are. */
val CHECKSUM_LENGTHS: String get() = t("detail.checksumLengths")

internal val SPEED_UNITS = listOf("KB/s" to 1_000uL, "MB/s" to 1_000_000uL)

/** The limit typed, in bytes a second: a number too long to hold, or one that would overflow, stays at the most a
 *  ULong holds rather than wrapping round to a small limit; an empty box is no limit. */
internal fun limitBytes(amount: String, unit: Int): ULong? {
    if (amount.isEmpty()) return null
    val per = SPEED_UNITS[unit].second
    val n = amount.toULongOrNull() ?: ULong.MAX_VALUE
    return if (n > ULong.MAX_VALUE / per) ULong.MAX_VALUE else n * per
}

@Composable
private fun OptionsTab(ui: Ui, d: DownloadDetail) {
    val model = ui.model
    val ctx = LocalContext.current
    val id = d.row.id
    var limitOn by remember(id) { mutableStateOf(d.speedLimit != null) }
    var unit by remember(id) { mutableIntStateOf(if ((d.speedLimit ?: 0uL) >= 1_000_000uL) 1 else 0) }
    var amount by remember(id) { mutableStateOf(d.speedLimit?.let { (it / SPEED_UNITS[unit].second).toString() } ?: "500") }
    var algorithm by remember(id) { mutableStateOf(d.checksumAlgorithm) }
    var value by remember(id) { mutableStateOf(d.checksumValue.orEmpty()) }
    var checkProblem by remember(id) { mutableStateOf<String?>(null) }
    var algoMenu by remember { mutableStateOf(false) }
    fun applyLimit() = model.core.setSpeedLimit(id, if (limitOn) limitBytes(amount, unit) else null)
    Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(t("detail.optionsConnections"), Modifier.weight(1f))
            Stepper(d.row.allowedConnections) { model.core.setConnections(id, it); model.refresh() }
        }
        ProxyRow(ui, d)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(t("detail.speedLimit"), Modifier.weight(1f))
            Switch(limitOn, { limitOn = it; applyLimit() }, Modifier.semanticsLabel(t("detail.speedLimit")))
        }
        // Limit to and Unit show while the limit is off too, dimmed (the mockup's Options).
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(amount, { amount = it.filter(Char::isDigit); applyLimit() }, singleLine = true, enabled = limitOn, modifier = Modifier.weight(1f),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), label = { Text(t("detail.limitTo")) })
            Choice(t("detail.unit"), SPEED_UNITS[unit].first, SPEED_UNITS.map { it.first }, enabled = limitOn, modifier = Modifier.weight(1f)) { unit = it; applyLimit() }
        }
        Text(t("detail.checksumToVerify"), style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 16.dp))
        // No button: a second after the last change the value applies, so a value typed key by key isn't taken as an
        // MD5 or SHA-1 on the way to 64 digits. An empty value clears the checksum. A value of no known length, or one
        // that doesn't fit the chosen algorithm, says why and keeps the checksum set before.
        fun applyChecksum() {
            val a = algorithm ?: checksumAlgorithmOf(value)
            checkProblem = when {
                value.isEmpty() -> model.core.setChecksum(id, null, "")
                a == null -> CHECKSUM_LENGTHS
                else -> model.core.setChecksum(id, a, value)
            }
        }
        // Unchanged from what's saved: nothing to apply, and no error left from a value on the way.
        // Automatic counts as the algorithm the value's length gives, so an applied automatic value isn't applied (and a
        // finished file hashed) again on leaving.
        fun pending() = value != d.checksumValue.orEmpty() || (algorithm ?: checksumAlgorithmOf(value)) != d.checksumAlgorithm
        LaunchedEffect(value, algorithm) {
            if (!pending()) { checkProblem = null; return@LaunchedEffect }
            delay(1000)
            applyChecksum()
        }
        // Leaving the tab or the screen within that second still applies the change (Paste, then Back at once).
        val flush by rememberUpdatedState { if (pending()) applyChecksum() }
        DisposableEffect(id) { onDispose { flush() } }
        val picked = checksumAlgorithmOf(value)
        val choices = listOf(picked?.let { t("detail.pickedFromLength", "algorithm" to it.title()) } ?: t("detail.pickedFromLengthPlain")) + ChecksumAlgorithm.entries.map { it.title() }
        Choice(t("detail.algorithm"), algorithm?.title() ?: choices[0], choices) { i -> algorithm = if (i == 0) null else ChecksumAlgorithm.entries[i - 1] }
        OutlinedTextField(
            value, { value = it.trim() }, label = { Text(t("detail.expectedValue")) }, singleLine = true, modifier = Modifier.fillMaxWidth(),
            isError = checkProblem != null, supportingText = checkProblem?.let { { Text(it) } },
            trailingIcon = { TipButton(Icons.Outlined.ContentPaste, t("detail.pasteChecksum"), t("detail.pasteChecksumTip")) { value = clipboardText(ctx).trim() } },
        )
    }
}

/** A framed field that opens a list to pick from (the Options tab's Unit and Algorithm). */
@Composable
internal fun Choice(label: String, shown: String, choices: List<String>, enabled: Boolean = true, modifier: Modifier = Modifier, onPick: (Int) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        OutlinedTextField(
            shown, {}, readOnly = true, enabled = enabled, singleLine = true, label = { Text(label) }, modifier = Modifier.fillMaxWidth(),
            trailingIcon = { Icon(Icons.Outlined.KeyboardArrowDown, contentDescription = null) },
        )
        // The field itself doesn't take taps while read-only: a cover over it opens the list.
        Box(Modifier.matchParentSize().padding(top = 8.dp).clickable(enabled = enabled, role = Role.DropdownList) { open = true }.semanticsLabel(label))
        DropdownMenu(open, { open = false }) {
            choices.forEachIndexed { i, c -> DropdownMenuItem(text = { Text(c) }, onClick = { open = false; onPick(i) }) }
        }
    }
}

fun ChecksumAlgorithm.title() = when (this) {
    ChecksumAlgorithm.MD5 -> "MD5"
    ChecksumAlgorithm.SHA1 -> "SHA-1"
    ChecksumAlgorithm.SHA256 -> "SHA-256"
    ChecksumAlgorithm.SHA512 -> "SHA-512"
}

fun Modifier.semanticsLabel(label: String) = this.semantics { contentDescription = label }

/** The header's line under the file name: the state alone ("Downloading"); the figures are under the bar. A finished
 *  torrent still sending to others says Sharing, as its row does (Part I §19). */
fun stateText(row: DownloadRow, sharing: Boolean = false): String = when (row.status) {
    DownloadStatus.Waiting -> t("detail.stateWaiting")
    DownloadStatus.Connecting -> t("detail.stateConnecting")
    DownloadStatus.Downloading -> t("detail.stateDownloading")
    DownloadStatus.Finishing -> t("detail.stateFinishing")
    DownloadStatus.Paused -> t("detail.statePaused")
    // An archive unpacking says so in the title row (§20, P4).
    DownloadStatus.Finished -> if (row.unpackPercent != null && !sharing) row.statusText else t(if (sharing) "detail.stateSharing" else "detail.stateFinished")
    // A failed download says why.
    is DownloadStatus.Failed -> row.statusText
}

/** How a download's proxy reads: "Phone's proxy", "None", or its host and port. */
private fun proxyText(proxy: String): String = when (proxy) {
    "" -> t("gd3Ui.proxyPhone")
    "none" -> t("gd3Ui.proxyNone")
    else -> proxyParts(proxy).let { (kind, host, port) -> t(if (kind == "socks") "gd3Ui.proxySocks" else "gd3Ui.proxyHttp", "address" to "$host:$port") }
}

/**
 * Proxy (P18–P21) on the Options tab, under Connections: its choice under the label, a tap opens the choices
 * (Phone's proxy, None, Manual…). Changed while it runs, it reconnects and goes on, said in a note with Undo.
 */
@Composable
private fun ProxyRow(ui: Ui, d: DownloadDetail) {
    val model = ui.model
    val id = d.row.id
    var choosing by remember { mutableStateOf(false) }
    var manual by remember { mutableStateOf(false) }
    fun use(proxy: String) {
        val before = d.proxy
        if (proxy == before) return
        model.core.setProxy(id, proxy)
        model.refresh()
        if (d.row.status.isRunning || d.row.status is DownloadStatus.Waiting) model.showNote(reconnectText(proxy), t("common.undo")) { model.core.setProxy(id, before); model.refresh() }
    }
    ValueRow(t("gd3Ui.proxy"), proxyText(d.proxy),
        Modifier.clickable(enabled = !d.proxyFixed, role = Role.Button) { choosing = true }.alpha(if (d.proxyFixed) 0.38f else 1f).testTag("proxy"))
    if (choosing) TopAlertDialog(
        onDismissRequest = { choosing = false },
        title = { Text(t("gd3Ui.proxyTitle")) },
        text = {
            Column {
                @Composable fun choice(word: String, line: String, on: Boolean, tag: String, pick: () -> Unit) = ListItem(
                    headlineContent = { Text(word) }, supportingContent = { Text(line) },
                    leadingContent = { androidx.compose.material3.RadioButton(selected = on, onClick = null) },
                    colors = androidx.compose.material3.ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent),
                    modifier = Modifier.testTag(tag).selectable(selected = on, role = Role.RadioButton) { choosing = false; pick() },
                )
                choice(t("gd3Ui.proxyPhone"), t("gd3Ui.proxyPhoneLine"), d.proxy == "", "proxy:phone") { use("") }
                choice(t("gd3Ui.proxyNone"), t("gd3Ui.proxyNoneLine"), d.proxy == "none", "proxy:none") { use("none") }
                choice(t("gd3Ui.proxyManual"), t("gd3Ui.proxyManualLine"), d.proxy != "" && d.proxy != "none", "proxy:manual") { manual = true }
            }
        },
        confirmButton = {},
        dismissButton = { TextButton(onClick = { choosing = false }) { Text(t("common.cancel"), color = MaterialTheme.colorScheme.onSurface) } },
    )
    if (manual) ManualProxy(d.proxy.takeIf { it != "" && it != "none" }, onDismiss = { manual = false }) { manual = false; use(it) }
}

/** The note while it reconnects: the core's words, the phone's proxy said as such. */
private fun reconnectText(proxy: String): String = when (proxy) {
    "" -> t("connections.reconnectPhone")
    "none" -> t("connections.reconnectDirect")
    else -> t("connections.reconnectThrough", "address" to proxyParts(proxy).let { "${it[1]}:${it[2]}" })
}

/** Manual proxy (P20): Type, Hostname, Port; OK checks only the form (nothing is tried). */
@Composable
private fun ManualProxy(now: String?, onDismiss: () -> Unit, onDone: (String) -> Unit) {
    val parts = now?.let { proxyParts(it) }
    var socks by remember { mutableStateOf(parts?.get(0) == "socks") }
    var host by remember { mutableStateOf(parts?.get(1).orEmpty()) }
    var port by remember { mutableStateOf(parts?.get(2).orEmpty()) }
    var portBad by remember { mutableStateOf(false) }
    var hostBad by remember { mutableStateOf(false) }
    TopAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(t("gd3Ui.manualTitle")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val kinds = listOf(t("gd3Ui.typeHttp"), t("gd3Ui.typeSocks"))
                Choice(t("gd3Ui.proxyType"), kinds[if (socks) 1 else 0], kinds, modifier = Modifier.testTag("proxy-type")) { socks = it == 1 }
                OutlinedTextField(host, { host = it.trim(); hostBad = false }, label = { Text(t("gd3Ui.hostname")) }, singleLine = true,
                    isError = hostBad, supportingText = if (hostBad) { { Text(t("gd3Ui.hostnameBad")) } } else null,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri), modifier = Modifier.fillMaxWidth().testTag("proxy-host"))
                OutlinedTextField(port, { port = it.filter(Char::isDigit).take(6); portBad = false }, label = { Text(t("gd3Ui.port")) }, singleLine = true,
                    isError = portBad, supportingText = if (portBad) { { Text(t("gd3Ui.portBad")) } } else null,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), modifier = Modifier.fillMaxWidth().testTag("proxy-port"))
            }
        },
        confirmButton = {
            Button(onClick = {
                portBad = port.toIntOrNull()?.let { it !in 1..65535 } ?: true
                hostBad = host.isEmpty()
                if (!portBad && !hostBad) {
                    val address = proxyOf(socks, host, port)
                    if (address == null) hostBad = true else onDone(address)
                }
            }, modifier = Modifier.testTag("proxy-ok")) { Text(t("common.ok")) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(t("common.cancel"), color = MaterialTheme.colorScheme.onSurface) } },
    )
}
