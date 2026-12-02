package com.herbertcisneros.herbsdownloadmanager.browser

import android.content.Context
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.herbertcisneros.herbsdownloadmanager.AppModel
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

/** One file a scan of the page found (the desktop list's "Files on this page"). */
data class PageFile(val url: String, val name: String, val size: ULong?, val kind: String, val stream: Boolean)

/**
 * A page of the in-app browser: one GeckoSession, what it shows (address, title, Back and Forward), what uBlock
 * Origin blocked on it, and what the extension found on it: the videos and sounds it played (`items`, as the desktop
 * list gets them) and the files a scan of it found (`files`).
 */
class Page(val context: Context, val hidden: Boolean = false, val incognito: Boolean = false) {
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
    /** Counts the loads the app starts (an address typed, the last page): the address field shows the new one. */
    var opened by mutableIntStateOf(0)
    /** The smallest file "Files on this page" shows (the desktop list's At least, kept by the extension). */
    var minSize by mutableStateOf(0L)
    /** Read from the extension once; the sheet sets it after (a read under way mustn't undo a choice). */
    var minSizeKnown = false
    var userAgent: String = GeckoSession.getDefaultUserAgent()
        private set
    /**
     * Desktop site (☰ ▸ Desktop site, Herbert 2026-12-03): the page asks as a computer's browser, at a computer's page
     * width, until it's turned off, as phone browsers offer it (WhatsApp Web turns phones away). A page out of sight
     * always asks so.
     */
    var desktop by mutableStateOf(hidden)
        private set

