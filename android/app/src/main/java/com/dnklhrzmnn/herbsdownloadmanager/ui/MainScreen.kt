package com.dnklhrzmnn.herbsdownloadmanager.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.FilledTonalButton
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import android.content.Intent
import android.provider.Settings as AndroidSettings
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.RemoveCircle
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
import androidx.compose.material.icons.outlined.PlaylistRemove
import androidx.compose.material.icons.outlined.DeleteForever
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.MoreVert
import androidx.compose.material.icons.outlined.Pause
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.Unarchive
import androidx.compose.material.icons.outlined.Link
import androidx.compose.material.icons.automirrored.outlined.OpenInNew
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.ui.unit.DpOffset
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.RadioButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.foundation.selection.selectable
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.role
import androidx.compose.material.icons.filled.ArrowDropDown
import com.dnklhrzmnn.herbsdownloadmanager.core.categoryName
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
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadRow
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadStatus
import com.dnklhrzmnn.herbsdownloadmanager.core.Filter
import com.dnklhrzmnn.herbsdownloadmanager.core.filterMatches
import com.dnklhrzmnn.herbsdownloadmanager.core.speedText
import com.dnklhrzmnn.herbsdownloadmanager.isFailed
import com.dnklhrzmnn.herbsdownloadmanager.isFinished
import com.dnklhrzmnn.herbsdownloadmanager.isPaused
import com.dnklhrzmnn.herbsdownloadmanager.isRunning
import com.dnklhrzmnn.herbsdownloadmanager.isWaiting
import com.dnklhrzmnn.herbsdownloadmanager.t
import com.dnklhrzmnn.herbsdownloadmanager.tn
import kotlinx.coroutines.delay
import java.io.File

/**
 * The Downloads tab (layout.md): the title row with the status line, 🔍 and the queue button, the chips, the VPN note,
 * the list, then the button row (Browser · + New download · the tab button · ☰). 🔍 turns the title row into the
 * search field [32]: ← · the field with ✕.
 */
