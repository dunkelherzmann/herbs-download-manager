package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import android.content.ClipboardManager
import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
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

private enum class Page { Root, File, Tasks, Delete, Help }

/**
 * ☰ Main Menu (layout.md): File, Tasks (with Delete), Help, then Trash, Settings, About and Quit. A submenu replaces
 * the menu, with ← to go back. Tasks acts on the selection, or on the open Download screen's download.
 */
@Composable
fun MainMenu(ui: Ui, open: Boolean, onClose: () -> Unit) {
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
    // The screen dims behind the open menu, as behind a dialog: a popup of its own over the whole window, under the
    // menu's. A tap on it reaches the menu's popup first, which closes.
    if (open) {
        Popup(popupPositionProvider = WholeWindow) {
            Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.32f)))
        }
    }
    // One width for the menu and its submenus, so a submenu takes the menu's place exactly.
    DropdownMenu(expanded = open, onDismissRequest = close, modifier = Modifier.width(280.dp)) {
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
                // Resume with nothing selected starts the waiting downloads (spec T2).
                item("Resume") { model.resume(targets) }
                item("Pause", chosen.isNotEmpty()) { ui.pause(targets) }
                HorizontalDivider()
                item("Start Queue", !queue) { model.startQueue() }
                item("Stop Queue", queue) { model.stopQueue() }
                HorizontalDivider()
                item("Stop All") { model.stopAll() }
                HorizontalDivider()
                item("Add Mirror…", chosen.size == 1 && !chosen[0].status.isFinished) { ui.ask = Ask.AddMirror(targets[0]) }
                item("Properties", chosen.size == 1) { ui.go(Screen.Detail(targets[0])) }
                HorizontalDivider()
                item("Rename…", chosen.size == 1 && chosen[0].status.isFinished) { ui.ask = Ask.Rename(targets[0]) }
                item("Move To…", chosen.size == 1 && chosen[0].status.isFinished) { ui.ask = Ask.Move(targets[0]) }
                item("Note…", chosen.size == 1) { ui.ask = Ask.Note(targets[0]) }
                HorizontalDivider()
                sub("Delete", Page.Delete)
            }
            Page.Delete -> {
                backTo(Page.Tasks, "Delete")
                item("Selected…", chosen.isNotEmpty()) { ui.ask = Ask.Delete(targets) }
                HorizontalDivider()
                val finished = rows.filter { it.status.isFinished }.map { it.id }
                val unfinished = rows.filter { !it.status.isFinished }.map { it.id }
                val missing = rows.filter { it.status.isFinished && it.path?.let { p -> !java.io.File(p).exists() } != false }.map { it.id }
                item("All Finished…", finished.isNotEmpty()) { ui.ask = Ask.Delete(finished) }
                item("All Unfinished…", unfinished.isNotEmpty()) { ui.ask = Ask.Delete(unfinished) }
                item("All Missing Files…", missing.isNotEmpty()) { ui.ask = Ask.Delete(missing) }
                item("Entire List…", rows.isNotEmpty()) { ui.ask = Ask.Delete(rows.map { it.id }) }
            }
            Page.Help -> {
                backTo(Page.Root, "Help")
                item("Herb's Download Manager Help") { openLink(ctx, HELP_PAGE) }
            }
        }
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
    ui.model.quit()
    ui.finish()
}

/** A popup over the whole window, from its top-left corner. */
private object WholeWindow : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize) = IntOffset.Zero
}