    /** Turns Desktop site on or off and loads the page again as the new kind of browser. */
    fun showDesktopSite(on: Boolean) {
        if (on == desktop) return
        desktop = on
        session.settings.userAgentMode = if (on) GeckoSessionSettings.USER_AGENT_MODE_DESKTOP else GeckoSessionSettings.USER_AGENT_MODE_MOBILE
        session.settings.viewportMode = if (on) GeckoSessionSettings.VIEWPORT_MODE_DESKTOP else GeckoSessionSettings.VIEWPORT_MODE_MOBILE
        // Downloads go with the browser's own User-Agent (a server may tie a link to it).
        session.userAgent.accept { ua -> if (ua != null) userAgent = ua }
        if (url.startsWith("http")) session.reload()
    }
    /** A download the page started: New Download opens with it. */
    var onDownload: ((NewRequest) -> Unit)? = null
    private var scan: Job? = null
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
        }
        session.navigationDelegate = object : GeckoSession.NavigationDelegate {
            override fun onLocationChange(session: GeckoSession, url: String?, perms: MutableList<GeckoSession.PermissionDelegate.ContentPermission>, gesture: Boolean) {
                val now = url.orEmpty()
                if (now == this@Page.url) return
                // GeckoView reports a frame's address too (a player embedded from another site): the page's own
                // address is the one its load started with, or one within its own site (pushState, #).
                if (now != started && origin(now) != origin(this@Page.url)) return
                // Another page: what the last one played and held goes (the extension starts afresh too).
                val another = now.substringBefore('#') != this@Page.url.substringBefore('#')
                if (another) {
                    items = emptyList()
                    files = emptyList()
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
            override fun onCanGoBack(session: GeckoSession, can: Boolean) { canBack = can }
            override fun onCanGoForward(session: GeckoSession, can: Boolean) { canForward = can }
            override fun onLoadRequest(session: GeckoSession, request: GeckoSession.NavigationDelegate.LoadRequest): GeckoResult<AllowOrDeny> {
                // The ad blocker as the site's switch says, before the page loads.
                if (request.target != GeckoSession.NavigationDelegate.TARGET_WINDOW_CURRENT || !request.uri.startsWith("http")) return GeckoResult.allow()
                // The page's own address from here on (a redirect too).
                started = request.uri
                return Gecko.setAdBlocker(Browser.blocksAds(ctx, request.uri, incognito)).map { AllowOrDeny.ALLOW }
            }
            override fun onNewSession(session: GeckoSession, uri: String): GeckoResult<GeckoSession>? {
                // One page at a time: a link for a new window opens here.
                session.loadUri(uri)
                return null
            }
        }
        session.permissionDelegate = object : GeckoSession.PermissionDelegate {
            // Players may start by themselves: muted anywhere, with sound only on the page in sight. Nothing else
            // (location, notifications, camera) is granted.
            override fun onContentPermissionRequest(session: GeckoSession, perm: GeckoSession.PermissionDelegate.ContentPermission): GeckoResult<Int> {
                val allowed = perm.permission == GeckoSession.PermissionDelegate.PERMISSION_AUTOPLAY_INAUDIBLE ||
                    (perm.permission == GeckoSession.PermissionDelegate.PERMISSION_AUTOPLAY_AUDIBLE && !hidden)
                return GeckoResult.fromValue(if (allowed) GeckoSession.PermissionDelegate.ContentPermission.VALUE_ALLOW
                                             else GeckoSession.PermissionDelegate.ContentPermission.VALUE_DENY)
            }
        }
        session.progressDelegate = object : GeckoSession.ProgressDelegate {
            override fun onPageStart(session: GeckoSession, url: String) {
                loading = true
                started = url
            }
            override fun onPageStop(session: GeckoSession, success: Boolean) {
                loading = false
                if (success) scanSoon()
            }
        }
        session.open(Gecko.runtime)
        session.userAgent.accept { ua -> if (ua != null) userAgent = ua }
        // The visible page is the extension's active tab; one out of sight still runs as if shown.
        if (hidden) session.setActive(true) else Gecko.runtime.webExtensionController.setTabActive(session, true)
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

    /** Opens an address, or searches for words (layout.md: the address field takes either). */
    fun go(text: String) {
        opened++
        val target = addressOf(text)
        Gecko.setAdBlocker(Browser.blocksAds(ctx, target, incognito)).accept { session.loadUri(target) }
    }

    /** Reload: the page loads again and is looked through again (layout.md's tooltip). */
    fun reload() = Gecko.setAdBlocker(Browser.blocksAds(ctx, url, incognito)).accept {
        scannedUrl = ""
        session.reload()
    }

    /** The extension's items for this page, as the desktop list shows them (state). */
    suspend fun refreshItems() {
        val tab = tabId ?: return
        val state = Gecko.ask(JSONObject().put("type", "state").put("tabId", tab), 20) as? JSONObject ?: return
        val list = state.optJSONArray("items") ?: JSONArray()
        items = (0 until list.length()).map { list.getJSONObject(it) }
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
            onDownload?.invoke(
                NewRequest(link, name, size, referer = page.ifEmpty { null }, cookies = cookies, userAgent = userAgent,
                           from = Uri.parse(page).host ?: Uri.parse(link).host)
            )
        }
    }

    fun close() {
        scope.cancel()
        scan?.cancel()
        session.close()
    }

    companion object {
        /** scheme://host:port of an address ("" for none). */
        fun origin(url: String): String = Uri.parse(url).let { if (it.host == null) "" else "${it.scheme}://${it.host}:${it.port}" }

        /** An address as typed, or a search for words with Google (Android names no default search engine to apps). */
        fun addressOf(text: String): String {
            val t = text.trim()
            if (Regex("^[a-zA-Z][a-zA-Z0-9+.-]*://").containsMatchIn(t) || t.startsWith("about:")) return t
            if (!t.contains(' ') && Regex("^[^/]+\\.[a-zA-Z]{2,}(:\\d+)?(/.*)?$|^localhost(:\\d+)?(/.*)?$|^\\d+\\.\\d+\\.\\d+\\.\\d+(:\\d+)?(/.*)?$").matches(t)) {
                return "https://$t"
            }
            return "https://www.google.com/search?q=" + Uri.encode(t)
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
 * The browser's one visible page (kept while the app runs, so Browse opens where it was), the incognito page while
 * Incognito is on (layout.md [52]: shown instead, the normal page kept behind it for Leave), and what's remembered.
 */
object Browser {
    var page: Page? = null
        private set
    /** The incognito page while Incognito is on. */
    var incognito by mutableStateOf<Page?>(null)
        private set
    /** Each site's ad-blocker switch set while incognito: for that session only, never remembered. */
    private val incognitoAds = mutableMapOf<String, Boolean>()

    fun page(ctx: Context): Page {
        Gecko.start(ctx)
        return page ?: Page(ctx.applicationContext).also { page = it }
    }

    /** The page Browse shows: the incognito one while Incognito is on. */
    fun shown(ctx: Context): Page = incognito ?: page(ctx)

    /** ☰ ▸ Incognito: an empty page in Gecko's private mode, shown in place of the normal page (kept for Leave). */
    fun startIncognito(ctx: Context): Page {
        incognito?.let { return it }
        val normal = page(ctx)
        Gecko.runtime.webExtensionController.setTabActive(normal.session, false)
        normal.session.setActive(false)
        return Page(ctx.applicationContext, incognito = true).also { incognito = it }
    }

    /**
     * Leave (or Quit): back to the page that was open before. Its page closes at once (Gecko's last private one, which
     * drops its site data, cache and back/forward list, so a new incognito page right after starts empty), then every
     * cookie left in the private store is deleted. False when Incognito wasn't on.
     */
    fun leaveIncognito(): Boolean {
        val gone = incognito ?: return false
        incognito = null
        incognitoAds.clear()
        page?.let {
            it.session.setActive(true)
            Gecko.runtime.webExtensionController.setTabActive(it.session, true)
        }
        gone.close()
        Gecko.forgetIncognito()
        return true
    }

    /** Tests: the next Browse starts with a page of its own. */
    fun reset() {
        leaveIncognito()
        page?.close()
        page = null
    }

    /** History and Favorites of the app's list (null while the list is let go, as in a test's new list). */
    fun places(ctx: Context): Places? = runCatching { AppModel.get(ctx).places }.getOrNull()

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("hdm", Context.MODE_PRIVATE)

    /** The last page shown, opened by the next Browse after a restart (never an incognito one). */
    fun lastPage(ctx: Context): String? = prefs(ctx).getString("browserLastPage", null)

    fun remember(ctx: Context, url: String) = prefs(ctx).edit().putString("browserLastPage", url).apply()

    /** Clear History took the last page out: the next Browse after a restart opens a blank page. */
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
