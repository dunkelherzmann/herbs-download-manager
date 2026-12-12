package com.herbertcisneros.herbsdownloadmanager.browser

import android.content.Context
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.herbertcisneros.herbsdownloadmanager.AppModel
import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.ui.NewRequest
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject
import org.mozilla.geckoview.AllowOrDeny
import org.mozilla.geckoview.GeckoResult
import org.mozilla.geckoview.GeckoSession
import org.mozilla.geckoview.GeckoSessionSettings
import org.mozilla.geckoview.WebExtension
import org.mozilla.geckoview.WebResponse

/** Reader View's article: its title, site, HTML and length in characters (Readability's parse). */
data class Article(val title: String, val site: String, val html: String, val length: Int) {
    /** Minutes to read, at about 1,000 characters a minute. */
    val minutes get() = (length / 1000).coerceAtLeast(1)
}

/** One file a scan of the page found (the desktop list's "Files on this page"). */
data class PageFile(val url: String, val name: String, val size: ULong?, val kind: String, val stream: Boolean)

/**
 * A page of the in-app browser: one GeckoSession, what it shows (address, title, Back and Forward), what uBlock
 * Origin blocked on it, and what the extension found on it: the videos and sounds it played (`items`, as the desktop
 * list gets them) and the files a scan of it found (`files`).
 */
class Page(val context: Context, val hidden: Boolean = false, val incognito: Boolean = false, val id: Long = 0, open: Boolean = true) {
    /** Opened by a page's link for a new window: Gecko loads its address, so its tab is never a blank one. */
    val fromWindow = !open
    private val ctx get() = context
    // A page out of sight asks as a desktop browser: YouTube's desktop page starts its player by itself (its mobile
    // page waits for a tap), and youtube.js was made with it.
    val session = GeckoSession(
        GeckoSessionSettings.Builder().apply {
            if (hidden) userAgentMode(GeckoSessionSettings.USER_AGENT_MODE_DESKTOP).viewportMode(GeckoSessionSettings.VIEWPORT_MODE_DESKTOP)
            // Incognito (layout.md [52]): Gecko's private browsing, whose cookies, site data and cache are its own.
            usePrivateMode(incognito)
        }.build()
    )
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    /** Whether the pages it shows go into History and become the last page (not out of sight, not incognito). */
    private val kept = !hidden && !incognito

