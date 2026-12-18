package com.dnklhrzmnn.herbsdownloadmanager.ui

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import com.dnklhrzmnn.herbsdownloadmanager.AppModel
import com.dnklhrzmnn.herbsdownloadmanager.browser.HiddenPages
import com.dnklhrzmnn.herbsdownloadmanager.Background
import com.dnklhrzmnn.herbsdownloadmanager.t
import com.dnklhrzmnn.herbsdownloadmanager.tn

/**
 * The app's screens (design/android/phone/layout.md, the grammar): two homes, Downloads and a web page, each a tab;
 * every other screen is pushed over the one it was opened from, with ← in its top app bar.
 */
sealed interface Screen {
    /** The Downloads tab's list. */
    data object Main : Screen
    data class Detail(val id: ULong) : Screen
    data object Settings : Screen
        /** Settings ▸ Language, a page of the Settings tab. */
    data object Language : Screen
    /** Settings ▸ Site permissions, a page of the Settings tab [92]. */
    data object SitePermissions : Screen
    /** Settings ▸ Categories (P11), and one category's screen (P12; `key` null for New category). */
    data object Categories : Screen
    data class Category(val key: String?) : Screen
    data object Trash : Screen
    /** Add Links: several links from a share, the clipboard, a page, Import Links or Batch Download. */
    data class AddLinks(val links: List<String>, val from: String, val page: String? = null) : Screen
    /** A web page's tab: its page is `Browser.pages[page]`, made when the tab is first shown. */
    data class Web(val page: Long, val incognito: Boolean = false) : Screen
    /** Browse (☰ ▸ File ▸ Browse, the Downloads tab's Browse): the web tab last in sight, or a new one. */
    data object Browse : Screen
    /** The browser's History and Favorites (layout.md [49–51]), reached from its ☰. */
    data object History : Screen
    data object Favorites : Screen
}

/** The questions and small forms shown over a screen (layout.md's Questions and the ☰ commands' dialogs). */
sealed interface Ask {
    data object About : Ask
    data object Quit : Ask
    data class Remove(val ids: List<ULong>) : Ask
    data class Trash(val ids: List<ULong>) : Ask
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
    /** From an incognito page: its cookies are used for this download, never kept. */
    val incognito: Boolean = false,
    /** Handed over by another app's Open with (Part III §5.1): a page opens in a new tab rather than as a download. */
    val openPage: Boolean = false,
) {
    /** What the page that started this download asks the link's server with, while the link is still the page's. */
    fun pageFor(link: String): com.dnklhrzmnn.herbsdownloadmanager.core.PageRequest? =
        if (link == url && (referer != null || cookies != null || userAgent != null))
            com.dnklhrzmnn.herbsdownloadmanager.core.PageRequest(referer, cookies, userAgent) else null
}

/**
 * A tab: its home (Downloads, or a web page), the screens pushed over it, newest last, and the tab that opened it (Back
 * at its home shows that one). A web tab after a restart keeps its page's saved state until it is first shown.
 */
class AppTab(val id: Long, first: Screen, val openedBy: Long?) {
    val stack = mutableStateListOf(first)
    val root: Screen get() = stack.first()
    /** A restored web tab's page, before it's made: its title, address and Gecko's saved state. */
    var savedTitle: String = ""
    var savedUrl: String = ""
    var savedState: String? = null
    /** Opened by Browser (the globe): a blank page shows its tiles with the field unfocused and no keyboard. */
    var quiet = false
    /** Settings' place in its list, kept while it's covered, and the group at the middle of the view. */
    val settingsScroll = androidx.compose.foundation.ScrollState(0)
    var settingsGroup by androidx.compose.runtime.mutableStateOf("")
}

/** The state every screen shares: the tabs, the one in sight, the question open, the selection, New Download. */
class Ui(val model: AppModel, var finish: () -> Unit) {
    /** Every tab, Downloads first (it can't be closed [98]). */
    val tabs = mutableStateListOf(AppTab(0, Screen.Main, null))
    var currentId by mutableStateOf(0L)
        private set
    /**
     * Where Found on this page was let go away from its home, in px from home, the same in every tab; null at home. A
     * restart (a new Ui) puts it home.
     */
    var foundAway by mutableStateOf<androidx.compose.ui.geometry.Offset?>(null)
    /** The tab shown before this one (leaving incognito goes back to it). */
    var cameFrom by mutableStateOf<Long?>(null)
        private set
    /** Tabs, the page of every tab (the tab button), and ☰'s sheet. */
    var showTabs by mutableStateOf(false)
    /** The mode Tabs shows: incognito tabs or your own, one at a time [111–115]. */
    var tabsIncognito by mutableStateOf(false)
        private set

