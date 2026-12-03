package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.automirrored.outlined.Article
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.DesktopWindows
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.PictureAsPdf
import androidx.compose.material.icons.outlined.Print
import androidx.compose.material.icons.outlined.Fullscreen
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.Star
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material.icons.outlined.Translate
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.ui.Alignment
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.foundation.layout.fillMaxSize
import android.content.ClipboardManager
import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.herbertcisneros.herbsdownloadmanager.core.findLinks
import com.herbertcisneros.herbsdownloadmanager.isFinished
import com.herbertcisneros.herbsdownloadmanager.isRunning
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Where HELP.md is read: the desktop app's page (the Android version has no page of its own). */
const val HELP_PAGE = "https://github.com/dunkelherzmann/herbs-download-manager/blob/main/HELP.md"

private enum class Page { Root, File, Tasks, Trash, Delete, Help }

/**
 * ☰ Main Menu (layout.md [66, 105]), one sheet on every tab: a grid of labelled icons (New Tab, New Incognito Tab,
 * Favorites, History; on a web page's tab its tools too), then the app's menu as text: File, Tasks (with Delete), Help,
 * Trash, Settings, About and Quit. A submenu takes the sheet's place, with ← to go back. Tasks acts on the selection,
 * or on the download whose tab is in sight.
 */