    var url by mutableStateOf("")
    var title by mutableStateOf("")
    var canBack by mutableStateOf(false)
    var canForward by mutableStateOf(false)
    var loading by mutableStateOf(false)
    /** uBlock Origin's count for this page. */
    var blocked by mutableIntStateOf(0)
    /** The extension's tab for this session (android-tab.js says it at each page). */
    var tabId by mutableStateOf<Int?>(null)
    /** What the page played or streams, as the extension lists it (the desktop list's items, JSON). */
    var items by mutableStateOf<List<JSONObject>>(emptyList())
    var files by mutableStateOf<List<PageFile>>(emptyList())
    var scanning by mutableStateOf(false)
    /**
     * What ✕ and Delete All took off Found on this page (layout.md [106]), by each item's key: they stay off until
     * Reload or another page; Undo puts them back.
     */
    val removed = mutableStateListOf<String>()
    /** Find in Page is open [67]. */
    var finding by mutableStateOf(false)
    /** Desktop Site is on for this tab [68]. */
    var desktop by mutableStateOf(false)
        private set
    /** Whether the page has an article Reader View can show [70] (asked after each load). */
    var readable by mutableStateOf(false)
    /** Reader View's article while it's shown [70]. */
    var reader by mutableStateOf<Article?>(null)
    /** ☰ ▸ Translate asked: its question is open [71]. */
    var askTranslate by mutableStateOf(false)
    /** The page's language, as the translation engine found it [71]. */
    var pageLanguage by mutableStateOf<String?>(null)
    /** Translating, or translated: its strip [71]. */
    var translation by mutableStateOf<Translation?>(null)
    /** Find in Page's result: "2 of 7" [67]. */
    var findResult by mutableStateOf<GeckoSession.FinderResult?>(null)
    /** A question the page asks (a drop-down list, an alert, a sign-in…) [77–80, 89]. */
    var prompt by mutableStateOf<PagePrompt?>(null)
    /** What a long press was on (a link, a picture) [73, 74]. */
    var contextMenu by mutableStateOf<GeckoSession.ContentDelegate.ContextElement?>(null)
    /** A page's video in full screen [81]. */
    var fullScreen by mutableStateOf(false)
    /**
     * ☰ ▸ Full Screen (enhancements.md 2026-12-03): the app's bars, Found on this page and Android's bars hidden, so the
     * page's own controls are never under them; a small button at the edge, or Back, brings them back.
     */
    var immersive by mutableStateOf(false)
    /** A link for another app, asking first [82]. */
    var appLink by mutableStateOf<AppLink?>(null)
    /** A site asking for a permission [91]. */
    var permission by mutableStateOf<PermissionAsk?>(null)
    /** Boxes (alert, confirm) this page asked since it loaded; after the second, "Don't let this page ask again". */
    var dialogs = 0
    var quiet = false
    /** Gecko's state of this page (its address, Back and Forward list), kept for the tab after a restart [61]. */
    var state: String? = null
        private set
    /** Counts the loads the app starts (an address typed, the last page): the address field shows the new one. */
    var opened by mutableIntStateOf(0)
    /** The smallest file "Files on this page" shows (the desktop list's At least, kept by the extension). */
    var minSize by mutableStateOf(0L)
    /** Read from the extension once; the sheet sets it after (a read under way mustn't undo a choice). */
    var minSizeKnown = false
    var userAgent: String = GeckoSession.getDefaultUserAgent()
        private set
    private var scan: Job? = null
    /** GeckoView closed the session (its content process ended): it opens again when the tab is shown. */
    @Volatile private var stopped = false
    /** How often GeckoView stopped the page (tests' messages). */
    var stops = 0
        private set
    /** Stops in sight at this page's address: one that keeps crashing opens again only when its tab is shown again. */
    private var stopsHere = 0
    /** What the page had found when its process ended: it stays on Found on this page until another page or Reload. */
    private var foundBefore: List<JSONObject> = emptyList()
    /** The session opened again and hasn't reached a web address yet. */
    private var reviving = false
    /** The address the last page load asked for (or was redirected to). */
    private var started = ""
    private var scannedUrl = ""

