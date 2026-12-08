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
import androidx.compose.foundation.layout.heightIn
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
import com.herbertcisneros.herbsdownloadmanager.t
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Where HELP.md is read: the desktop app's page (the Android version has no page of its own). */
const val HELP_PAGE = "https://github.com/dunkelherzmann/herbs-download-manager/blob/main/HELP.md"

private enum class Page { Root, File, Tasks, Remove, Trash, Delete, Help }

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
            openLinks(ui, findLinks(text), t("menu.fromImport"))
        }
    }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { uri ->
        uri ?: return@rememberLauncherForActivityResult
        val ids = ui.targets()
        scope.launch {
            withContext(Dispatchers.IO) { ctx.contentResolver.openOutputStream(uri)?.use { it.write(model.core.linksTree(ids).toByteArray()) } }
            model.showNote(t("menu.linksExported"))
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
                leadingIcon = { Icon(Icons.AutoMirrored.Outlined.ArrowBack, t("common.back")) },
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
                    tile(Icons.Outlined.Add, t("menu.newTab")) { ui.newTab() }
                    tile(IncognitoIcon, t("menu.newIncognitoTab")) { ui.newTab(incognito = true) }
                    tile(Icons.Outlined.StarOutline, t("menu.favorites")) { ui.go(Screen.Favorites) }
                    tile(Icons.Outlined.History, t("menu.history")) { ui.go(Screen.History) }
                }
                if (browser != null) {
                    val places = model.places
                    val url = browser.url
                    val web = url.startsWith("http")
                    GridRow {
                        if (web && places.isFavorite(url)) tile(Icons.Outlined.Star, t("menu.removeFromFavorites")) {
                            val (at, gone) = places.removeFavorite(url) ?: return@tile
                            model.showNote(t("menu.removedFromFavorites"), t("common.undo")) { places.restoreFavorite(at, gone) }
                        } else tile(Icons.Outlined.StarOutline, t("menu.addToFavorites"), web) {
                            places.addFavorite(url, browser.title)
                            model.showNote(t("menu.addedToFavorites"), t("common.undo")) { places.removeFavorite(url) }
                        }
                        tile(Icons.Outlined.Search, t("menu.findInPage"), web) { browser.finding = true }
                        tile(Icons.Outlined.Share, t("common.share"), web) { sharePage(ctx, browser) }
                        tile(Icons.Outlined.DesktopWindows, t("menu.desktopSite"), web, checked = browser.desktop) { browser.useDesktopSite(!browser.desktop) }
                    }
                    GridRow {
                        tile(Icons.AutoMirrored.Outlined.Article, t("menu.readerView"), web && browser.readable) { browser.readerView(true) }
                        tile(Icons.Outlined.Translate, t("menu.translate"), web) { browser.askTranslate = true }
                        tile(Icons.Outlined.PictureAsPdf, t("menu.saveAsPdf"), web) { printPage(ctx, browser, pdf = true) }
                        tile(Icons.Outlined.Print, t("menu.print"), web) { printPage(ctx, browser, pdf = false) }
                    }
                    GridRow {
                        tile(Icons.Outlined.Fullscreen, t("menu.fullScreen"), web) { browser.immersive = true }
                        Spacer(Modifier.weight(3f))
                    }
                }
                HorizontalDivider(Modifier.padding(top = 4.dp))
                sub(t("menu.file"), Page.File)
                sub(t("menu.tasks"), Page.Tasks)
                sub(t("menu.help"), Page.Help)
                HorizontalDivider()
                item(t("menu.trash")) { ui.go(Screen.Trash) }
                item(t("menu.settings")) { ui.go(Screen.Settings) }
                item(t("menu.about")) { ui.ask = Ask.About }
                HorizontalDivider()
                item(t("menu.quit")) { if (rows.any { it.status.isRunning }) ui.ask = Ask.Quit else quit(ui) }
            }
            Page.File -> {
                backTo(Page.Root, t("menu.file"))
                item(t("menu.newDownload")) { ui.newDownload = NewRequest() }
                item(t("menu.browse")) { ui.go(Screen.Browse) }
                item(t("menu.addFromClipboard")) { openLinks(ui, findLinks(clipboardText(ctx)), t("menu.fromClipboard")) }
                item(t("menu.importLinks")) { import.launch(arrayOf("text/*")) }
                item(t("menu.batchDownload")) { ui.ask = Ask.Batch }
                item(t("menu.exportLinks")) { export.launch("Links.txt") }
            }
            Page.Tasks -> {
                backTo(Page.Root, t("menu.tasks"))
                // On the list: every download it shows (or none again, once all are selected).
                if (ui.screen == Screen.Main) {
                    val all = ui.shown.isNotEmpty() && ui.selection.containsAll(ui.shown)
                    item(if (all) t("menu.deselectAll") else t("menu.selectAll"), ui.shown.isNotEmpty()) { ui.selectAllShown() }
                    HorizontalDivider()
                }
                // Resume with nothing selected starts the waiting downloads (spec T2).
                item(t("menu.resume")) { model.resume(targets) }
                item(t("menu.pause"), chosen.isNotEmpty()) { ui.pause(targets) }
                HorizontalDivider()
                item(t("menu.startQueue"), !queue) { model.startQueue() }
                item(t("menu.stopQueue"), queue) { model.stopQueue() }
                HorizontalDivider()
                item(t("menu.stopAll")) { model.stopAll() }
                HorizontalDivider()
                item(t("menu.addMirror"), chosen.size == 1) { ui.ask = Ask.AddMirror(targets[0]) }
                item(t("menu.properties"), chosen.size == 1) { ui.go(Screen.Detail(targets[0])) }
                HorizontalDivider()
                item(t("menu.rename"), chosen.size == 1 && chosen[0].status.isFinished) { ui.ask = Ask.Rename(targets[0]) }
                item(t("menu.moveTo"), chosen.size == 1 && chosen[0].status.isFinished) { ui.ask = Ask.Move(targets[0]) }
                item(t("menu.note"), chosen.size == 1) { ui.ask = Ask.Note(targets[0]) }
                HorizontalDivider()
                sub(t("common.remove"), Page.Remove)
                sub(t("menu.moveToTrash"), Page.Trash)
                sub(t("common.delete"), Page.Delete)
            }
            // Remove keeps the files where they are, Move to Trash keeps them in ☰ ▸ Trash, Delete deletes them for good;
            // each asks first, so every item ends in "…" (enhancements.md 2026-12-08).
            Page.Remove, Page.Trash, Page.Delete -> {
                backTo(Page.Tasks, when (page) { Page.Remove -> t("common.remove"); Page.Trash -> t("menu.moveToTrash"); else -> t("common.delete") })
                // The page read now: closing the menu (before the item's action runs) sets it back to Root, which read
                // as Delete (SelectionTest.tasksHasRemove).
                val which = page
                val act: (List<ULong>) -> Unit = { ids ->
                    ui.ask = when (which) { Page.Remove -> Ask.Remove(ids); Page.Trash -> Ask.Trash(ids); else -> Ask.Delete(ids) }
                }
                item(t("menu.selectedAsk"), chosen.isNotEmpty()) { act(targets) }
                HorizontalDivider()
                val finished = rows.filter { it.status.isFinished }.map { it.id }
                val unfinished = rows.filter { !it.status.isFinished }.map { it.id }
                val missing = rows.filter { it.status.isFinished && it.path?.let { p -> !java.io.File(p).exists() } != false }.map { it.id }
                item(t("menu.allFinishedAsk"), finished.isNotEmpty()) { act(finished) }
                item(t("menu.allUnfinishedAsk"), unfinished.isNotEmpty()) { act(unfinished) }
                item(t("menu.allMissingFilesAsk"), missing.isNotEmpty()) { act(missing) }
                item(t("menu.entireListAsk"), rows.isNotEmpty()) { act(rows.map { it.id }) }
            }
            Page.Help -> {
                backTo(Page.Root, t("menu.help"))
                item(t("menu.helpItem")) { openLink(ctx, HELP_PAGE) }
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
    // At least 72 dp, taller when a language's two-line name needs it (Spanish "Nueva pestaña de incógnito").
    Row(Modifier.fillMaxWidth().height(androidx.compose.foundation.layout.IntrinsicSize.Min).heightIn(min = 72.dp).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically, content = content)

/** A tile of the grid: a 20 dp icon in a 44 × 36 dp rounded box over its 11 sp name (a tick when it's on). */
@Composable
private fun RowScope.Tile(icon: ImageVector, name: String, enabled: Boolean, checked: Boolean, onClick: () -> Unit) {
    val alpha = if (enabled) 1f else 0.38f
    Column(
        Modifier.weight(1f).fillMaxHeight().clickable(enabled = enabled, role = Role.Button, onClick = onClick).testTag("tile:$name")
            // A switch's tile (Desktop Site) says it's on, as its tint shows.
            .semantics { if (checked) stateDescription = t("menu.on") },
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
        if (checked) Text(t("menu.on"), fontSize = 10.sp, color = MaterialTheme.colorScheme.primary)
    }
}

fun clipboardText(ctx: Context): String {
    val cm = ctx.getSystemService(ClipboardManager::class.java)
    return cm.primaryClip?.let { clip -> (0 until clip.itemCount).joinToString("\n") { clip.getItemAt(it).coerceToText(ctx).toString() } }.orEmpty()
}

/** One link opens New Download; several open Add Links; none says so. */
fun openLinks(ui: Ui, links: List<String>, from: String) {
    when (links.size) {
        0 -> ui.model.showNote(t("menu.noLinksIn", "from" to from))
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