@Composable
fun MainScreen(ui: Ui) {
    val model = ui.model
    val rows by model.rows.collectAsState()
    val filter by model.filter.collectAsState()
    var search by rememberSaveable { mutableStateOf("") }
    // 🔍 opened the field in the title row; ← or Back closes it and shows every download again.
    var searchOpen by rememberSaveable { mutableStateOf(false) }
    // Only the tap on 🔍 gives the field the keyboard: not a turn of the phone, nor the field coming back after a selection.
    var focusSearch by rememberSaveable { mutableStateOf(false) }
    val focusManager = LocalFocusManager.current
    val selecting = ui.selection.isNotEmpty()
    val thumbnailsOn by model.showThumbnails.collectAsState()
    val closeSearch = { search = ""; searchOpen = false; focusManager.clearFocus() }
    // Downloads removed meanwhile drop out of the selection.
    LaunchedEffect(rows) { ui.selection.retainAll(rows.map { it.id }.toSet()) }
    BackHandler(enabled = selecting) { ui.selection.clear() }
    BackHandler(enabled = searchOpen && !selecting) { closeSearch() }

    val matching = if (searchOpen && search.isNotEmpty()) rows.filter { com.dnklhrzmnn.herbsdownloadmanager.core.searchMatches(it, search) } else rows
    // The Category chip (P7–P9): only the category picked, and the status chips count inside it.
    val categories by model.categories.collectAsState()
    val pickedCategory by model.category.collectAsState()
    val category = pickedCategory?.takeIf { k -> k == "other" || categories.list.any { it.key == k } }
    var categorySheet by remember { mutableStateOf(false) }
    val inCategory = if (category == null) matching else matching.filter { it.category == category }
    val shown = inCategory.filter { filterMatches(filter, it.status) }
    val running by model.queueRunning.collectAsState()
    val queueText by model.queueText.collectAsState()
    val active = rows.filter { it.status.isRunning }
    val status = footerText(active.size, speedText(active.sumOf { it.speed }), rows.count { it.status.isWaiting }, running, queueText)
        // A count and its word stay on one line when the line wraps at large text ("1 waiting", never "1" / "waiting").
        .replace(Regex("(\\d) (?=\\p{L})"), "$1\u00A0")

    LaunchedEffect(shown) { ui.shown = shown.map { it.id } }
    val allShown = shown.isNotEmpty() && ui.selection.containsAll(shown.map { it.id })

    TabScaffold(
        ui,
        title = if (selecting) tn("main.selected", ui.selection.size) else t("main.downloads"),
        subtitle = if (selecting) null else status,
        titleColor = if (selecting) selectionColor() else bandColor(),
        titleStart = if (selecting) { { TitleClose(t("main.leaveSelection"), t("main.leaveSelectionTip")) { ui.selection.clear() } } } else null,
        // Selecting while searching: the selection's title row stands over the field, whose words still pick the list.
        topBar = if (searchOpen && !selecting) { { SearchRow(search, { search = it }, closeSearch, focusSearch, onFocused = { focusSearch = false }) } } else null,
        titleEnd = {
            if (!selecting) {
                // Dimmed on an empty Downloads, as on an empty History: nothing to search (phone/README.md, round 5).
                // (Start / Stop queue is a slot of the bottom row now, Bars.kt.)
                TipButton(Icons.Outlined.Search, t("main.search"), t("main.searchTip"), enabled = rows.isNotEmpty(), modifier = Modifier.testTag("search-button")) { searchOpen = true; focusSearch = true }
            }
        },
        // Open, the field is the only one that can have the keyboard: no focus flag of its own (one lagging behind a
        // remade field left the row over the keyboard in a picture run).
        typing = searchOpen && !selecting,
        foot = {
            if (selecting) Surface(color = selectionColor()) { SelectionCommands(ui, rows.filter { it.id in ui.selection }) }
        },
        // The bottom row gives way to the commands (layout.md, selection.svg).
        bottomRow = !selecting,
    ) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            // The chips stay in selection mode (selection.png).
            Chips(inCategory, filter, lead = { CategoryChip(category) { categorySheet = true } }) { model.setFilter(it) }
            VpnNote(ui)
            // Always over the list, pinned while it scrolls (enhancements.md 2026-12-18); only an empty list has none.
            if (shown.isNotEmpty()) SelectAllRow(allShown, shown.any { it.id in ui.selection }, true, wide = thumbnailsOn) { ui.selectAllShown() }
            // "2 of 12 downloads hold “ubuntu”" under the rows (search.png); "0 of 1 download holds …" for a list of one.
            val result: (@Composable () -> Unit)? = if (searchOpen && search.isNotEmpty()) { {
                Text(if (rows.size == 1) t("main.searchResult.ofOne", "shown" to matching.size, "search" to search)
                     else tn("main.searchResult", matching.size, "shown" to matching.size, "total" to rows.size, "search" to search),
                     Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 16.dp), style = MaterialTheme.typography.bodySmall,
                     color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                     maxLines = if (largeText()) 4 else 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
            } } else null
            when {
                rows.isEmpty() -> Empty()
                // While searching it starts under the chips and scrolls: centred in what the keyboard leaves, large
                // text cut the result line to one line (search.svg's second phone, H31). Taller than that space, it
                // rests at its end, so the result line is whole above the keyboard.
                shown.isEmpty() -> Column(Modifier.fillMaxSize()
                                              .then(if (searchOpen) {
                                                  val scroll = rememberScrollState()
                                                  LaunchedEffect(scroll.maxValue) { scroll.scrollTo(scroll.maxValue) }
                                                  Modifier.verticalScroll(scroll).padding(top = 24.dp)
                                              } else Modifier)
                                              .padding(horizontal = 16.dp),
                                          verticalArrangement = if (searchOpen) Arrangement.Top else Arrangement.Center,
                                          horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(t("main.nothingHere"), Modifier.testTag("nothing-here"), style = MaterialTheme.typography.titleMedium, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
                    Secondary(filterName(filter), Modifier.padding(top = 4.dp))
                    result?.invoke()
                }
                // Nothing floats over the list any more: it ends just above the bars.
                else -> LazyColumn(Modifier.fillMaxSize()) {
                    items(shown, key = { it.id.toLong() }) { row ->
                        DownloadListRow(ui, row, selected = row.id in ui.selection)
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                    }
                    if (result != null) item(key = "search-result") { result() }
                }
            }
        }
    }
    DamagedMessage(ui)
    if (categorySheet) CategorySheet(ui, matching, category) { categorySheet = false }
}