    init {
        session.contentDelegate = object : GeckoSession.ContentDelegate {
            override fun onTitleChange(session: GeckoSession, title: String?) {
                this@Page.title = title.orEmpty()
                if (kept && url.startsWith("http")) Browser.places(ctx)?.retitle(url, title.orEmpty())
            }
            override fun onExternalResponse(session: GeckoSession, response: WebResponse) = pageDownload(response)
            // window.close() from the page: its tab closes.
            override fun onCloseRequest(session: GeckoSession) { Browser.onCloseRequest?.invoke(this@Page) }
            // A long press on a link or a picture: its sheet [73, 74] (selected text has Android's own bar [75]).
            override fun onContextMenu(session: GeckoSession, screenX: Int, screenY: Int, element: GeckoSession.ContentDelegate.ContextElement) {
                if (!hidden && (element.linkUri != null || element.type == GeckoSession.ContentDelegate.ContextElement.TYPE_IMAGE)) contextMenu = element
            }
            override fun onFullScreen(session: GeckoSession, fullScreen: Boolean) { this@Page.fullScreen = fullScreen }
            // Android killed the page's content process (a tab out of sight, for memory), or it crashed: GeckoView has
            // closed the session, and the extension, told the tab was removed, has forgotten its list.
            override fun onKill(session: GeckoSession) = stopped("killed")
            override fun onCrash(session: GeckoSession) = stopped("crashed")
        }
        session.navigationDelegate = object : GeckoSession.NavigationDelegate {
            override fun onLocationChange(session: GeckoSession, url: String?, perms: MutableList<GeckoSession.PermissionDelegate.ContentPermission>, gesture: Boolean) {
                val now = url.orEmpty()
                // A page opened again (revive) starts at about:blank before its own address: not another page.
                if (reviving) {
                    if (!now.startsWith("http")) return
                    reviving = false
                }
                if (now == this@Page.url) return
                // GeckoView reports a frame's address too (a player embedded from another site): the page's own
                // address is the one its load started with, or one within its own site (pushState, #).
                if (now != started && origin(now) != origin(this@Page.url)) return
                // Another page: what the last one played and held goes (the extension starts afresh too).
                val another = now.substringBefore('#') != this@Page.url.substringBefore('#')
                if (another) {
                    items = emptyList()
                    foundBefore = emptyList()
                    stopsHere = 0
                    files = emptyList()
                    removed.clear()
                    reader = null
                    readable = false
                    translation = null
                    dialogs = 0
                    quiet = false
                    // (The blocked count is uBlock Origin's own badge, which it sets for each page: GeckoView only
                    // tells a changed badge, so a reset here would leave 0 on a page with the last page's count.)
                }
                this@Page.url = now
                // History and the last page: never a page out of sight or an incognito one. Another page's title
                // comes after its address (onTitleChange).
                if (now.startsWith("http") && kept) {
                    Browser.remember(ctx, now)
                    Browser.places(ctx)?.visit(now, if (another) "" else title)
                }
            }
            override fun onLoadError(session: GeckoSession, uri: String?, error: org.mozilla.geckoview.WebRequestError): GeckoResult<String>? {
                // HTTPS-Only Mode [93]: the site has no secure version: the tab says so, with Go Back and Continue.
                val tried = insecure
                if (tried != null && uri?.removePrefix("https://") == tried.removePrefix("http://")) {
                    insecure = null
                    noSecure = tried
                }
                return null
            }
            override fun onCanGoBack(session: GeckoSession, can: Boolean) { canBack = can }
            override fun onCanGoForward(session: GeckoSession, can: Boolean) { canForward = can }
            override fun onLoadRequest(session: GeckoSession, request: GeckoSession.NavigationDelegate.LoadRequest): GeckoResult<AllowOrDeny> {
                // A link for another app (mail, phone, maps, a store's intent://): asked first [82].
                if (!hidden && AppLink.isForAnApp(request.uri)) {
                    val link = AppLink.of(ctx, request.uri)
                    when {
                        link != null -> appLink = link
                        else -> AppLink.fallback(request.uri)?.let { session.loadUri(it) } ?: Browser.onNote?.invoke(t("page.noApp"))
                    }
                    return GeckoResult.deny()
                }
                // HTTPS-Only Mode [93]: a plain http address is tried over https first.
                if (!hidden && request.uri.startsWith("http://") && BrowserSettings.httpsOnly(ctx) && Uri.parse(request.uri).host !in httpAllowed &&
                    request.target == GeckoSession.NavigationDelegate.TARGET_WINDOW_CURRENT) {
                    insecure = request.uri
                    session.loadUri("https://" + request.uri.removePrefix("http://"))
                    return GeckoResult.deny()
                }
                // The ad blocker as the site's switch says, before the page loads.
                if (request.target != GeckoSession.NavigationDelegate.TARGET_WINDOW_CURRENT || !request.uri.startsWith("http")) return GeckoResult.allow()
                // The page's own address from here on (a redirect too).
                started = request.uri
                return Gecko.setAdBlocker(Browser.blocksAds(ctx, request.uri, incognito)).map { AllowOrDeny.ALLOW }
            }
            override fun onNewSession(session: GeckoSession, uri: String): GeckoResult<GeckoSession>? {
                // A link for a new window opens in a new tab, in the same mode (layout.md [60]); a page out of sight
                // has no tabs, so it opens there.
                val open = Browser.onNewWindow
                if (hidden || open == null) {
                    session.loadUri(uri)
                    return null
                }
                val page = Browser.page(ctx, Browser.newId(), incognito, open = false)
                open(this@Page, page)
                return GeckoResult.fromValue(page.session)
            }
        }
        session.permissionDelegate = SitePermissions.delegate(this)
        installFeatures()
        session.progressDelegate = object : GeckoSession.ProgressDelegate {
            override fun onPageStart(session: GeckoSession, url: String) {
                loading = true
                started = url
            }
            override fun onPageStop(session: GeckoSession, success: Boolean) {
                loading = false
                if (success) {
                    scanSoon()
                    checkReadable()
                    insecure = null
                }
            }
            override fun onSessionStateChange(session: GeckoSession, sessionState: GeckoSession.SessionState) {
                if (!kept) return
                state = sessionState.toString()
                Browser.onStateChange?.invoke(this@Page)
            }
        }
        // A new window's page is opened by Gecko itself (onNewSession).
        if (open) session.open(Gecko.runtime)
        session.userAgent.accept { ua -> if (ua != null) userAgent = ua }
        // One out of sight still runs as if shown; a tab's page is put in sight by Browser.show.
        if (hidden) session.setActive(true)
        // The add-ons' word about this session: its tab, and the counts on their buttons.
        scope.launch { Gecko.hdm.collect { ext -> ext?.let { listenTo(it) } } }
        scope.launch { Gecko.ubo.collect { ext -> ext?.let { countBlocked(it) } } }
        // The list's items, read again every two seconds (a page plays and streams more as it goes).
        scope.launch {
            while (true) {
                refreshItems()
                delay(2000)
            }
        }
    }