@Composable
fun MainMenu(ui: Ui, open: Boolean, onClose: () -> Unit) {
    val browser = if (ui.screen is Screen.Web && !ui.showTabs) com.herbertcisneros.herbsdownloadmanager.browser.Browser.shown else null
    var page by remember { mutableStateOf(Page.Root) }
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val model = ui.model
    val close = { page = Page.Root; onClose() }
    val import = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri ?: return@rememberLauncherForActivityResult
        scope.launch {
            val text = withContext(Dispatchers.IO) { ctx.contentResolver.openInputStream(uri)?.use { it.readBytes().decodeToString() } }.orEmpty()
            openLinks(ui, findLinks(text), "Import Links")
        }
    }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { uri ->
        uri ?: return@rememberLauncherForActivityResult
        val ids = ui.targets()
        scope.launch {
            withContext(Dispatchers.IO) { ctx.contentResolver.openOutputStream(uri)?.use { it.write(model.core.linksTree(ids).toByteArray()) } }
            model.showNote("Links exported")
        }
    }
    MenuWindow(open, close) {
        @Composable fun item(text: String, enabled: Boolean = true, action: () -> Unit) =
            DropdownMenuItem(text = { Text(text) }, enabled = enabled, onClick = { close(); action() })
        @Composable fun sub(text: String, to: Page) =
            DropdownMenuItem(text = { Text(text) }, onClick = { page = to }, trailingIcon = { Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, null) })
        // A submenu's title: ← then its name, left-aligned, over a line.
        @Composable fun backTo(to: Page, title: String) {
            DropdownMenuItem(
                text = { Text(title, fontWeight = FontWeight.Bold) }, onClick = { page = to },
                leadingIcon = { Icon(Icons.AutoMirrored.Outlined.ArrowBack, "Back") },
            )
            HorizontalDivider()
        }
        val targets = ui.targets()
        val rows = model.rows.value
        val chosen = rows.filter { it.id in targets }
        val queue = model.queueRunning.value
        when (page) {
            Page.Root -> {
                @Composable fun RowScope.tile(icon: ImageVector, name: String, enabled: Boolean = true, checked: Boolean = false, action: () -> Unit) =
                    Tile(icon, name, enabled, checked) { close(); action() }
                GridRow {
                    tile(Icons.Outlined.Add, "New Tab") { ui.newTab() }
                    tile(IncognitoIcon, "New Incognito Tab") { ui.newTab(incognito = true) }
                    tile(Icons.Outlined.StarOutline, "Favorites") { ui.go(Screen.Favorites) }
                    tile(Icons.Outlined.History, "History") { ui.go(Screen.History) }
                }
                if (browser != null) {
                    val places = model.places
                    val url = browser.url
                    val web = url.startsWith("http")
                    GridRow {
                        if (web && places.isFavorite(url)) tile(Icons.Outlined.Star, "Remove from Favorites") {
                            val (at, gone) = places.removeFavorite(url) ?: return@tile
                            model.showNote("Removed from Favorites", "Undo") { places.restoreFavorite(at, gone) }
                        } else tile(Icons.Outlined.StarOutline, "Add to Favorites", web) {
                            places.addFavorite(url, browser.title)
                            model.showNote("Added to Favorites", "Undo") { places.removeFavorite(url) }
                        }
                        tile(Icons.Outlined.Search, "Find in Page", web) { browser.finding = true }
                        tile(Icons.Outlined.Share, "Share", web) { sharePage(ctx, browser) }
                        tile(Icons.Outlined.DesktopWindows, "Desktop Site", web, checked = browser.desktop) { browser.useDesktopSite(!browser.desktop) }
                    }
                    GridRow {
                        tile(Icons.AutoMirrored.Outlined.Article, "Reader View", web && browser.readable) { browser.readerView(true) }
                        tile(Icons.Outlined.Translate, "Translate", web) { browser.askTranslate = true }
                        tile(Icons.Outlined.PictureAsPdf, "Save as PDF", web) { printPage(ctx, browser, pdf = true) }
                        tile(Icons.Outlined.Print, "Print", web) { printPage(ctx, browser, pdf = false) }
                    }
                    GridRow {
                        tile(Icons.Outlined.Fullscreen, "Full Screen", web) { browser.immersive = true }
                        Spacer(Modifier.weight(3f))
                    }
                }
                HorizontalDivider(Modifier.padding(top = 4.dp))
                sub("File", Page.File)
                sub("Tasks", Page.Tasks)
                sub("Help", Page.Help)
                HorizontalDivider()
                item("Trash") { ui.go(Screen.Trash) }
                item("Settings") { ui.go(Screen.Settings) }
                item("About Herb's Download Manager") { ui.ask = Ask.About }
                HorizontalDivider()
                item("Quit Herb's DM") { if (rows.any { it.status.isRunning }) ui.ask = Ask.Quit else quit(ui) }
            }
            Page.File -> {
                backTo(Page.Root, "File")
                item("New Download…") { ui.newDownload = NewRequest() }
                item("Browse") { ui.go(Screen.Browse) }
                item("Add from Clipboard") { openLinks(ui, findLinks(clipboardText(ctx)), "the clipboard") }
                item("Import Links…") { import.launch(arrayOf("text/*")) }
                item("Batch Download…") { ui.ask = Ask.Batch }
                item("Export Links…") { export.launch("Links.txt") }
            }
            Page.Tasks -> {
                backTo(Page.Root, "Tasks")
                // On the list: every download it shows (or none again, once all are selected).
                if (ui.screen == Screen.Main) {
                    val all = ui.shown.isNotEmpty() && ui.selection.containsAll(ui.shown)
                    item(if (all) "Deselect All" else "Select All", ui.shown.isNotEmpty()) { ui.selectAllShown() }
                    HorizontalDivider()
                }
                // Resume with nothing selected starts the waiting downloads (spec T2).
                item("Resume") { model.resume(targets) }
                item("Pause", chosen.isNotEmpty()) { ui.pause(targets) }
                HorizontalDivider()
                item("Start Queue", !queue) { model.startQueue() }
                item("Stop Queue", queue) { model.stopQueue() }
                HorizontalDivider()
                item("Stop All") { model.stopAll() }
                HorizontalDivider()
                item("Add Mirror…", chosen.size == 1) { ui.ask = Ask.AddMirror(targets[0]) }
                item("Properties", chosen.size == 1) { ui.go(Screen.Detail(targets[0])) }
                HorizontalDivider()
                item("Rename…", chosen.size == 1 && chosen[0].status.isFinished) { ui.ask = Ask.Rename(targets[0]) }
                item("Move To…", chosen.size == 1 && chosen[0].status.isFinished) { ui.ask = Ask.Move(targets[0]) }
                item("Note…", chosen.size == 1) { ui.ask = Ask.Note(targets[0]) }
                HorizontalDivider()
                sub("Move to Trash", Page.Trash)
                sub("Delete", Page.Delete)
            }
            // Move to Trash keeps the files in ☰ ▸ Trash, with Undo; Delete deletes them for good, asking first
            // (enhancements.md 2026-12-03).
            Page.Trash, Page.Delete -> {
                val trash = page == Page.Trash
                backTo(Page.Tasks, if (trash) "Move to Trash" else "Delete")
                val act: (List<ULong>) -> Unit = { ids -> if (trash) { ui.selection.removeAll(ids); model.trash(ids) } else ui.ask = Ask.Delete(ids) }
                val dots = if (trash) "" else "…"
                item("Selected$dots", chosen.isNotEmpty()) { act(targets) }
                HorizontalDivider()
                val finished = rows.filter { it.status.isFinished }.map { it.id }
                val unfinished = rows.filter { !it.status.isFinished }.map { it.id }
                val missing = rows.filter { it.status.isFinished && it.path?.let { p -> !java.io.File(p).exists() } != false }.map { it.id }
                item("All Finished$dots", finished.isNotEmpty()) { act(finished) }
                item("All Unfinished$dots", unfinished.isNotEmpty()) { act(unfinished) }
                item("All Missing Files$dots", missing.isNotEmpty()) { act(missing) }
                item("Entire List$dots", rows.isNotEmpty()) { act(rows.map { it.id }) }
            }
            Page.Help -> {
                backTo(Page.Root, "Help")
                item("Herb's Download Manager Help") { openLink(ctx, HELP_PAGE) }
            }
        }
    }
}