/** Category ▾ (P7), the row's first chip: the category picked, tinted, or "Category" for all of them. */
@Composable
private fun CategoryChip(category: String?, onClick: () -> Unit) {
    val name = category?.let { categoryName(it) }
    val said = t("gd3Ui.categoryChip.said", "category" to (name ?: t("gd3Ui.allCategories")))
    FilterChip(
        selected = category != null, onClick = onClick,
        label = { Text(name ?: t("gd3Ui.category")) },
        trailingIcon = { Icon(Icons.Filled.ArrowDropDown, contentDescription = null, Modifier.size(FilterChipDefaults.IconSize)) },
        modifier = Modifier.testTag("category-chip").clearAndSetSemantics { contentDescription = said; role = Role.DropdownList },
    )
}

/**
 * The Category sheet (P8): All categories, the six, one's own A to Z and Other, each with its count (empty ones
 * dimmed), then Edit categories…, which opens Settings ▸ Categories.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CategorySheet(ui: Ui, rows: List<DownloadRow>, picked: String?, onClose: () -> Unit) {
    val categories by ui.model.categories.collectAsState()
    ModalBottomSheet(onDismissRequest = onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            Text(t("gd3Ui.category"), Modifier.padding(start = 24.dp, end = 24.dp, bottom = 8.dp), style = MaterialTheme.typography.titleLarge)
            @Composable fun choice(key: String?, name: String, n: Int) {
                val color = if (n == 0) MaterialTheme.colorScheme.onSurface.copy(alpha = 0.38f) else MaterialTheme.colorScheme.onSurface
                ListItem(
                    colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent),
                    leadingContent = { RadioButton(selected = key == picked, onClick = null) },
                    headlineContent = { Text(name, color = color) },
                    trailingContent = { Text("$n", color = color, style = MaterialTheme.typography.bodyMedium) },
                    modifier = Modifier.testTag("category:${key ?: "all"}")
                        .selectable(selected = key == picked, role = Role.RadioButton) { ui.model.setCategory(key); onClose() },
                )
            }
            choice(null, t("gd3Ui.allCategories"), rows.size)
            for (c in categories.list) choice(c.key, c.name, rows.count { it.category == c.key })
            choice("other", categoryName("other"), rows.count { it.category == "other" })
            HorizontalDivider()
            ListItem(
                colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent),
                headlineContent = { Text(t("gd3Ui.editCategories")) },
                modifier = Modifier.testTag("edit-categories").clickable { onClose(); ui.go(Screen.Categories) },
            )
            Spacer(Modifier.navigationBarsPadding())
        }
    }
}

/**
 * What was set aside as the list was opened (spec §10: a damaged list never stops the app), said once in a message
 * naming the file kept and whether the last good copy came back; OK or a tap outside puts it away for good.
 */
@Composable
private fun DamagedMessage(ui: Ui) {
    val damaged by ui.model.damaged.collectAsState()
    if (damaged.isEmpty()) return
    val body = damaged.joinToString("\n\n") { d ->
        val what = when {
            d.file == "settings.json" && d.fromBackup -> t("main.damagedSettingsKept")
            d.file == "settings.json" -> t("main.damagedSettingsEmpty")
            d.fromBackup -> t("main.damagedListKept")
            else -> t("main.damagedListEmpty")
        }
        "$what ${t("main.damagedWhere", "file" to d.keptAs)}"
    }
    TopAlertDialog(
        onDismissRequest = ui.model::damagedSaid,
        title = { Text(t("main.damaged")) },
        text = { Text(body) },
        confirmButton = { TextButton(onClick = ui.model::damagedSaid) { Text(t("common.ok")) } },
    )
}

/** The height of a search field and of a button beside one: 40 dp, or what its line of text needs at large sizes. */
@Composable
fun fieldButtonHeight(): androidx.compose.ui.unit.Dp = with(LocalDensity.current) { maxOf(40.dp, 20.sp.toDp() + 12.dp) }

/**
 * A title row turned into the search field [32] (`search.png`, History's `history.png`): ← closes the search, the field
 * takes the rest, with ✕ once something is typed. It has the keyboard as it opens. Downloads' words unless given.
 */