    private fun listenTo(ext: WebExtension) {
        session.webExtensionController.setMessageDelegate(ext, object : WebExtension.MessageDelegate {
            override fun onMessage(app: String, message: Any, sender: WebExtension.MessageSender): GeckoResult<Any>? {
                val m = message as? JSONObject ?: return GeckoResult.fromValue("{}")
                val tab = m.optInt("tab", -1)
                if (tab >= 0 && tabId != tab) {
                    tabId = tab
                    scope.launch { refreshItems() }
                }
                return GeckoResult.fromValue("{}")
            }
        }, "hdm_tab")
        session.webExtensionController.setActionDelegate(ext, object : WebExtension.ActionDelegate {
            override fun onBrowserAction(extension: WebExtension, session: GeckoSession?, action: WebExtension.Action) {
                scope.launch { refreshItems() }
            }
        })
    }

    private fun countBlocked(ext: WebExtension) {
        session.webExtensionController.setActionDelegate(ext, object : WebExtension.ActionDelegate {
            override fun onBrowserAction(extension: WebExtension, session: GeckoSession?, action: WebExtension.Action) {
                // uBlock Origin's badge: what it blocked on this page ("" for none, "1k" past 999).
                val text = action.badgeText.orEmpty().trim()
                blocked = when {
                    text.isEmpty() -> 0
                    text.endsWith("k") -> (text.dropLast(1).toDoubleOrNull() ?: 0.0).times(1000).toInt()
                    else -> text.toIntOrNull() ?: blocked
                }
            }
        })
    }

    /** HTTPS-Only Mode [93]: the http address tried over https, and the one that had no secure version. */
    private var insecure: String? = null
    var noSecure by mutableStateOf<String?>(null)
    /** Sites this tab may load over plain http (Continue to HTTP Site). */
    private val httpAllowed = mutableSetOf<String>()

    /** Continue to HTTP Site: this tab loads the site over plain http from now on. */
    fun continueInsecure() {
        val url = noSecure ?: return
        noSecure = null
        Uri.parse(url).host?.let { httpAllowed.add(it) }
        session.loadUri(url)
    }

    /** The label of the drop-down the page asks about (its <label>, aria-label or title), for its dialog's title. */
    internal fun askSelectLabel(p: PagePrompt) {
        val tab = tabId ?: return
        scope.launch {
            val a = Gecko.ask(JSONObject().put("type", "hdm-select-label").put("tabId", tab), 5) as? JSONObject
            a?.optString("label")?.trim()?.takeIf { it.isNotEmpty() }?.let { p.label = it }
        }
    }