    /** Whether the tab button counts incognito tabs now: Tabs' mode, or the tab in sight's. */
    val incognitoMode: Boolean get() = if (showTabs) tabsIncognito else (screen as? Screen.Web)?.incognito == true

    /** A tap on the tab button: Tabs, in the mode of the tab in sight; again, back to that tab. */
    fun toggleTabs() {
        if (!showTabs) tabsIncognito = (screen as? Screen.Web)?.incognito == true
        showTabs = !showTabs
    }

    /** A long press on the tab button, from any tab: Tabs in the other mode, normal ↔ incognito both ways [111]. */
    fun switchTabsMode() {
        tabsIncognito = !incognitoMode
        showTabs = true
        model.showNote(t(if (tabsIncognito) "tabs.nowIncognito" else "tabs.nowNormal"))
    }
    var menu by mutableStateOf(false)
    private var nextTab = 1L
    var ask by mutableStateOf<Ask?>(null)
    var newDownload by mutableStateOf<NewRequest?>(null)
    /** The server login asked for now ([LoginAsk]), and the downloads already asked for, once per failure. */
    var login by mutableStateOf<Login?>(null)
    val loginAsks = LoginAsks()
    /** Archives Unpack was asked for by hand: their password box says Cancel, not Skip (§20, P3). */
    val unpackedByHand = mutableSetOf<ULong>()

    /** Unpack from an archive's menu or its screen: a password it asks for then says Cancel. */
    fun unpack(id: ULong) {
        unpackedByHand += id
        model.unpack(listOf(id))
    }
    val selection = mutableStateListOf<ULong>()
    /** The downloads the list shows now (its chip and search), for Select All. */
    var shown by mutableStateOf<List<ULong>>(emptyList())

    /** Select All, or Deselect All once every download shown is selected (enhancements.md 2026-12-03). */
    fun selectAllShown() {
        if (shown.isNotEmpty() && selection.containsAll(shown)) selection.clear()
        else selection.addAll(shown.filter { it !in selection })
    }
    val current: AppTab get() = tabs.firstOrNull { it.id == currentId } ?: tabs.first()
    val screen: Screen get() = current.stack.last()
    /** Set by the activity: asks Android for these permissions, then runs the step whatever the answer. */
    var askPermissions: ((List<String>, () -> Unit) -> Unit)? = null
    private val tabsFile = java.io.File(model.dataDir, "tabs.json")

    /** The web tab last in sight (declared before `init`, which restores it). */
    private var lastWeb: Long? = null
    /** The normal web tab last in sight: Leave goes back to it. */
    private var lastNormalWeb: Long? = null

    companion object {
        /** The window's Ui, the last one made (tests reach the tabs through it). */
        @Volatile var last: Ui? = null
            private set

        /**
         * The main window's Ui, kept for the process: turning the phone, a theme change or reopening the app after Back
         * makes a new activity, which takes the same tabs and live pages back (a new Ui would reload every tab and
         * leave the old pages, incognito ones too, running with no tab). A new list (a test's) makes a new one.
         */
        fun forMain(model: AppModel, finish: () -> Unit): Ui =
            last?.takeIf { it.model === model }?.also { it.finish = finish } ?: Ui(model, finish)

        /** Tests: the next window starts as after a restart of the app (its tabs read back from tabs.json). */
        fun forget() { last = null }
    }

    init {
        start()
    }

    /** The main window's start: its tabs read back, the browser's callbacks wired to it. */
    private fun start() {
        last = this
        restoreTabs()
        val browser = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        browser.onNewWindow = { opener, page ->
            val tab = openTab(Screen.Web(page.id, page.incognito), openedBy = tabOf(opener.id)?.id)
            switchTo(tab.id)
        }
        browser.onCloseRequest = { page -> tabOf(page.id)?.let { close(it.id) } }
        browser.onDownload = { newDownload = it }
        browser.onStateChange = { saveTabs() }
        browser.onNote = { model.showNote(it) }
        com.dnklhrzmnn.herbsdownloadmanager.browser.SitePermissions.askAndroid = { wanted, done ->
            val ask = askPermissions
            if (ask == null) done(false)
            else ask(wanted) {
                done(wanted.all { androidx.core.content.ContextCompat.checkSelfPermission(model.ctx, it) == android.content.pm.PackageManager.PERMISSION_GRANTED })
            }
        }
    }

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