/** The menu's sheet [66]: rises from the bottom over the tab, its handle on top, ending at its last item. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MenuWindow(open: Boolean, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    if (!open) return
    ModalBottomSheet(onDismissRequest = onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
                     modifier = Modifier.testTag("menu")) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 8.dp), content = content)
    }
}

/** A row of the menu's grid: four tiles. */
@Composable
private fun GridRow(content: @Composable RowScope.() -> Unit) =
    Row(Modifier.fillMaxWidth().height(72.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically, content = content)

/** A tile of the grid: a 20 dp icon in a 44 × 36 dp rounded box over its 11 sp name (a tick when it's on). */
@Composable
private fun RowScope.Tile(icon: ImageVector, name: String, enabled: Boolean, checked: Boolean, onClick: () -> Unit) {
    val alpha = if (enabled) 1f else 0.38f
    Column(
        Modifier.weight(1f).fillMaxHeight().clickable(enabled = enabled, role = Role.Button, onClick = onClick).testTag("tile:$name")
            // A switch's tile (Desktop Site) says it's on, as its tint shows.
            .semantics { if (checked) stateDescription = "On" },
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Top,
    ) {
        // Every icon on one line, a two-line name wrapping downward.
        Spacer(Modifier.height(8.dp))
        Box(Modifier.size(44.dp, 36.dp).background(
            if (checked) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceContainerHighest, RoundedCornerShape(12.dp)),
            contentAlignment = Alignment.Center) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurface.copy(alpha = alpha))
        }
        Text(name, fontSize = 11.sp, lineHeight = 13.sp, maxLines = 2, textAlign = TextAlign.Center,
             color = MaterialTheme.colorScheme.onSurface.copy(alpha = alpha), modifier = Modifier.padding(top = 4.dp, start = 2.dp, end = 2.dp))
        if (checked) Text("On", fontSize = 10.sp, color = MaterialTheme.colorScheme.primary)
    }
}

fun clipboardText(ctx: Context): String {
    val cm = ctx.getSystemService(ClipboardManager::class.java)
    return cm.primaryClip?.let { clip -> (0 until clip.itemCount).joinToString("\n") { clip.getItemAt(it).coerceToText(ctx).toString() } }.orEmpty()
}

/** One link opens New Download; several open Add Links; none says so. */
fun openLinks(ui: Ui, links: List<String>, from: String) {
    when (links.size) {
        0 -> ui.model.showNote("No links in $from")
        1 -> ui.newDownload = NewRequest(links[0])
        else -> ui.go(Screen.AddLinks(links, from))
    }
}

/** Quit Herb's DM: pauses what runs (it goes on at the next launch, §10), stops the service and closes the app. */
fun quit(ui: Ui) {
    // Incognito ends with the app (layout.md [52]).
    if (com.herbertcisneros.herbsdownloadmanager.browser.Browser.incognitoPages.isNotEmpty()) ui.leaveIncognito()
    // Every page closes with it (a cached process mustn't keep a page playing), after the tabs are saved as they are
    // and with nothing left to save them again from pages that are gone.
    val browser = com.herbertcisneros.herbsdownloadmanager.browser.Browser
    ui.saveTabs()
    browser.onStateChange = null
    browser.reset()
    Ui.forget()
    ui.model.quit()
    ui.finish()
}