    /** Whether the page has an article for Reader View (Readability's own check, through android.js). */
    private fun checkReadable() {
        if (hidden || !url.startsWith("http")) return
        scope.launch {
            withTimeoutOrNull(10_000) { while (tabId == null) delay(100) } ?: return@launch
            val answer = Gecko.ask(JSONObject().put("type", "hdm-reader").put("tabId", tabId).put("check", true), 15) as? JSONObject
            readable = answer?.optBoolean("readable") == true
        }
    }

    /** Find in Page [67]: the next match (or the one before), "n of m". Empty text clears the marks. */
    fun find(text: String, backwards: Boolean = false) {
        if (text.isEmpty()) { session.finder.clear(); findResult = null; return }
        val flags = if (backwards) GeckoSession.FINDER_FIND_BACKWARDS else 0
        // Every match marked, the current one stronger (find-reader.svg, layout.md [67]).
        session.finder.displayFlags = GeckoSession.FINDER_DISPLAY_HIGHLIGHT_ALL
        session.finder.find(text, flags).accept { findResult = it }
    }

    fun closeFind() {
        session.finder.clear()
        findResult = null
        finding = false
    }

    /** Desktop Site [68]: the page reloads asking for its desktop version; this tab only. */
    fun useDesktopSite(on: Boolean) {
        desktop = on
        session.settings.userAgentMode = if (on) GeckoSessionSettings.USER_AGENT_MODE_DESKTOP else GeckoSessionSettings.USER_AGENT_MODE_MOBILE
        session.settings.viewportMode = if (on) GeckoSessionSettings.VIEWPORT_MODE_DESKTOP else GeckoSessionSettings.VIEWPORT_MODE_MOBILE
        session.userAgent.accept { ua -> if (ua != null) userAgent = ua }
        reload()
    }

    /** Reader View [70]: the page's article alone (Close shows the page again). */
    fun readerView(on: Boolean) {
        if (!on) { reader = null; return }
        val tab = tabId ?: return
        scope.launch {
            val a = Gecko.ask(JSONObject().put("type", "hdm-reader").put("tabId", tab), 20) as? JSONObject ?: return@launch
            if (a.optString("content").isNotEmpty()) reader = Article(a.optString("title"), a.optString("siteName").ifEmpty { Uri.parse(url).host.orEmpty() },
                                                                     a.optString("content"), a.optInt("length"))
        }
    }

    /** Puts back a saved state (a tab after a restart): its address, Back and Forward list. False if it can't be read. */
    fun restore(saved: String): Boolean {
        val restored = runCatching { GeckoSession.SessionState.fromString(saved) }.getOrNull() ?: return false
        opened++
        session.restoreState(restored)
        return true
    }

    /** What Found on this page shows: the items and files not taken off its list. */
    val foundItems get() = items.filter { foundKey(it) !in removed }
    val foundFiles get() = files.filter { it.url !in removed && (it.size == null || it.size >= minSize.toULong()) }

    /** Opens an address, or searches for words (layout.md: the address field takes either). */
    fun go(text: String) {
        opened++
        val target = addressOf(text, BrowserSettings.searchUrl(ctx))
        Gecko.setAdBlocker(Browser.blocksAds(ctx, target, incognito)).accept { session.loadUri(target) }
    }

    /** Reload: the page loads again and is looked through again (layout.md's tooltip). */
    fun reload() {
        // (A page stopped in sight that kept crashing: Reload opens it again.)
        if (stopped) {
            foundBefore = emptyList()
            return revive()
        }
        reloadNow()
    }

    private fun reloadNow() = Gecko.setAdBlocker(Browser.blocksAds(ctx, url, incognito)).accept {
        scannedUrl = ""
        removed.clear()
        foundBefore = emptyList()
        session.reload()
    }