@Composable
fun SearchRow(
    text: String, onText: (String) -> Unit, onClose: () -> Unit, focusNow: Boolean, onFocused: () -> Unit,
    hint: String = t("main.searchDownloads"), closeLabel: String = t("main.closeSearch"), closeTip: String = t("main.closeSearchTip"),
    clearLabel: String = t("main.clearSearch"), clearTip: String = t("main.clearSearchTip"),
) {
    val focus = remember { FocusRequester() }
    Surface(color = bandColor()) {
        Row(
            Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 52.dp).padding(start = 4.dp, end = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TipButton(Icons.AutoMirrored.Outlined.ArrowBack, closeLabel, closeTip, modifier = Modifier.testTag("close-search"), onClick = onClose)
            // 8 dp from ← and from the edge, as every search field (layout.md's sizes).
            Spacer(Modifier.width(4.dp))
            FieldPill(
                text, onText, hint, icon = null,
                clearLabel = clearLabel, clearTip = clearTip,
                modifier = Modifier.weight(1f).testTag("search"),
                fieldModifier = Modifier.focusRequester(focus),
            )
        }
    }
    // Only as 🔍 opens it: a field the user put the keyboard away from stays so through a turn of the phone and a selection.
    LaunchedEffect(Unit) { if (focusNow) { onFocused(); focus.requestFocus() } }
}

/**
 * A rounded search field (Search downloads in the title row, Search History over the bars) [32]: its leading icon if
 * any, the hint as its label, ✕ to empty it. One line at every text size, so it never changes height: the hint
 * shrinks to fit a narrow phone at large text rather than take a second line or be cut (bugs.md).
 */
@Composable
fun FieldPill(
    text: String, onText: (String) -> Unit, hint: String, icon: ImageVector?,
    clearLabel: String, clearTip: String, modifier: Modifier = Modifier, enabled: Boolean = true,
    fieldModifier: Modifier = Modifier,
) {
    var focused by remember { mutableStateOf(false) }
    val edge = if (focused) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outlineVariant
    Row(
        modifier.height(fieldButtonHeight())
            .background(MaterialTheme.colorScheme.surface, RoundedCornerShape(20.dp))
            .border(if (focused) 1.5.dp else 1.dp, edge, RoundedCornerShape(20.dp))
            .padding(start = if (icon == null) 16.dp else 12.dp, end = if (text.isEmpty()) 12.dp else 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
            Spacer(Modifier.width(8.dp))
        }
        BasicTextField(
            text, onText, singleLine = true, enabled = enabled,
            textStyle = MaterialTheme.typography.bodyMedium.copy(color = MaterialTheme.colorScheme.onSurface, fontSize = 14.sp),
            cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
            modifier = fieldModifier.weight(1f).onFocusChanged { focused = it.isFocused }.semantics { contentDescription = hint },
            decorationBox = { inner ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (text.isEmpty()) Text(hint, color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = if (enabled) 1f else 0.5f), fontSize = 14.sp, lineHeight = 18.sp,
                         maxLines = 1, softWrap = false, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                         autoSize = androidx.compose.foundation.text.TextAutoSize.StepBased(minFontSize = 9.sp, maxFontSize = 14.sp, stepSize = 0.5.sp))
                    inner()
                }
            },
        )
        if (text.isNotEmpty()) TipButton(Icons.Outlined.Close, clearLabel, clearTip, modifier = Modifier.size(36.dp)) { onText("") }
    }
}

/**
 * All · Downloading · Paused · Finished · Unfinished, each with its count; the row scrolls sideways. When the choice
 * changes or the chips are measured anew (the screen opening, another text size) the row scrolls to the chosen chip if
 * it is past an edge: at large text on a narrow phone it could sit off the screen (bugs.md). The user's own scrolling
 * is left alone.
 */
