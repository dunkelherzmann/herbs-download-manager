package com.herbertcisneros.herbsdownloadmanager.ui

import android.content.Intent
import android.provider.Settings as AndroidSettings
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Deselect
import androidx.compose.material.icons.outlined.SelectAll
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Done
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.outlined.RadioButtonUnchecked
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.MoreHoriz
import androidx.compose.material.icons.outlined.Pause
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.StopCircle
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.core.DownloadRow
import com.herbertcisneros.herbsdownloadmanager.core.DownloadStatus
import com.herbertcisneros.herbsdownloadmanager.core.Filter
import com.herbertcisneros.herbsdownloadmanager.core.filterMatches
import com.herbertcisneros.herbsdownloadmanager.core.filterTitle
import com.herbertcisneros.herbsdownloadmanager.core.speedText
import com.herbertcisneros.herbsdownloadmanager.isFailed
import com.herbertcisneros.herbsdownloadmanager.isFinished
import com.herbertcisneros.herbsdownloadmanager.isPaused
import com.herbertcisneros.herbsdownloadmanager.isRunning
import com.herbertcisneros.herbsdownloadmanager.isWaiting
import kotlinx.coroutines.delay
import java.io.File

/** The main screen (layout.md): header, chips, VPN note, the list with room at its end, +, the footer. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainScreen(ui: Ui) {
    val model = ui.model
    val rows by model.rows.collectAsState()
    val filter by model.filter.collectAsState()
    var searching by rememberSaveable { mutableStateOf(false) }
    var search by rememberSaveable { mutableStateOf("") }
    var menu by remember { mutableStateOf(false) }
    val selecting = ui.selection.isNotEmpty()
    // Downloads removed meanwhile drop out of the selection.
    LaunchedEffect(rows) { ui.selection.retainAll(rows.map { it.id }.toSet()) }
    BackHandler(enabled = selecting) { ui.selection.clear() }
    BackHandler(enabled = searching && !selecting) { searching = false; search = "" }

    val matching = if (searching && search.isNotEmpty()) rows.filter { com.herbertcisneros.herbsdownloadmanager.core.searchMatches(it, search) } else rows
    val shown = matching.filter { filterMatches(filter, it.status) }
    LaunchedEffect(shown) { ui.shown = shown.map { it.id } }
    val allShown = shown.isNotEmpty() && ui.selection.containsAll(shown.map { it.id })

    Scaffold(
        topBar = {
            when {
                // Selection mode: the header and its row of commands in the selection's tint.
                selecting -> Band(
                    title = { Text("${ui.selection.size} selected", fontWeight = FontWeight.Bold) },
                    navigationIcon = { TipButton(Icons.Outlined.Close, "Leave selection", "Leave selection: unselect every download") { ui.selection.clear() } },
                    color = selectionColor(),
                    actions = {
                        // Select All, or Deselect All once every download shown is selected.
                        if (allShown) TipButton(Icons.Outlined.Deselect, "Deselect All", "Deselect All: unselect every download shown") { ui.selectAllShown() }
                        else TipButton(Icons.Outlined.SelectAll, "Select All", "Select All: select every download shown") { ui.selectAllShown() }
                        MenuButton { menu = true }; MainMenu(ui, menu) { menu = false }
                    },
                    below = { SelectionCommands(ui, rows.filter { it.id in ui.selection }) },
                )
                searching -> SearchHeader(search, { search = it }, onClose = { searching = false; search = "" }, onMenu = { menu = true }) {
                    MainMenu(ui, menu) { menu = false }
                }
                else -> Band(
                    title = { Text("Herb's DM", fontWeight = FontWeight.Bold) },
                    actions = {
                        // Browse, framed as a pill: the way into the in-app browser [41].
                        OutlinedButton(onClick = { ui.go(Screen.Browse) }, contentPadding = PaddingValues(horizontal = 14.dp)) {
                            Icon(Icons.Outlined.Public, contentDescription = null, modifier = Modifier.size(20.dp))
                            Spacer(Modifier.width(6.dp))
                            Text("Browse")
                        }
                        TipButton(Icons.Outlined.Search, "Search", "Search: show only downloads whose name, link or note contains some text") { searching = true }
                        MenuButton { menu = true }
                        MainMenu(ui, menu) { menu = false }
                    },
                )
            }
        },
        bottomBar = { Footer(ui) },
        floatingActionButton = {
            if (!selecting) {
                FloatingActionButton(onClick = { ui.newDownload = NewRequest() }) {
                    Icon(Icons.Outlined.Add, contentDescription = "New Download")
                }
            }
        },
    ) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            if (!selecting) Chips(matching, filter) { model.setFilter(it) }
            if (searching && search.isNotEmpty()) {
                Secondary("${matching.size} of ${rows.size} downloads hold “$search”", Modifier.padding(horizontal = 16.dp, vertical = 4.dp))
            }
            VpnNote(ui)
            when {
                rows.isEmpty() -> Empty()
                shown.isEmpty() -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text("Nothing here", style = MaterialTheme.typography.titleMedium)
                    Secondary(filterTitle(filter), Modifier.padding(top = 48.dp))
                }
                // The list ends with room as tall as + and 16 dp above and below it, so the last row's
                // button scrolls clear of +.
                else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 88.dp)) {
                    items(shown, key = { it.id.toLong() }) { row ->
                        DownloadListRow(ui, row, selected = row.id in ui.selection)
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SearchHeader(
    text: String, onText: (String) -> Unit, onClose: () -> Unit, onMenu: () -> Unit,
    placeholder: String = "Search downloads",
    backTip: String = "Back: return to the list (closes the search)",
    clearTip: String = "Clear search: empty the field and show every download",
    menu: @Composable () -> Unit,
) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    Band(
        navigationIcon = { BackButton(backTip, onClose) },
        title = {
            TextField(
                text, onText, singleLine = true, placeholder = { Text(placeholder) },
                modifier = Modifier.fillMaxWidth().focusRequester(focus).testTag("search"),
                colors = TextFieldDefaults.colors(focusedContainerColor = Color.Transparent, unfocusedContainerColor = Color.Transparent),
                trailingIcon = {
                    if (text.isNotEmpty()) TipButton(Icons.Outlined.Close, "Clear search", clearTip) { onText("") }
                },
                keyboardOptions = KeyboardOptions.Default,
            )
        },
        actions = { MenuButton(onClick = onMenu); menu() },
    )
}

/** All · Downloading · Paused · Finished · Unfinished, each with its count; the row scrolls sideways. */
@Composable
private fun Chips(rows: List<DownloadRow>, chosen: Filter, onChoose: (Filter) -> Unit) {
    Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for (f in Filter.entries) {
            val n = rows.count { filterMatches(f, it.status) }
            FilterChip(
                selected = f == chosen, onClick = { onChoose(f) }, label = { Text("${filterTitle(f)} $n") },
                leadingIcon = if (f == chosen) { { Icon(Icons.Filled.Done, contentDescription = null, Modifier.size(FilterChipDefaults.IconSize)) } } else null,
            )
        }
    }
}