    /**
     * GeckoView closed the session as its content process ended (Android kills a tab's out of sight for memory). The
     * extension's tab is gone with its list, so the app keeps what the page found and asks the dead tab nothing more;
     * the page opens again when its tab is shown (at once if it is in sight).
     */
    private fun stopped(how: String) {
        android.util.Log.w("HerbsDM", "the page's process $how: $url")
        stops++
        if (Browser.shown === this) stopsHere++
        if (stopped) return
        stopped = true
        foundBefore = merged(foundBefore, items)
        tabId = null
        if (Browser.shown === this && stopsHere <= 2) revive()
    }

    /** Opens a stopped page's session again, at its Back and Forward list (or its address). */
    fun revive() {
        if (!stopped) return
        stopped = false
        reviving = url.startsWith("http")
        session.open(Gecko.runtime)
        val at = url
        val saved = state
        Gecko.setAdBlocker(Browser.blocksAds(ctx, at, incognito)).accept {
            if (saved == null || !restore(saved)) { if (at.startsWith("http")) session.loadUri(at) }
        }
    }

    /**
     * What the page found before its process ended, with what its new tab found since; the newer for one find. The
     * page played again is the same find at a new address when only its host changed, its path and query the same
     * (MDN's player frame has a host of its own at each load).
     */
    private fun merged(before: List<JSONObject>, now: List<JSONObject>): List<JSONObject> {
        val path = { i: JSONObject -> Uri.parse(i.optString("url")).let { u -> u.path.orEmpty() + "?" + u.query.orEmpty() } }
        val same = { a: JSONObject, b: JSONObject ->
            foundKey(a) == foundKey(b) || (a.optString("kind") == b.optString("kind") && path(a) != "?" && path(a) == path(b))
        }
        return before.filter { b -> now.none { same(b, it) } } + now
    }

    /** The extension's items for this page, as the desktop list shows them (state). */
    suspend fun refreshItems() {
        val tab = tabId ?: return
        val state = Gecko.ask(JSONObject().put("type", "state").put("tabId", tab), 20) as? JSONObject ?: return
        // A reply after the page's process ended is the extension's empty list for a removed tab (GeckoView closes the
        // session, then calls onKill on this thread, before it tells the extension): what the page found stays.
        if (stopped) return
        val list = state.optJSONArray("items") ?: JSONArray()
        items = merged(foundBefore, (0 until list.length()).map { list.getJSONObject(it) })
        if (!minSizeKnown) {
            minSizeKnown = true
            minSize = state.optLong("minSize", 0)
        }
    }

    /** Looks through the page for files (the desktop list's scan), once it has loaded. */
    private fun scanSoon() {
        if (!url.startsWith("http") || url == scannedUrl) return
        scan?.cancel()
        scan = scope.launch {
            // android-tab.js says which tab this is as the page starts; a scan needs it.
            withTimeoutOrNull(10_000) { while (tabId == null) delay(100) } ?: return@launch
            delay(800)
            val asked = url
            scanning = true
            val answer = Gecko.ask(JSONObject().put("type", "scan").put("tabId", tabId), 120) as? JSONObject
            scanning = false
            if (answer == null || asked != url) return@launch
            scannedUrl = asked
            val found = answer.optJSONArray("found") ?: JSONArray()
            files = (0 until found.length()).map { found.getJSONObject(it) }.map {
                PageFile(it.optString("url"), it.optString("name"), if (it.isNull("size")) null else it.optLong("size").toULong(),
                         it.optString("kind"), it.optBoolean("stream"))
            }
        }
    }

    /** Scans the page again (Reload). */
    fun rescan() {
        scannedUrl = ""
        scanSoon()
    }

