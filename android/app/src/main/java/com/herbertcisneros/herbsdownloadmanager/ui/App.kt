package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import com.herbertcisneros.herbsdownloadmanager.AppModel
import com.herbertcisneros.herbsdownloadmanager.browser.HiddenPages
import com.herbertcisneros.herbsdownloadmanager.Background

/** The app's screens; the list is always at the bottom of the stack. */
sealed interface Screen {
    data object Main : Screen
    data class Detail(val id: ULong) : Screen
    data object Settings : Screen
    data object SignIns : Screen
    data object Trash : Screen
    /** Add Links: several links from a share, the clipboard, a page, Import Links or Batch Download. */
    data class AddLinks(val links: List<String>, val from: String, val page: String? = null) : Screen
    data object Browse : Screen
    /** The browser's History and Favorites (layout.md [49–51]), reached from its ☰. */
    data object History : Screen
    data object Favorites : Screen
}

/** The questions and small forms shown over a screen (layout.md's Questions and the ☰ commands' dialogs). */
sealed interface Ask {
    data object About : Ask
    data object Quit : Ask
    data class Delete(val ids: List<ULong>) : Ask
    data class PauseAnyway(val ids: List<ULong>) : Ask
    data class Restart(val ids: List<ULong>) : Ask
    data class Rename(val id: ULong) : Ask
    data class Move(val id: ULong) : Ask
    data class Note(val id: ULong) : Ask
    data class AddMirror(val id: ULong) : Ask
    data object Batch : Ask
}

/** What New Download opens with: a link and what's known of it (a page's download brings its name and size). */
data class NewRequest(
    val url: String = "",
    val name: String? = null,
    val size: ULong? = null,
    val referer: String? = null,
    val cookies: String? = null,
    val userAgent: String? = null,
    val from: String? = null,
) {
    /** What the page that started this download asks the link's server with, while the link is still the page's. */
    fun pageFor(link: String): com.herbertcisneros.herbsdownloadmanager.core.PageRequest? =
        if (link == url && (referer != null || cookies != null || userAgent != null))
            com.herbertcisneros.herbsdownloadmanager.core.PageRequest(referer, cookies, userAgent) else null
}

/** The state every screen shares: where we are, the question open, the selection, New Download. */
class Ui(val model: AppModel, val finish: () -> Unit) {
    val stack = mutableStateListOf<Screen>(Screen.Main)
    var ask by mutableStateOf<Ask?>(null)
    var newDownload by mutableStateOf<NewRequest?>(null)
    val selection = mutableStateListOf<ULong>()
    /** The downloads the list shows now (its chip and search), for Select All. */
    var shown by mutableStateOf<List<ULong>>(emptyList())

    /** Select All, or Deselect All once every download shown is selected (enhancements.md 2026-12-03). */
    fun selectAllShown() {
        if (shown.isNotEmpty() && selection.containsAll(shown)) selection.clear()
        else selection.addAll(shown.filter { it !in selection })
    }
    /** Called once New Download added its link (the share entry says so in a short message, then closes). */
    var onAdded: ((name: String, started: Boolean) -> Unit)? = null
    val screen get() = stack.last()
    /** Set by the activity: asks Android for these permissions, then runs the step whatever the answer. */
    var askPermissions: ((List<String>, () -> Unit) -> Unit)? = null

    /**
     * Adds: the first add asks for what downloads need (notifications from Android 13, saving into Download up to
     * Android 10) before it adds; later ones add at once.
     */
    fun adding(add: () -> Unit) {
        val wanted = Background.permissionsToAsk(model.ctx)
        val ask = askPermissions
        if (wanted.isEmpty() || ask == null) return add()
        // Asked once, counted when Android answers: an add lost with the window is asked again at the next one.
        ask(wanted) { Background.askedPermissions(model.ctx); add() }
    }

    fun go(s: Screen) {
        stack.add(s)
    }

    fun back() {
        if (stack.size > 1) stack.removeAt(stack.lastIndex) else finish()
    }

    /** Back to the list from anywhere (Downloads in the browser). */
    fun home() {
        while (stack.size > 1) stack.removeAt(stack.lastIndex)
    }

    /** The downloads ☰ ▸ Tasks acts on: the open Download screen's, or the selection. */
    fun targets(): List<ULong> = when (val s = screen) {
        is Screen.Detail -> listOf(s.id)
        else -> selection.toList()
    }

    /** Pause, asking first for downloads that would start over (android-bugs.md: Windows paused without asking). */
    fun pause(ids: List<ULong>) {
        val rows = model.rows.value.filter { it.id in ids }
        if (rows.any { !it.resumable }) ask = Ask.PauseAnyway(ids) else model.pause(ids)
    }
}

@Composable
fun App(ui: Ui) {
    BackHandler(enabled = ui.stack.size > 1) { ui.back() }
    when (val s = ui.screen) {
        Screen.Main -> MainScreen(ui)
        is Screen.Detail -> DetailScreen(ui, s.id)
        Screen.Settings -> SettingsScreen(ui)
        Screen.SignIns -> SignInsScreen(ui)
        Screen.Trash -> TrashScreen(ui)
        is Screen.AddLinks -> AddLinksScreen(ui, s)
        Screen.Browse -> BrowseScreen(ui)
        Screen.History -> HistoryScreen(ui)
        Screen.Favorites -> FavoritesScreen(ui)
    }
    HiddenPages()
    ui.newDownload?.let { NewDownloadSheet(ui, it) }
    ui.ask?.let { Questions(ui, it) }
}

/** For [Ui.askPermissions]: made while the activity is being created, as Android requires. */
fun ComponentActivity.permissionAsker(): (List<String>, () -> Unit) -> Unit {
    var then: (() -> Unit)? = null
    val launcher = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { then?.invoke(); then = null }
    return { permissions, next -> then = next; launcher.launch(permissions.toTypedArray()) }
}