/** The VPN note [46]: only a note, never a block; ✕ hides it until the VPN state changes again. */
@Composable
private fun VpnNote(ui: Ui) {
    val model = ui.model
    val check by model.checkVpn.collectAsState()
    val vpn by model.vpnOn.collectAsState()
    val dismissed by model.vpnDismissedIn.collectAsState()
    if (!check || vpn != false || dismissed != null) return
    val ctx = LocalContext.current
    Surface(color = MaterialTheme.colorScheme.secondaryContainer, shape = RoundedCornerShape(12.dp), modifier = Modifier.fillMaxWidth().padding(12.dp, 6.dp)) {
        Column(Modifier.padding(start = 12.dp, top = 10.dp, end = 4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Outlined.Info, contentDescription = null, modifier = Modifier.size(20.dp))
                Spacer(Modifier.width(8.dp))
                Text("No VPN is on. Downloads use your own connection.", style = MaterialTheme.typography.bodyMedium)
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = { openVpnSettings(ctx) }, modifier = Modifier.padding(start = 20.dp)) { Text("VPN Settings") }
                Spacer(Modifier.weight(1f))
                TipButton(Icons.Outlined.Close, "Dismiss", "Dismiss: hide this note until the VPN changes again") { model.dismissVpnNote() }
            }
        }
    }
}