    /**
     * A download the page started (a tapped link, a file it sends): not saved by the browser, but handed to New
     * Download with the page's cookies, its address and the browser's User-Agent (layout.md [45]).
     */
    private fun pageDownload(response: WebResponse) {
        runCatching { response.body?.close() }
        val headers = response.headers.mapKeys { it.key.lowercase() }
        val name = dispositionName(headers["content-disposition"])
        val size = headers["content-length"]?.toULongOrNull()?.takeIf { response.statusCode == 200 }
        val link = response.uri
        // The page as a browser names it in a Referer: without its #fragment.
        val page = url.substringBefore('#')
        scope.launch {
            val cookies = Gecko.cookiesFor(link, incognito)
            Browser.onDownload?.invoke(
                NewRequest(link, name, size, referer = page.ifEmpty { null }, cookies = cookies, userAgent = userAgent,
                           from = Uri.parse(page).host ?: Uri.parse(link).host, incognito = incognito)
            )
        }
    }

    fun close() {
        scope.cancel()
        scan?.cancel()
        session.close()
    }

    companion object {
        /** An item's key in Found on this page: its address, or its manifest's start for a page's own stream. */
        fun foundKey(item: JSONObject): String = item.optString("url").ifEmpty { item.optString("manifest").take(200) }

        /** scheme://host:port of an address ("" for none). */
        fun origin(url: String): String = Uri.parse(url).let { if (it.host == null) "" else "${it.scheme}://${it.host}:${it.port}" }

        /** An address as typed, or a search for words with Google (Android names no default search engine to apps). */
        fun addressOf(text: String, search: String = BrowserSettings.engines[0].second): String {
            val t = text.trim()
            if (Regex("^[a-zA-Z][a-zA-Z0-9+.-]*://").containsMatchIn(t) || t.startsWith("about:")) return t
            if (!t.contains(' ') && Regex("^[^/]+\\.[a-zA-Z]{2,}(:\\d+)?(/.*)?$|^localhost(:\\d+)?(/.*)?$|^\\d+\\.\\d+\\.\\d+\\.\\d+(:\\d+)?(/.*)?$").matches(t)) {
                return "https://$t"
            }
            return search + Uri.encode(t)
        }

        /** A file's name from a Content-Disposition (`filename*=UTF-8''…` before `filename="…"`), as background.js reads it. */
        fun dispositionName(header: String?): String? {
            header ?: return null
            Regex("filename\\*\\s*=\\s*([^']*)'[^']*'([^;]+)", RegexOption.IGNORE_CASE).find(header)?.let {
                runCatching { return Uri.decode(it.groupValues[2].trim().trim('"')).ifEmpty { null } }
            }
            return Regex("filename\\s*=\\s*(\"([^\"]*)\"|[^;]+)", RegexOption.IGNORE_CASE).find(header)
                ?.let { (it.groups[2]?.value ?: it.groupValues[1]).trim().ifEmpty { null } }
        }
    }
}

/**
 * The browser's pages, one per web tab (layout.md [54–61]), kept while the app runs; the tabs themselves are the Ui's.
 * The page in sight is the extension's active tab; incognito pages share Gecko's one private session.
 */
object Browser {
    /** Every web tab's page, made when its tab is first shown. */
    val pages = mutableStateMapOf<Long, Page>()
    /** The page in sight (null on a tab that isn't a web page). */
    var shown by mutableStateOf<Page?>(null)
        private set
    private var nextId = 1L
    /** A page asked for a new window (a `target=_blank` link): the Ui opens a tab for the new page. */
    var onNewWindow: ((opener: Page, page: Page) -> Unit)? = null
    /** A page's state changed (another address, Back or Forward): the Ui keeps its tabs for a restart. */
    var onStateChange: ((Page) -> Unit)? = null
    /** A short note above the bars ("No app on this phone opens this link"). */
    var onNote: ((String) -> Unit)? = null
    /** A page closed itself (`window.close()`): the Ui closes its tab. */
    var onCloseRequest: ((Page) -> Unit)? = null
    /** A download a page started, wherever it is: New Download opens with it. */
    var onDownload: ((NewRequest) -> Unit)? = null
    /** Each site's ad-blocker switch set while incognito: for that session only, never remembered. */
    private val incognitoAds = mutableMapOf<String, Boolean>()

    /** A number for a new web tab (its page is made when it's first shown). */
    fun newId(): Long = nextId++