    /** The web tab showing page `id`. */
    fun tabOf(page: Long): AppTab? = tabs.firstOrNull { (it.root as? Screen.Web)?.page == page }

    /**
     * Goes to a screen: Downloads is its home; Browse shows the web tab last in sight, or opens one; every other screen
     * is pushed over the screen in sight (back to it if it's already open there), and ← or Back returns.
     */
    fun go(s: Screen) {
        showTabs = false
        when (s) {
            Screen.Main -> home()
            Screen.Browse -> browse()
            is Screen.Web -> tabOf(s.page)?.let { switchTo(it.id) }
            else -> push(s)
        }
    }

    /** A screen pushed over the one in sight; one already open in this tab comes back to the top instead. */
    private fun push(s: Screen) {
        val stack = current.stack
        val at = stack.indexOf(s)
        if (at > 0) while (stack.size > at + 1) stack.removeAt(stack.lastIndex)
        else if (at < 0) stack.add(s)
    }

    /** Whether the screen in sight is pushed over a home (it has ← and no bottom row). */
    val pushed: Boolean get() = !showTabs && current.stack.size > 1

    /**
     * Browse: the web tab last in sight (a normal one), or a new tab. Either way no keyboard: a blank one shows
     * Favorites and Most visited, and typing waits for a tap on the address field.
     */
    fun browse() {
        val web = lastWeb?.let { id -> tabs.firstOrNull { it.id == id } } ?: tabs.lastOrNull { (it.root as? Screen.Web)?.incognito == false }
        if (web != null) { web.quiet = true; switchTo(web.id) } else newTab(quiet = true)
    }

    /** ☰ ▸ New Tab, Tabs ▸ New Tab: a blank web tab just after the one in sight [56]. */
    fun newTab(incognito: Boolean = false, openedBy: Long? = null, quiet: Boolean = false): AppTab {
        showTabs = false
        val browser = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        return openTab(Screen.Web(browser.newId(), incognito), openedBy).also { it.quiet = quiet; switchTo(it.id) }
    }

    /**
     * Opens an address: in the web tab in sight, or in a new tab, shown at once or left behind with "New tab opened"
     * and Show [76].
     */
    fun openPage(url: String, newTab: Boolean = false, incognito: Boolean = false, behind: Boolean = false) {
        val browser = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        val tab = if (!newTab && current.root is Screen.Web) current else openTab(Screen.Web(browser.newId(), incognito))
        val web = tab.root as Screen.Web
        browser.pages[web.page]?.go(url) ?: run { tab.savedUrl = url; tab.savedState = null; tab.savedTitle = "" }
        if (behind) model.showNote(t("app.newTabOpened"), t("app.show")) { if (tabs.any { it.id == tab.id }) switchTo(tab.id) } else switchTo(tab.id)
    }

    /** Opens a tab just after the one in sight (not shown yet). */
    fun openTab(s: Screen, openedBy: Long? = currentId): AppTab {
        val tab = AppTab(nextTab++, s, openedBy)
        val at = tabs.indexOfFirst { it.id == currentId }.let { if (it < 0) tabs.size else it + 1 }
        tabs.add(at, tab)
        saveTabs()
        return tab
    }

    /** Shows a tab. */
    fun switchTo(id: Long) {
        showTabs = false
        if (id == currentId) return
        cameFrom = currentId
        currentId = id
        (current.root as? Screen.Web)?.let { lastWeb = id; if (!it.incognito) lastNormalWeb = id }
        saveTabs()
    }

    /**
     * Back (and ←): a pushed screen returns to the one under it; at a web page it closes the tab and shows the one that
     * opened it (if still open); a tab nothing opened shows Downloads and stays; on Downloads, Back leaves the app.
     */
    fun back() {
        val tab = current
        when {
            showTabs -> showTabs = false
            tab.stack.size > 1 -> tab.stack.removeAt(tab.stack.lastIndex)
            tab.id == 0L -> finish()
            tab.openedBy == null -> switchTo(0)
            else -> {
                val opener = tab.openedBy.takeIf { o -> tabs.any { it.id == o } } ?: 0
                close(tab.id, note = false)
                switchTo(opener)
            }
        }
    }

    /** Downloads (a page's middle slot, the notification): the Downloads home, with nothing pushed over it. */
    fun home() {
        showTabs = false
        tabs.first().stack.let { while (it.size > 1) it.removeAt(it.lastIndex) }
        switchTo(0)
    }

