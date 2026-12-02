package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.DisposableEffect
import com.herbertcisneros.herbsdownloadmanager.core.DownloadRow
import com.herbertcisneros.herbsdownloadmanager.core.DownloadStatus
import androidx.compose.foundation.layout.Box
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.ui.semantics.Role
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
import com.herbertcisneros.herbsdownloadmanager.core.ChecksumAlgorithm
import com.herbertcisneros.herbsdownloadmanager.core.DownloadDetail
import com.herbertcisneros.herbsdownloadmanager.core.bytesText
import com.herbertcisneros.herbsdownloadmanager.core.checksumAlgorithmOf
import com.herbertcisneros.herbsdownloadmanager.isFailed
import com.herbertcisneros.herbsdownloadmanager.isFinished
import com.herbertcisneros.herbsdownloadmanager.isPaused
import com.herbertcisneros.herbsdownloadmanager.isRunning
import com.herbertcisneros.herbsdownloadmanager.isWaiting
import kotlinx.coroutines.delay
import java.io.File
import java.text.DateFormat
import java.util.Date

private val TABS = listOf("Info", "Connections", "Mirrors", "Options")

/** A download's own screen (layout.md): bar of segments, figures, its row of commands and four tabs. */
@Composable
fun DetailScreen(ui: Ui, id: ULong) {
    val model = ui.model
    val ctx = LocalContext.current
    var detail by remember { mutableStateOf(model.core.detail(id)) }
    var menu by remember { mutableStateOf(false) }
    var tab by remember { mutableIntStateOf(model.detailTab) }
    LaunchedEffect(id) {
        while (true) {
            detail = model.core.detail(id)
            delay(500)
        }
    }
    val d = detail ?: run {
        // Removed meanwhile (Delete from ☰ ▸ Tasks): back to the list.
        LaunchedEffect(Unit) { ui.back() }
        return
    }
    val row = d.row
    Scaffold(topBar = {
        Header(row.name, stateText(row), onBack = { ui.back() }, onMenu = { menu = true }) { MainMenu(ui, menu) { menu = false } }
    }) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            Column(Modifier.padding(horizontal = 16.dp)) {
                SegmentBar(d.segments, row.size, row.fraction ?: if (row.status.isFinished) 1.0 else null, Modifier.padding(vertical = 8.dp), height = 10)
                // The mockup's figures: the percentage large, the sizes and (while it runs) speed and time left beside it.
                Row(verticalAlignment = Alignment.CenterVertically) {
                    row.fraction?.let {
                        Text("${(it * 100).toInt()}%", style = MaterialTheme.typography.headlineLarge, fontWeight = FontWeight.Bold)
                        Spacer(Modifier.width(12.dp))
                    }
                    Column {
                        Text(row.sizeText, style = MaterialTheme.typography.titleMedium)
                        if (row.status.isRunning) Secondary(listOfNotNull(row.speedText, timeLeft(row)).filter { it.isNotEmpty() }.joinToString(" · "))
                    }
                }
                if (row.status.isFailed) Secondary(row.statusText, color = MaterialTheme.colorScheme.error)
            }
            CommandRow {
                when {
                    row.status.isRunning || row.status.isWaiting -> Command(Icons.Outlined.Pause, "Pause") { ui.pause(listOf(id)) }
                    else -> Command(Icons.Outlined.PlayArrow, "Resume", row.status.isPaused || row.status.isFailed) { model.resume(listOf(id)) }
                }
                Command(Icons.Outlined.RestartAlt, "Restart") { ui.ask = Ask.Restart(listOf(id)) }
                Command(Icons.Outlined.ContentCopy, "Copy Link") {
                    ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Link", row.url))
                    model.showNote("Link copied")
                }
                Command(Icons.Outlined.Share, "Share", row.status.isFinished && row.path?.let { File(it).exists() } == true) { shareFiles(ctx, listOfNotNull(row.path)) }
                Command(Icons.Outlined.Delete, "Delete") { ui.ask = Ask.Delete(listOf(id)) }
            }
            PrimaryScrollableTabRow(selectedTabIndex = tab, edgePadding = 0.dp, minTabWidth = 72.dp) {
                TABS.forEachIndexed { i, t ->
                    Tab(
                        selected = tab == i, onClick = { tab = i; model.detailTab = i },
                        selectedContentColor = MaterialTheme.colorScheme.primary, unselectedContentColor = MaterialTheme.colorScheme.onSurfaceVariant,
                        text = { Text(t, maxLines = 1, softWrap = false) })
                }
            }
            when (tab) {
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
    seconds?.let { DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(it.toLong() * 1000)) } ?: "—"

@Composable
private fun InfoTab(ui: Ui, d: DownloadDetail) {
    val row = d.row
    Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp)) {
        if (row.status.isFinished && row.path?.let { File(it).exists() } != true) {
            Text("The file isn't there any more: it was moved or deleted outside Herb's DM.", color = MaterialTheme.colorScheme.error)
        }
        Field("Link", row.url)
        Field("Folder", folderName(row.folder))
        val total = row.size?.let { bytesText(it) } ?: "unknown"
        Field("Size", "$total, ${if (row.resumable) "resumable" else "can't resume"}")
        Field("Added · Finished", "${dateText(row.added)} · ${dateText(row.finished)}")
        // The checksum and its result, "none" until one is set (layout.md).
        Field("Checksum", listOfNotNull(
            if (d.checksumAlgorithm == null) "none" else listOfNotNull(d.checksumAlgorithm?.title(), d.checksumValue).joinToString(" "),
            d.verified,
        ).joinToString(" · "))
        Field("Note", row.note.ifEmpty { "none" }) {
            TipButton(Icons.Outlined.Edit, "Edit note", "Edit note: change or clear this download's note") { ui.ask = Ask.Note(row.id) }
        }
    }
}