    /** The page of web tab `id`, made now if it isn't yet; `open` false for a page Gecko opens itself (a new window). */
    fun page(ctx: Context, id: Long, incognito: Boolean = false, open: Boolean = true): Page {
        Gecko.start(ctx)
        if (id >= nextId) nextId = id + 1
        return pages[id] ?: Page(ctx.applicationContext, incognito = incognito, id = id, open = open).also { pages[id] = it }
    }

    /** Puts a page in sight (the extension's active tab), the last one out of it; null for a tab that isn't a page. */
    fun show(page: Page?) {
        if (shown === page) return
        shown?.let { if (pages.containsValue(it)) hide(it) }
        shown = page
        page ?: return
        page.revive()
        page.session.setActive(true)
        Gecko.runtime.webExtensionController.setTabActive(page.session, true)
        // uBlock Origin is one switch for every page: the site in sight decides it.
        if (page.url.startsWith("http")) Gecko.setAdBlocker(blocksAds(page.context, page.url, page.incognito))
    }

    private fun hide(page: Page) {
        Gecko.runtime.webExtensionController.setTabActive(page.session, false)
        page.session.setActive(false)
    }

    /** Closes a web tab's page. */
    fun close(id: Long) {
        val page = pages.remove(id) ?: return
        if (shown === page) shown = null
        page.close()
        if (page.incognito && pages.values.none { it.incognito }) forgetIncognito()
    }

    /** The incognito pages open. */
    val incognitoPages: List<Page> get() = pages.values.filter { it.incognito }

    /**
     * Leave (or Quit, or closing the last incognito tab): every incognito page closes (Gecko's private session goes
     * with its last page: its site data, cache and back/forward lists), then every cookie left in the private store is
     * deleted. False when none was open.
     */
    fun leaveIncognito(): Boolean {
        val gone = pages.filterValues { it.incognito }
        if (gone.isEmpty()) return false
        gone.keys.forEach { id -> pages.remove(id)?.let { if (shown === it) shown = null; it.close() } }
        forgetIncognito()
        return true
    }

    private fun forgetIncognito() {
        incognitoAds.clear()
        Gecko.forgetIncognito()
    }

    /** Tests: the next Browse starts with no pages. */
    fun reset() {
        leaveIncognito()
        pages.values.toList().forEach { it.close() }
        pages.clear()
        shown = null
    }

    /** History and Favorites of the app's list (null while the list is let go, as in a test's new list). */
    fun places(ctx: Context): Places? = runCatching { AppModel.get(ctx).places }.getOrNull()

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("hdm", Context.MODE_PRIVATE)

    /** The last normal page shown (Clear History takes it out when it clears that visit). */
    fun lastPage(ctx: Context): String? = prefs(ctx).getString("browserLastPage", null)

    fun remember(ctx: Context, url: String) = prefs(ctx).edit().putString("browserLastPage", url).apply()

    fun forgetLastPage(ctx: Context) = prefs(ctx).edit().remove("browserLastPage").apply()

    /**
     * A site's switch (layout.md [43]): on by default; off is remembered for that site only. While incognito a change
     * holds for the session only.
     */
    fun blocksAds(ctx: Context, url: String, incognito: Boolean = false): Boolean {
        val host = Uri.parse(url).host ?: return true
        if (incognito) incognitoAds[host]?.let { return it }
        return host !in (prefs(ctx).getStringSet("adsAllowedOn", emptySet()) ?: emptySet())
    }

    fun setBlocksAds(ctx: Context, url: String, on: Boolean, incognito: Boolean = false) {
        val host = Uri.parse(url).host ?: return
        if (incognito) {
            incognitoAds[host] = on
            return
        }
        val now = (prefs(ctx).getStringSet("adsAllowedOn", emptySet()) ?: emptySet()).toMutableSet()
        if (on) now.remove(host) else now.add(host)
        prefs(ctx).edit().putStringSet("adsAllowedOn", now).apply()
    }
}