    /**
     * Closes a tab [57]: the one below shows (or above, if it was last; Downloads when none is left); "Tab closed" with
     * Undo. The last incognito tab ends Incognito (no Undo: its cookies are gone).
     */
    fun close(id: Long, note: Boolean = true) {
        val at = tabs.indexOfFirst { it.id == id }
        if (at <= 0) return
        val tab = tabs[at]
        val web = tab.root as? Screen.Web
        val browser = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        val page = web?.let { browser.pages[it.page] }
        // (A blank tab comes back blank.)
        val url = (page?.url ?: tab.savedUrl).takeIf { it.startsWith("http") } ?: ""
        val title = if (url.isEmpty()) "" else page?.title ?: tab.savedTitle
        val state = if (url.isEmpty()) null else page?.state ?: tab.savedState
        if (web?.incognito == true && tabs.count { (it.root as? Screen.Web)?.incognito == true } == 1) return leaveIncognito()
        tabs.removeAt(at)
        web?.let { browser.close(it.page) }
        if (id == currentId) {
            val next = tabs.getOrNull(at) ?: tabs[at - 1]
            currentId = next.id
        }
        saveTabs()
        if (!note) return
        model.showNote(t("app.tabClosed"), t("common.undo")) {
            val back = AppTab(tab.id, tab.root, tab.openedBy).apply { savedUrl = url; savedTitle = title; savedState = state }
            if (web != null) back.stack[0] = Screen.Web(browser.newId(), web.incognito)
            tabs.add(at.coerceAtMost(tabs.size), back)
            saveTabs()
        }
    }

    /** Tabs ▸ Close all: every normal page closes, with Undo (Clear browsing data: no Undo). `webOnly` is kept for its callers: every tab but Downloads is a page. */
    fun closeAll(note: Boolean = true, @Suppress("UNUSED_PARAMETER") webOnly: Boolean = false) {
        val gone = tabs.filter { (it.root as? Screen.Web)?.incognito == false }
        if (gone.isEmpty()) return
        val browser = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        val saved = gone.map { tab ->
            val web = tab.root as? Screen.Web
            val page = web?.let { browser.pages[it.page] }
            val url = (page?.url ?: tab.savedUrl).takeIf { it.startsWith("http") } ?: ""
            Triple(tab, url, if (url.isEmpty()) null else page?.state ?: tab.savedState) to (if (url.isEmpty()) "" else page?.title ?: tab.savedTitle)
        }
        gone.forEach { tab -> tabs.remove(tab); (tab.root as? Screen.Web)?.let { browser.close(it.page) } }
        if (tabs.none { it.id == currentId }) currentId = 0
        showTabs = false
        saveTabs()
        if (!note) return
        model.showNote(tn("app.tabsClosed", gone.size), t("common.undo")) {
            for ((t, title) in saved) {
                val (tab, url, state) = t
                val back = AppTab(tab.id, tab.root, tab.openedBy).apply { savedUrl = url; savedTitle = title; savedState = state }
                (tab.root as? Screen.Web)?.let { back.stack[0] = Screen.Web(browser.newId(), it.incognito) }
                tabs.add(back)
            }
            saveTabs()
        }
    }

    /** Leave (the strip, Tabs ▸ Incognito, the last incognito tab's ✕): every incognito tab closes [59]. */
    fun leaveIncognito() {
        val gone = tabs.filter { (it.root as? Screen.Web)?.incognito == true }
        val wasShown = gone.any { it.id == currentId }
        tabs.removeAll(gone)
        com.dnklhrzmnn.herbsdownloadmanager.browser.Browser.leaveIncognito()
        if (wasShown || tabs.none { it.id == currentId }) {
            // Back to your own tab (incognito.png): the normal page last in sight, or the tab you came from.
            currentId = listOf(lastNormalWeb, cameFrom).firstOrNull { c -> c != null && tabs.any { it.id == c } } ?: 0
        }
        model.showNote(t("app.incognitoEnded"))
    }