fun openVpnSettings(ctx: android.content.Context) {
    val intent = Intent(AndroidSettings.ACTION_VPN_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    runCatching { ctx.startActivity(intent) }.onFailure {
        ctx.startActivity(Intent(AndroidSettings.ACTION_WIRELESS_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}

@Composable
private fun Empty() {
    // The block sits in the upper part of the list, nearer the header than the middle.
    Column(Modifier.fillMaxSize().padding(horizontal = 32.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Spacer(Modifier.weight(0.5f))
        Box(Modifier.size(72.dp).framed(), contentAlignment = Alignment.Center) {
            Icon(Icons.Outlined.Add, contentDescription = null, modifier = Modifier.size(36.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.height(16.dp))
        Text("No downloads yet", style = MaterialTheme.typography.titleMedium)
        Spacer(Modifier.height(6.dp))
        Text(
            "Tap + to add a link, Browse to find files on a page, or share a link from another app",
            textAlign = TextAlign.Center, color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.weight(1f))
    }
}

/** A row: the file's icon (a tick once selected), the name, the bar while unfinished, one line of figures, ⏸ ▶ ↻. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DownloadListRow(ui: Ui, row: DownloadRow, selected: Boolean) {
    val ctx = LocalContext.current
    val segments by ui.model.segments.collectAsState()
    val selecting = ui.selection.isNotEmpty()
    Row(
        Modifier
            .fillMaxWidth()
            .background(if (selected) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent)
            .combinedClickable(
                onClick = {
                    when {
                        selecting -> if (selected) ui.selection.remove(row.id) else ui.selection.add(row.id)
                        // A finished file opens; one whose file is gone opens its screen instead (android-bugs.md).
                        row.status.isFinished && row.path?.let { File(it).exists() } == true -> openFile(ctx, row.path!!)
                        else -> ui.go(Screen.Detail(row.id))
                    }
                },
                onLongClick = { if (!selected) ui.selection.add(row.id) },
            )
            .padding(start = 16.dp, top = 10.dp, bottom = 10.dp, end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // In selection mode every row shows its circle: ticked once selected, empty until then.
        Icon(
            when {
                selected -> Icons.Filled.CheckCircle
                selecting -> Icons.Outlined.RadioButtonUnchecked
                else -> kindIcon(row.kind)
            },
            contentDescription = null,
            tint = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Text(row.name, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyLarge)
            // Finished and failed rows have no bar (mockup): their line says it all.
            if (!row.status.isFinished && !row.status.isFailed) {
                SegmentBar(segments[row.id].orEmpty(), row.size, row.fraction, Modifier.padding(vertical = 5.dp), height = 4)
            }
            Secondary(rowLine(row), color = if (row.status.isFailed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant)
        }
        // 12 dp between the bar and the button. Selection mode acts through its own row of commands: the rows'
        // buttons step aside.
        Spacer(Modifier.width(12.dp))
        when {
            selecting -> {}
            row.status.isRunning ->
                TipButton(Icons.Filled.Pause, "Pause ${row.name}", "Pause: stop this download, keeping what's downloaded", look = Look.Round) { ui.pause(listOf(row.id)) }
            // A waiting one starts now (the mockup's ▶ on a Waiting row).
            row.status.isPaused || row.status.isWaiting ->
                TipButton(Icons.Filled.PlayArrow, "Resume ${row.name}", "Resume: continue this download", look = Look.Round) { ui.model.resume(listOf(row.id)) }
            row.status.isFailed ->
                TipButton(Icons.Outlined.Refresh, "Retry ${row.name}", "Retry: try this download again", look = Look.Round) { ui.model.resume(listOf(row.id)) }
            else -> Spacer(Modifier.width(48.dp))
        }
    }
}

/** The row's one line: "47% · 1.9 GB of 4.0 GB · 6.2 MB/s · 6 min left" while it runs, else its state and size. */
fun rowLine(row: DownloadRow): String {
    // Nothing fetched and no size known yet: "0 bytes / Unknown" says nothing (round 3), so it's left out.
    val size = if (row.downloaded == 0uL && row.size == null) "" else row.sizeText
    return when (row.status) {
        is DownloadStatus.Failed -> listOf(row.statusText, size).filter { it.isNotEmpty() }.joinToString(" · ")
        DownloadStatus.Downloading -> listOfNotNull(
            row.fraction?.let { "${(it * 100).toInt()}%" }, size, row.speedText, timeLeft(row),
        ).filter { it.isNotEmpty() }.joinToString(" · ")
        else -> listOf(row.statusText, size).filter { it.isNotEmpty() }.distinct().joinToString(" · ")
    }
}

/** "6 min left", or nothing when it isn't known. */
fun timeLeft(row: DownloadRow): String? = row.timeLeftText.ifEmpty { null }?.let { "$it left" }

/** Selection mode's own row: Resume · Pause · Delete · Share · More, dimmed where they don't apply. */
@Composable
private fun SelectionCommands(ui: Ui, rows: List<DownloadRow>) {
    val ctx = LocalContext.current
    var more by remember { mutableStateOf(false) }
    val ids = rows.map { it.id }
    CommandRow {
        Command(Icons.Outlined.PlayArrow, "Resume", rows.any { it.status.isPaused || it.status.isFailed || it.status.isWaiting }) { ui.model.resume(ids) }
        Command(Icons.Outlined.Pause, "Pause", rows.any { it.status.isRunning || it.status.isWaiting }) { ui.pause(ids) }
        Command(Icons.Outlined.Delete, "Delete") { ui.ask = Ask.Delete(ids) }
        Command(Icons.Outlined.Share, "Share", rows.isNotEmpty() && rows.all { it.status.isFinished && it.path != null }) {
            shareFiles(ctx, rows.mapNotNull { it.path })
        }
        Command(Icons.Outlined.MoreHoriz, "More") { more = true }
    }
    if (more) MoreSheet(ui, rows) { more = false }
}

/** The footer: what runs and the queue, or for a few seconds the note an action left ("2 removed" with Undo). */
@Composable
private fun Footer(ui: Ui) {
    val model = ui.model
    val rows by model.rows.collectAsState()
    val running by model.queueRunning.collectAsState()
    val queueText by model.queueText.collectAsState()
    val note by model.note.collectAsState()
    LaunchedEffect(note) {
        val n = note ?: return@LaunchedEffect
        delay(if (n.action != null) 8000 else 4000)
        model.clearNote(n)
    }
    // The footer in the header band's neutral grey (a tonal elevation would tint it with the accent).
        Surface(color = bandColor()) {
        Row(Modifier.fillMaxWidth().navigationBarsPadding().padding(start = 16.dp, end = 16.dp).height(64.dp), verticalAlignment = Alignment.CenterVertically) {
            val n = note
            if (n != null) {
                NoteText(n) { model.clearNote(n); n.run?.invoke() }
            } else if (ui.selection.isNotEmpty()) {
                Text("${ui.selection.size} of ${rows.size} selected", Modifier.weight(1f), maxLines = 1, style = MaterialTheme.typography.bodyMedium)
            } else {
                val active = rows.filter { it.status.isRunning }
                val text = footerText(active.size, speedText(active.sumOf { it.speed }), rows.count { it.status.isWaiting }, running, queueText)
                Text(text, Modifier.weight(1f), maxLines = 2, style = MaterialTheme.typography.bodyMedium)
            }
            if (running) {
                TipButton(Icons.Outlined.StopCircle, "Stop Queue", "Stop Queue: stop starting new items from the queue", look = Look.Framed) { model.stopQueue() }
            } else {
                TipButton(StartQueueIcon, "Start Queue", "Start Queue: download waiting items one after another", look = Look.Framed) { model.startQueue() }
            }
        }
    }
}

/**
 * The footer's line: how many run and how fast, then the queue ("2 active · 3.3 MB/s · Queue running"). A part with
 * nothing to say (no speed yet) is left out, never shown as an empty "·  ·".
 */
fun footerText(active: Int, speed: String, waiting: Int, running: Boolean, queueText: String?): String {
    val parts = buildList {
        if (active > 0) {
            add("$active active")
            add(speed)
        } else if (waiting == 0) {
            add("Nothing downloading")
        }
        add(queueText ?: if (running) "Queue running" + (if (waiting > 0) ", $waiting waiting" else "") else "Queue stopped")
    }
    return parts.filter { it.isNotBlank() }.joinToString(" · ")
}