@Composable
private fun ConnectionsTab(ui: Ui, d: DownloadDetail) {
    val row = d.row
    val model = ui.model
    Column(Modifier.padding(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(connectionsWorking(row.activeConnections, row.allowedConnections), Modifier.weight(1f))
            Stepper(row.allowedConnections) { model.core.setConnections(row.id, it); model.refresh() }
        }
        LazyColumn {
            items(d.connections, key = { it.id.toInt() }) { c ->
                Column(Modifier.padding(vertical = 6.dp)) {
                    Text(c.host, style = MaterialTheme.typography.bodyMedium)
                    Secondary(listOf(c.state, c.rangeText, c.downloadedText, c.speedText).filter { it.isNotEmpty() }.joinToString(" · "))
                }
                HorizontalDivider()
            }
        }
    }
}

/** "1 connection", "3 connections". */
fun connectionCount(n: UInt) = "$n connection${if (n == 1u) "" else "s"}"

/** "14 of 32 connections working", "1 of 1 connection working": the noun follows the total. */
fun connectionsWorking(active: UInt, allowed: UInt) = "$active of $allowed connection${if (allowed == 1u) "" else "s"} working"

@Composable
private fun MirrorsTab(ui: Ui, d: DownloadDetail) {
    val model = ui.model
    var picked by remember { mutableStateOf<String?>(null) }
    val pick = d.sources.firstOrNull { it.url == picked }
    Column(Modifier.padding(vertical = 8.dp)) {
        LazyColumn(Modifier.weight(1f, fill = false)) {
            items(d.sources, key = { it.url }) { s ->
                val bad = s.statusText.startsWith("Failed") || s.statusText.startsWith("Different") || s.statusText.startsWith("File changed")
                Row(
                    Modifier.fillMaxWidth()
                        .background(if (s.url == picked) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surface)
                        .clickable { picked = s.url }.padding(end = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(s.enabled, { on -> model.core.setSourceEnabled(d.row.id, s.url, on) },
                        modifier = Modifier.semanticsLabel("Use ${s.url}"))
                    Column(Modifier.weight(1f)) {
                        Text(s.url + if (s.isOriginal) " (main link)" else "", maxLines = 1, style = MaterialTheme.typography.bodyMedium)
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
            OutlinedButton(onClick = { pick?.let { model.core.makeMain(d.row.id, it.url) } }, enabled = pick != null && !pick.isOriginal, contentPadding = pad) { Text("Make Main Link", maxLines = 1, softWrap = false) }
            OutlinedButton(onClick = { pick?.let { model.core.removeSource(d.row.id, it.url); picked = null } }, enabled = pick != null && !pick.isOriginal, contentPadding = pad) { Text("Remove", maxLines = 1, softWrap = false) }
            OutlinedButton(onClick = { ui.ask = Ask.AddMirror(d.row.id) }, contentPadding = pad) { Text("Add Mirror…", maxLines = 1, softWrap = false) }
        }
        // The hint under the buttons, as the mockup has it.
        Secondary("Tap a source to pick it; its box turns it on or off.", Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
    }
}

/** What a value of no known length gets: the lengths that are. */
const val CHECKSUM_LENGTHS = "Not a checksum of a known length: MD5 has 32 hexadecimal digits, SHA-1 40, SHA-256 64 and SHA-512 128."

private val UNITS = listOf("KB/s" to 1_000uL, "MB/s" to 1_000_000uL)

@Composable
private fun OptionsTab(ui: Ui, d: DownloadDetail) {
    val model = ui.model
    val ctx = LocalContext.current
    val id = d.row.id
    var limitOn by remember(id) { mutableStateOf(d.speedLimit != null) }
    var unit by remember(id) { mutableIntStateOf(if ((d.speedLimit ?: 0uL) >= 1_000_000uL) 1 else 0) }
    var amount by remember(id) { mutableStateOf(d.speedLimit?.let { (it / UNITS[unit].second).toString() } ?: "500") }
    var algorithm by remember(id) { mutableStateOf(d.checksumAlgorithm) }
    var value by remember(id) { mutableStateOf(d.checksumValue.orEmpty()) }
    var checkProblem by remember(id) { mutableStateOf<String?>(null) }
    var algoMenu by remember { mutableStateOf(false) }
    fun applyLimit() = model.core.setSpeedLimit(id, if (limitOn) amount.toULongOrNull()?.let { it * UNITS[unit].second } else null)
    Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Connections", Modifier.weight(1f))
            Stepper(d.row.allowedConnections) { model.core.setConnections(id, it); model.refresh() }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Speed limit", Modifier.weight(1f))
            Switch(limitOn, { limitOn = it; applyLimit() }, Modifier.semanticsLabel("Speed limit"))
        }
        // Limit to and Unit show while the limit is off too, dimmed (the mockup's Options).
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(amount, { amount = it.filter(Char::isDigit); applyLimit() }, singleLine = true, enabled = limitOn, modifier = Modifier.weight(1f),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), label = { Text("Limit to") })
            Choice("Unit", UNITS[unit].first, UNITS.map { it.first }, enabled = limitOn, modifier = Modifier.weight(1f)) { unit = it; applyLimit() }
        }
        Text("Checksum to verify at the end", style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 16.dp))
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
        val choices = listOf(picked?.let { "${it.title()} (picked from the length)" } ?: "Picked from the length") + ChecksumAlgorithm.entries.map { it.title() }
        Choice("Algorithm", algorithm?.title() ?: choices[0], choices) { i -> algorithm = if (i == 0) null else ChecksumAlgorithm.entries[i - 1] }
        OutlinedTextField(
            value, { value = it.trim() }, label = { Text("Expected value") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
            isError = checkProblem != null, supportingText = checkProblem?.let { { Text(it) } },
            trailingIcon = { TipButton(Icons.Outlined.ContentPaste, "Paste checksum", "Paste: put the clipboard's text in this field") { value = clipboardText(ctx).trim() } },
        )
    }
}

/** A framed field that opens a list to pick from (the Options tab's Unit and Algorithm). */
@Composable
private fun Choice(label: String, shown: String, choices: List<String>, enabled: Boolean = true, modifier: Modifier = Modifier, onPick: (Int) -> Unit) {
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

/** The header's line under the file name: the state alone ("Downloading"); the figures are under the bar. */
fun stateText(row: DownloadRow): String = when (row.status) {
    DownloadStatus.Waiting -> "Waiting"
    DownloadStatus.Connecting -> "Connecting"
    DownloadStatus.Downloading -> "Downloading"
    DownloadStatus.Finishing -> "Finishing"
    DownloadStatus.Paused -> "Paused"
    DownloadStatus.Finished -> "Finished"
    // A failed download says why.
    is DownloadStatus.Failed -> row.statusText
}