    /** Downloads and every normal page, in order, with the one in sight, for after a restart (pushed screens aren't kept). */
    fun saveTabs() {
        val browser = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        val list = org.json.JSONArray()
        var shown = 0
        for (tab in tabs) {
            val o = org.json.JSONObject()
            when (val r = tab.root) {
                Screen.Main -> o.put("kind", "downloads")
                is Screen.Web -> {
                    if (r.incognito) continue
                    val page = browser.pages[r.page]
                    val url = page?.url ?: tab.savedUrl
                    // A blank tab (about:blank) comes back blank, with its new-tab page.
                    if (!url.startsWith("http")) o.put("kind", "web").put("url", "").put("title", "")
                    else {
                        o.put("kind", "web").put("url", url).put("title", page?.title ?: tab.savedTitle)
                        (page?.state ?: tab.savedState)?.let { o.put("state", it) }
                    }
                }
                else -> continue
            }
            if (tab.id == currentId) shown = list.length()
            list.put(o)
        }
        // Written beside it, then renamed over it: a write cut short never leaves a broken file.
        runCatching {
            val tmp = java.io.File(tabsFile.path + ".tmp")
            tmp.writeText(org.json.JSONObject().put("tabs", list).put("shown", shown).toString())
            check(tmp.renameTo(tabsFile))
        }
    }

    private fun restoreTabs() {
        val saved = runCatching { org.json.JSONObject(tabsFile.readText()) }.getOrNull() ?: return
        val list = saved.optJSONArray("tabs") ?: return
        val browser = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        var shownId = 0L
        for (i in 0 until list.length()) {
            val o = list.getJSONObject(i)
            // An older build kept Settings, Trash, History, Favorites and downloads as tabs: they aren't tabs now.
            val screen = when (o.optString("kind")) {
                "web" -> Screen.Web(browser.newId())
                else -> null
            }
            val tab = if (screen == null) tabs.first().takeIf { o.optString("kind") == "downloads" } else AppTab(nextTab++, screen, null).also { t ->
                t.savedUrl = o.optString("url")
                t.savedTitle = o.optString("title")
                t.savedState = if (o.has("state")) o.optString("state") else null
                tabs.add(t)
            }
            if (i == saved.optInt("shown") && tab != null) shownId = tab.id
        }
        currentId = shownId
        (current.root as? Screen.Web)?.let { lastWeb = currentId; lastNormalWeb = currentId }
    }

    /** The downloads ☰ ▸ Tasks acts on: the open Download screen's, or the selection. */
    fun targets(): List<ULong> = when (val s = screen) {
        is Screen.Detail -> listOf(s.id)
        else -> selection.toList()
    }

    /** Remove, Trash or Delete, once its question is answered: the downloads leave the selection, and their own tab. */
    fun dropAll(ids: List<ULong>, act: (List<ULong>) -> Unit) {
        selection.removeAll(ids)
        act(ids)
        if ((screen as? Screen.Detail)?.id in ids) back()
    }

    /** Pause, asking first for downloads that would start over (android-bugs.md: Windows paused without asking). */
    fun pause(ids: List<ULong>) {
        val rows = model.rows.value.filter { it.id in ids }
        if (rows.any { !it.resumable }) ask = Ask.PauseAnyway(ids) else model.pause(ids)
    }
}

@Composable
fun App(ui: Ui) {
    // Back from a pushed screen, then to the tab that opened it; on Downloads Android's Back leaves the app.
    BackHandler(enabled = ui.showTabs || ui.current.id != 0L || ui.current.stack.size > 1) { ui.back() }
    FollowShownPage(ui)
    if (ui.showTabs) TabsScreen(ui)
    else when (val s = ui.screen) {
        Screen.Main -> MainScreen(ui)
        is Screen.Detail -> DetailScreen(ui, s.id)
        Screen.Settings -> SettingsScreen(ui)
        Screen.Language -> LanguageScreen(ui)
        Screen.Categories -> CategoriesScreen(ui)
        is Screen.Category -> CategoryScreen(ui, s.key)
        Screen.SitePermissions -> SitePermissionsScreen(ui)
        Screen.Trash -> TrashScreen(ui)
        is Screen.AddLinks -> AddLinksScreen(ui, s)
        is Screen.Web -> androidx.compose.runtime.key(s.page) { BrowseScreen(ui, ui.current, s) }
        Screen.Browse -> {}
        Screen.History -> HistoryScreen(ui)
        Screen.Favorites -> FavoritesScreen(ui)
    }
    HiddenPages()
    MainMenu(ui, ui.menu) { ui.menu = false }
    ui.newDownload?.let { NewDownloadSheet(ui, it) }
    LoginAsk(ui)
    ArchivePassword(ui)
    ui.ask?.let { Questions(ui, it) }
}

/** For [Ui.askPermissions]: made while the activity is being created, as Android requires. */
fun ComponentActivity.permissionAsker(): (List<String>, () -> Unit) -> Unit {
    var then: (() -> Unit)? = null
    val launcher = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { then?.invoke(); then = null }
    return { permissions, next -> then = next; launcher.launch(permissions.toTypedArray()) }
}