@Composable
private fun Chips(rows: List<DownloadRow>, chosen: Filter, lead: @Composable () -> Unit = {}, onChoose: (Filter) -> Unit) {
    val scroll = rememberScrollState()
    val edge = with(LocalDensity.current) { 12.dp.roundToPx() }
    val rtl = LocalLayoutDirection.current == androidx.compose.ui.unit.LayoutDirection.Rtl
    // Where the row and the chosen chip are on screen and the chip's width (px): read when the effect runs, never its
    // keys, so neither a scroll by hand nor a count growing a digit starts it. The row's width is its key.
    val place = remember { IntArray(3) }
    var rowWidth by remember { mutableStateOf(0) }
    LaunchedEffect(chosen, rowWidth) {
        if (rowWidth == 0) return@LaunchedEffect
        withFrameNanos {} // the chosen chip's place after this choice's layout
        val chipWidth = place[2]
        if (chipWidth == 0) return@LaunchedEffect
        val left = place[1] - place[0]
        val right = left + chipWidth
        val by = when {
            // A chip wider than the row shows its start.
            chipWidth > rowWidth - 2 * edge -> if (rtl) right - rowWidth + edge else left - edge
            left < 0 -> left - edge
            right > rowWidth -> right - rowWidth + edge
            else -> 0
        }
        // Right to left, the scroll runs from the right edge: a positive step moves the row the other way.
        if (by != 0) scroll.scrollBy((if (rtl) -by else by).toFloat())
    }
    Row(
        Modifier.onGloballyPositioned { place[0] = it.positionInWindow().x.toInt(); rowWidth = it.size.width }
            .horizontalScroll(scroll).padding(horizontal = 12.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        lead()
        for (f in Filter.entries) {
            val n = rows.count { filterMatches(f, it.status) }
            FilterChip(
                selected = f == chosen, onClick = { onChoose(f) }, label = { Text("${filterName(f)} $n") },
                leadingIcon = if (f == chosen) { { Icon(Icons.Filled.Done, contentDescription = null, Modifier.size(FilterChipDefaults.IconSize)) } } else null,
                modifier = if (f == chosen) Modifier.onGloballyPositioned { place[1] = it.positionInWindow().x.toInt(); place[2] = it.size.width } else Modifier,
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
                Text(t("main.noVpn"), style = MaterialTheme.typography.bodyMedium)
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = { openVpnSettings(ctx) }, modifier = Modifier.padding(start = 20.dp)) { Text(t("main.vpnSettings")) }
                Spacer(Modifier.weight(1f))
                TipButton(Icons.Outlined.Close, t("main.dismiss"), t("main.dismissTip")) { model.dismissVpnNote() }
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
private fun Empty() =
    // The block sits in the upper part of the list, nearer the header than the middle.
    EmptyPlaces(Icons.Outlined.Add, t("main.noDownloads"), t("main.emptyHint"), above = 0.5f)

/**
 * A row: the file's icon or thumbnail (a tick once selected), the name, the bar while unfinished, one line of figures,
 * ⏸ ▶ ↻. A tap on the icon selects it, Gmail's way (enhancements.md 2026-12-18); a tap on the rest opens it, even
 * while selecting; a long press opens its menu and selects nothing: Open File, Share File, Share Link, Remove…,
 * Move to Trash…, Delete… (each asks first).
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DownloadListRow(ui: Ui, row: DownloadRow, selected: Boolean) {
    val ctx = LocalContext.current
    val segments by ui.model.segments.collectAsState()
    val thumbnails by ui.model.showThumbnails.collectAsState()
    var menu by remember { mutableStateOf(false) }
    fun fileNow() = row.status.isFinished && row.path?.let { File(it).exists() } == true
    val fileThere = fileNow()
    Box {
    Row(
        Modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .background(if (selected) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent)
            .combinedClickable(
                onClick = {
                    when {
                        // A finished file opens; one whose file is gone opens its screen instead (android-bugs.md).
                        // Looked up at the tap: a file deleted outside the app redraws nothing, so `fileThere` can be stale.
                        fileNow() -> openFile(ctx, row.path!!)
                        else -> ui.go(Screen.Detail(row.id))
                    }
                },
                // Its menu only: selecting is the icon's and Select all's (enhancements.md 2026-12-18).
                onLongClick = { menu = true },
            )
            .padding(end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // The icon (or thumbnail) is the row's check box: ticked circle once selected, its own picture until then.
        val icon = @Composable {
            Icon(
                if (selected) Icons.Filled.CheckCircle else kindIcon(row.kind),
                contentDescription = null,
                tint = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        // Its target is the icon's whole column, the row's height (layout.md, element 34): 16 dp either side of it.
        val selectLabel = if (selected) t("main.unselectRow", "name" to row.name) else t("main.selectRow", "name" to row.name)
        Box(
            Modifier.fillMaxHeight()
                // A tap toggles; a long press opens the row's menu here too (Reviewer: a toggleable swallowed it).
                .combinedClickable(
                    role = Role.Checkbox,
                    onClick = { if (row.id in ui.selection) ui.selection.removeAll { it == row.id } else ui.selection.add(row.id) },
                    onLongClick = { menu = true },
                )
                .semantics { contentDescription = selectLabel; toggleableState = androidx.compose.ui.state.ToggleableState(selected) }
                .padding(start = 16.dp, end = 16.dp, top = 10.dp, bottom = 10.dp)
                .testTag("select-row:${row.name}"),
            contentAlignment = Alignment.Center,
        ) {
            // With thumbnails on, every row's picture or icon takes a 40 dp square, so the names line up.
            if (thumbnails) Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) {
                if (!selected && fileThere && Thumbnails.has(row.kind)) RowThumbnail(row.path!!, row.kind, icon) else icon()
            } else icon()
        }
        Column(Modifier.weight(1f).padding(vertical = 10.dp)) {
            FileName(row.name, style = MaterialTheme.typography.bodyLarge)
            // Finished and failed rows have no bar (mockup): their line says it all.
            if (!row.status.isFinished && !row.status.isFailed) {
                SegmentBar(segments[row.id].orEmpty(), row.size, row.fraction, Modifier.padding(vertical = 5.dp), height = 4)
            }
            // An archive unpacking (§20, P5): the slim bar in the accent, filled to the share of the archive read.
            row.unpackPercent?.let { p ->
                androidx.compose.material3.LinearProgressIndicator(
                    progress = { p.toFloat() / 100f }, drawStopIndicator = {}, gapSize = 0.dp,
                    modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp).height(4.dp).testTag("unpack-bar"),
                )
            }
            // Shrinks a little rather than cut the time left off when a language's words run longer (Spanish); at large
            // text, where it can't shrink, it wraps ("Terminada · 4,2 …" on a 320 dp phone, Designer), each "·" kept
            // with the figure after it, never left at a line's end. A failed unpack's cause and next step may take
            // three lines at any size, so the next step is never cut off (§20).
            Text(rowLine(row).replace(" · ", " ·\u00A0"), maxLines = if (largeText() || row.unpackFailed) 3 else 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall,
                 color = if (row.status.isFailed || row.unpackFailed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                 autoSize = androidx.compose.foundation.text.TextAutoSize.StepBased(minFontSize = 10.sp, maxFontSize = MaterialTheme.typography.bodySmall.fontSize, stepSize = 0.5.sp))
        }
        // 12 dp between the bar and the button. They stay while selecting, so the list doesn't shift under a tap.
        Spacer(Modifier.width(12.dp))
        when {
            row.status.isRunning ->
                TipButton(Icons.Filled.Pause, t("main.pauseRow", "name" to row.name), t("main.pauseRowTip"), look = Look.Round) { ui.pause(listOf(row.id)) }
            // A waiting one starts now (the mockup's ▶ on a Waiting row).
            row.status.isPaused || row.status.isWaiting ->
                TipButton(Icons.Filled.PlayArrow, t("main.resumeRow", "name" to row.name), t("main.resumeRowTip"), look = Look.Round) { ui.model.resume(listOf(row.id)) }
            row.status.isFailed ->
                TipButton(Icons.Outlined.Refresh, t("main.retryRow", "name" to row.name), t("main.retryRowTip"), look = Look.Round) { ui.model.resume(listOf(row.id)) }
            else -> Spacer(Modifier.width(48.dp))
        }
    }
    DropdownMenu(menu, { menu = false }, offset = DpOffset(56.dp, 0.dp), modifier = Modifier.testTag("row-menu")) {
        DropdownMenuItem(text = { Text(t("main.openFile")) }, enabled = fileThere, leadingIcon = { Icon(Icons.AutoMirrored.Outlined.OpenInNew, null) },
            onClick = { menu = false; openFile(ctx, row.path!!) })
        // Unpack (§20, P1): only for a finished archive the core reads, whatever S27 is.
        if (ui.model.core.canUnpack(row.id)) {
            DropdownMenuItem(text = { Text(t("unpackUi.unpack")) }, leadingIcon = { Icon(Icons.Outlined.Unarchive, null) },
                onClick = { menu = false; ui.unpack(row.id) })
        }
        DropdownMenuItem(text = { Text(t("main.shareFile")) }, enabled = fileThere, leadingIcon = { Icon(Icons.Outlined.Share, null) },
            onClick = { menu = false; shareFiles(ctx, listOf(row.path!!)) })
        DropdownMenuItem(text = { Text(t("main.shareLink")) }, leadingIcon = { Icon(Icons.Outlined.Link, null) },
            onClick = { menu = false; shareLink(ctx, row.url, row.name) })
        androidx.compose.material3.HorizontalDivider()
        DropdownMenuItem(text = { Text(t("main.removeDots")) }, leadingIcon = { Icon(Icons.Outlined.PlaylistRemove, null) },
            onClick = { menu = false; ui.ask = Ask.Remove(listOf(row.id)) })
        DropdownMenuItem(text = { Text(t("main.moveToTrashDots")) }, leadingIcon = { Icon(Icons.Outlined.Delete, null) },
            onClick = { menu = false; ui.ask = Ask.Trash(listOf(row.id)) })
        DropdownMenuItem(text = { Text(t("main.deleteDots")) }, leadingIcon = { Icon(Icons.Outlined.DeleteForever, null) },
            onClick = { menu = false; ui.ask = Ask.Delete(listOf(row.id)) })
    }
    }
}

/**
 * Select all as a word over the list (enhancements.md 2026-12-08, I couldn't find the icon at the title row's
 * end), Samsung My Files' "All": a round box lined up with the rows' own, empty, a dash while some are picked, ticked
 * when every download shown is, and its word then reads Deselect all. The whole row is the target.
 */
@Composable
fun SelectAllRow(all: Boolean, some: Boolean, any: Boolean, wide: Boolean = false, onClick: () -> Unit) {
    val word = if (all) t("main.deselectAll") else t("main.selectAll")
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp)
            .clickable(enabled = any, role = androidx.compose.ui.semantics.Role.Button, onClickLabel = word, onClick = onClick)
            .padding(horizontal = 16.dp).testTag("select-all"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // In the rows' own box column: with thumbnails on, a row's circle sits in a 40 dp square (Designer, H28).
        val box = @Composable {
            Icon(
                when { all -> Icons.Filled.CheckCircle; some -> Icons.Filled.RemoveCircle; else -> Icons.Outlined.RadioButtonUnchecked },
                contentDescription = null, tint = if (all || some) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        if (wide) Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) { box() } else box()
        Spacer(Modifier.width(16.dp))
        Text(word, style = MaterialTheme.typography.bodyLarge, fontWeight = androidx.compose.ui.text.font.FontWeight.Bold)
    }
}

/**
 * A failed unpack's message without the archive's name, for places whose title already names it (the row, Info, the
 * notice; §20, P6): "The archive is damaged. Restart to download it again". The core's texts never start with the
 * name; only the whole name goes, so an archive named "a" doesn't take the "a" of "archive".
 */
fun unpackFailure(row: DownloadRow): String =
    row.statusText.replaceFirst(Regex(" " + Regex.escape(row.name) + "(?=[\\s.,:;]|$)"), "")

/** The row's one line: "47% · 1.9 GB of 4.0 GB · 6.2 MB/s · 6 min left" while it runs, else its state and size. */
fun rowLine(row: DownloadRow): String {
    // Nothing fetched and no size known yet: "0 B / Unknown" says nothing (round 3), so it's left out.
    val size = if (row.downloaded == 0uL && row.size == null) "" else row.sizeText
    if (row.unpackFailed) return listOf(unpackFailure(row), size).filter { it.isNotEmpty() }.joinToString(" · ")
    return when (row.status) {
        is DownloadStatus.Failed -> listOf(row.statusText, size).filter { it.isNotEmpty() }.joinToString(" · ")
        DownloadStatus.Downloading -> listOfNotNull(
            row.fraction?.let { "${(it * 100).toInt()}%" }, size, row.speedText, timeLeft(row),
        ).filter { it.isNotEmpty() }.joinToString(" · ")
        else -> listOf(row.statusText, size).filter { it.isNotEmpty() }.distinct().joinToString(" · ")
    }
}

/** "6 min left", or nothing when it isn't known. */
fun timeLeft(row: DownloadRow): String? = row.timeLeftText.ifEmpty { null }?.let { t("main.timeLeft", "time" to it) }

/**
 * Selection mode's own row: Resume · Pause · Remove · Trash · Delete · More, dimmed where they don't apply. Remove,
 * Trash and Delete each ask first (enhancements.md 2026-12-08); Share is in More.
 */
@Composable
private fun SelectionCommands(ui: Ui, rows: List<DownloadRow>) {
    var more by remember { mutableStateOf(false) }
    val ids = rows.map { it.id }
    CommandRow {
        Command(Icons.Outlined.PlayArrow, t("main.resume"), rows.any { it.status.isPaused || it.status.isFailed || it.status.isWaiting }) { ui.model.resume(ids) }
        Command(Icons.Outlined.Pause, t("main.pause"), rows.any { it.status.isRunning || it.status.isWaiting }) { ui.pause(ids) }
        Command(Icons.Outlined.PlaylistRemove, t("common.remove")) { ui.ask = Ask.Remove(ids) }
        Command(Icons.Outlined.Delete, t("main.trash")) { ui.ask = Ask.Trash(ids) }
        Command(Icons.Outlined.DeleteForever, t("common.delete")) { ui.ask = Ask.Delete(ids) }
        Command(Icons.Outlined.MoreVert, t("common.more")) { more = true }
    }
    if (more) MoreSheet(ui, rows) { more = false }
}

/**
 * The footer's line: how many run and how fast, then the queue ("2 active · 3.3 MB/s · Queue running"). A part with
 * nothing to say (no speed yet) is left out, never shown as an empty "·  ·".
 */
fun footerText(active: Int, speed: String, waiting: Int, running: Boolean, queueText: String?): String {
    val parts = buildList {
        if (active > 0) {
            add(t("main.active", "n" to active))
            add(speed)
        } else if (waiting == 0) {
            add(t("main.nothingDownloading"))
        }
        if (running) {
            // The queue button shows that the queue runs (phone/README.md, round 4): the line keeps what waits and
            // what the core adds after its "Queue running" (a schedule, "then quits", a round of retries).
            if (waiting > 0) add(t("main.waiting", "waiting" to waiting))
            // Any count: the core's text can be a moment older than the rows.
            val said = listOf(anyCount("queue.runningWaiting"), Regex(Regex.escape(t("queue.running")))).firstNotNullOfOrNull { r -> queueText?.let { r.matchAt(it, 0) } }
            add(if (said == null) queueText.orEmpty() else queueText!!.substring(said.range.last + 1).removePrefix(", "))
        } else {
            // The same " · " between every part: the core's "Queue stopped, 2 waiting" becomes "Queue stopped · 2 waiting".
            add(if (queueText != null && anyCount("queue.stoppedWaiting").matches(queueText)) t("main.queueStopped") + " · " + t("main.waiting", "waiting" to waiting) else queueText ?: t("main.queueStopped"))
        }
    }
    return parts.filter { it.isNotBlank() }.joinToString(" · ")
}

/** A text with a {n} count, matching any number there. */
private fun anyCount(key: String): Regex = Regex(Regex.escape(t(key, "n" to "\u0000")).replace("\u0000", "\\E\\d+\\Q"))

/** A filter's name in the app's language (read from the table, so a change of language redraws it). */
fun filterName(f: com.dnklhrzmnn.herbsdownloadmanager.core.Filter): String = when (f) {
    com.dnklhrzmnn.herbsdownloadmanager.core.Filter.ALL -> t("filter.all")
    com.dnklhrzmnn.herbsdownloadmanager.core.Filter.DOWNLOADING -> t("filter.downloading")
    com.dnklhrzmnn.herbsdownloadmanager.core.Filter.PAUSED -> t("filter.paused")
    com.dnklhrzmnn.herbsdownloadmanager.core.Filter.FINISHED -> t("filter.finished")
    com.dnklhrzmnn.herbsdownloadmanager.core.Filter.UNFINISHED -> t("filter.unfinished")
}
