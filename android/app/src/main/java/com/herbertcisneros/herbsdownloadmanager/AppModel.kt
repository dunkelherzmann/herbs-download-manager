package com.herbertcisneros.herbsdownloadmanager

import kotlinx.coroutines.cancelAndJoin
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Environment
import android.os.Looper
import com.herbertcisneros.herbsdownloadmanager.core.AddPlan
import com.herbertcisneros.herbsdownloadmanager.core.AddResult
import com.herbertcisneros.herbsdownloadmanager.core.DownloadManager
import com.herbertcisneros.herbsdownloadmanager.core.SegmentInfo
import com.herbertcisneros.herbsdownloadmanager.core.WhenFileExists
import com.herbertcisneros.herbsdownloadmanager.ui.NewRequest
import com.herbertcisneros.herbsdownloadmanager.core.DownloadRow
import com.herbertcisneros.herbsdownloadmanager.core.DownloadStatus
import com.herbertcisneros.herbsdownloadmanager.core.Filter
import com.herbertcisneros.herbsdownloadmanager.core.Settings
import com.herbertcisneros.herbsdownloadmanager.core.TrashItem
import com.herbertcisneros.herbsdownloadmanager.core.filterMatches
import com.herbertcisneros.herbsdownloadmanager.core.searchMatches
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.io.File

/** A short note in the footer for a few seconds, with an optional action ("2 removed" with Undo). */
data class Note(val text: String, val action: String? = null, val run: (() -> Unit)? = null, val stamp: Long = System.nanoTime())

/**
 * The one download list for every screen and the background service: hd-core's manager, the list as last read (twice a
 * second, as on the desktop), and the app's own choices kept in SharedPreferences (the chosen chip, the VPN note,
 * Only on Wi-Fi, the last Save to folder).
 */
class AppModel(val ctx: Context, val dataDir: File, val downloadsDir: File) {
    // The phone's proxy is found for each address (Part III §9.2): set before the manager makes its client.
    val core: DownloadManager = run {
        com.herbertcisneros.herbsdownloadmanager.core.setProxyFinder(PhoneProxy)
        DownloadManager.open(dataDir.path)
    }
    private val prefs = ctx.getSharedPreferences("hdm", Context.MODE_PRIVATE)
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private val _rows = MutableStateFlow<List<DownloadRow>>(emptyList())
    val rows: StateFlow<List<DownloadRow>> = _rows
    private val _queueRunning = MutableStateFlow(false)
    val queueRunning: StateFlow<Boolean> = _queueRunning
    private val _queueText = MutableStateFlow<String?>(null)
    val queueText: StateFlow<String?> = _queueText
    /** The list or settings set aside as the list was opened (spec §10), said once on Downloads; empty once said. */
    private val _damaged = MutableStateFlow(core.damaged())
    val damaged: StateFlow<List<com.herbertcisneros.herbsdownloadmanager.core.SetAside>> = _damaged
    fun damagedSaid() { _damaged.value = emptyList() }
    private val _note = MutableStateFlow<Note?>(null)
    val note: StateFlow<Note?> = _note
    /** The archives waiting for a password (§20), oldest first: the first is asked over any screen. */
    private val _passwordAsks = MutableStateFlow<List<com.herbertcisneros.herbsdownloadmanager.core.PasswordAsk>>(emptyList())
    val passwordAsks: StateFlow<List<com.herbertcisneros.herbsdownloadmanager.core.PasswordAsk>> = _passwordAsks
    private val _settings = MutableStateFlow(core.settings())
    val settings: StateFlow<Settings> = _settings
    private val _trash = MutableStateFlow<List<TrashItem>>(emptyList())
    val trash: StateFlow<List<TrashItem>> = _trash
    /** The in-app browser's History and Favorites, in the list's own data folder. */
    val places by lazy { com.herbertcisneros.herbsdownloadmanager.browser.Places(dataDir) }

    val filter = MutableStateFlow(Filter.entries.getOrElse(prefs.getInt("filter", 0)) { Filter.ALL })
    /** Downloads' Category chip (P7–P9): the key of the category picked ("music", "own:Lectures", "other"), null for all. */
    val category = MutableStateFlow(prefs.getString("category", null))

    /** Settings ▸ Categories (Part I §21). Auto-categorize was kept off until this screen was built: on once now, as
     *  on a new list (the approved default). */
    private val _categories = MutableStateFlow(run {
        if (!prefs.getBoolean("categoriesOnce", false)) {
            core.setAutoCategorize(true)
            prefs.edit().putBoolean("categoriesOnce", true).apply()
        }
        core.categories(categoryBase())
    })
    val categories: StateFlow<com.herbertcisneros.herbsdownloadmanager.core.CategoriesInfo> = _categories
    val checkVpn = MutableStateFlow(prefs.getBoolean("checkVpn", true))
    /** Settings ▸ Show Thumbnails: pictures, video frames and audio covers in the list in place of the file-type icon. */
    val showThumbnails = MutableStateFlow(prefs.getBoolean("showThumbnails", true))
    val onlyWifi = MutableStateFlow(prefs.getBoolean("onlyWifi", false))
    /** The VPN state the note was dismissed in ("off"), or null while it isn't dismissed. */
    val vpnDismissedIn = MutableStateFlow(prefs.getString("vpnDismissedIn", null))
    val vpnOn = MutableStateFlow<Boolean?>(null)
    /** Whether the phone is on Wi-Fi now (null until Android says); Only on Wi-Fi holds downloads back without it. */
    val onWifi = MutableStateFlow<Boolean?>(null)
    /** The bar of segments of each unfinished download, for the list's rows. */
    private val _segments = MutableStateFlow<Map<ULong, List<SegmentInfo>>>(emptyMap())
    val segments: StateFlow<Map<ULong, List<SegmentInfo>>> = _segments
    /** Browse's Found on this page folded to its round button [44]: one choice for every tab, kept across restarts. */
    val foundFolded = MutableStateFlow(prefs.getBoolean("foundFolded", false))
    fun setFoundFolded(folded: Boolean) {
        foundFolded.value = folded
        prefs.edit().putBoolean("foundFolded", folded).apply()
    }
    /** The Download screen's last tab (remembered). */
    var detailTab: Int
        get() = prefs.getInt("detailTab", 0)
        set(v) = prefs.edit().putInt("detailTab", v).apply()
    /**
     * What Only on Wi-Fi paused when the phone left Wi-Fi, to go on when it's back, and whether the queue ran: kept in
     * the list's folder, so they go on even after Android ended the app while it waited.
     */
    private val heldFile = File(dataDir, "wifi-held.json")
    private var heldBack: List<ULong> = emptyList()
    private var queueHeld = false
    /** The last reading of the list taken before the hold. */
    private var heldAt = 0L
    /** The last reading taken before the held ones went on: shown late, it still counts as held. */
    private var resumedAt = 0L

    /** What one reading of the list found; [n] counts the readings, so an older one never replaces a newer one. */
    private class Reading(
        val n: Long, val rows: List<DownloadRow>, val queueRunning: Boolean, val queueText: String?,
        val segments: Map<ULong, List<SegmentInfo>>,
        val asks: List<com.herbertcisneros.herbsdownloadmanager.core.PasswordAsk>,
    )
    private val reading = Any()
    private var readings = 0L
    /** The newest reading shown (main thread only). */
    private var shownReading = 0L
    private var poll: Job? = null
    /** Set by Quit: a reading of the list already under way then changes nothing (it could start the service again). */
    @Volatile private var closed = false
    /** Tests only: while set the list isn't read, as when a download changes and changes back between two readings. */
    @Volatile var holdList = false

    init {
        runCatching {
            val o = org.json.JSONObject(heldFile.readText())
            val ids = o.getJSONArray("ids")
            heldBack = (0 until ids.length()).map { ids.getLong(it).toULong() }
            queueHeld = o.getBoolean("queue")
        }
        Words.use(ctx, dataDir.path)
        core.useAppTrash(File(dataDir, "Trash").path)
        SiteCookies.restore(this)
        // Nothing collects the list before the model exists, so its first reading is shown on any thread.
        read()?.let(::show)
        poll = scope.launch {
            while (true) {
                delay(500)
                val r = read() ?: continue
                withContext(Dispatchers.Main) { show(r) }
            }
        }
    }

    /**
     * Reads the list again (twice a second, and at once after each action). It may be read on any thread, but it
     * reaches the list on the main thread, where the screen's collectors resume: set from the poll's thread, one ended
     * in `View.requestLayout` there (bugs.md 2026-12-05). A call off the main thread returns once it's shown.
     */
    fun refresh() {
        val r = read() ?: return
        if (Looper.myLooper() == Looper.getMainLooper()) show(r) else runBlocking(Dispatchers.Main) { show(r) }
    }

    private fun read(): Reading? {
        if (closed || holdList) return null
        return try {
            synchronized(reading) {
                val rows = core.rows()
                Reading(
                    ++readings, rows, core.queueRunning(), core.queueText(),
                    rows.filter { !it.status.isFinished && it.downloaded > 0u }.take(40)
                        .associate { r -> r.id to (core.detail(r.id)?.segments ?: emptyList()) },
                    core.passwordAsks(),
                )
            }
        } catch (e: IllegalStateException) {
            // The list was let go while it was read (Quit, or a test's new list): nothing to show any more.
            if (!closed) throw e
            null
        }
    }

    private fun show(r: Reading) {
        if (closed || r.n <= shownReading) return
        shownReading = r.n
        _rows.value = r.rows
        _queueRunning.value = r.queueRunning
        _queueText.value = r.queueText
        _segments.value = r.segments
        _passwordAsks.value = r.asks
        // A held download removed from the list waits no more (else the service would wait for Wi-Fi for nothing).
        val held = synchronized(this) {
            val ids = r.rows.map { it.id }.toSet()
            // Only a reading taken after the hold: an older one, shown late, may not have the download yet.
            if (r.n > heldAt && heldBack.any { it !in ids }) { heldBack = heldBack.filter { it in ids }; saveHeld() }
            // Held until applyWifiRule lets them go, not as soon as Wi-Fi is back, and a reading taken before they went
            // on, shown after, still has them paused: else the service stopped for a moment in between, and Android
            // doesn't let it start again from the background.
            heldBack.isNotEmpty() || queueHeld || r.n <= resumedAt
        }
        Background.update(ctx, this, r.rows, r.queueRunning, r.queueText, held)
    }

    fun refreshTrash() {
        _trash.value = core.trashItems()
    }

    /** Where a category's own folder is: Settings' Save to, or the phone's Download. */
    fun categoryBase(): String = core.settings().saveTo ?: downloadsDir.path

    fun refreshCategories() { _categories.value = core.categories(categoryBase()) }

    fun setCategory(key: String?) {
        category.value = key
        prefs.edit().putString("category", key).apply()
    }

    fun setAutoCategorize(on: Boolean) { core.setAutoCategorize(on); refreshCategories() }

    /** Saves a category (`key` null: a new one); returns what the core kept. Rows move into their new groups. */
    fun saveCategory(key: String?, name: String, folder: String?, types: String, sites: String): com.herbertcisneros.herbsdownloadmanager.core.CategorySaved {
        val r = core.saveCategory(key, name, folder, types, sites)
        if (key != null && r.key != key && category.value == key) setCategory(r.key)
        refreshCategories()
        refresh()
        return r
    }

    fun deleteCategory(key: String) {
        core.deleteCategory(key)
        if (category.value == key) setCategory(null)
        refreshCategories()
        refresh()
    }

    fun setFilter(f: Filter) {
        filter.value = f
        prefs.edit().putInt("filter", f.ordinal).apply()
    }

    /** Where a new download is saved: the last folder chosen, or Settings' Save to, or the phone's Download. */
    fun saveFolder(): String =
        prefs.getString("lastFolder", null) ?: settings.value.saveTo ?: downloadsDir.path

    fun rememberFolder(folder: String) = prefs.edit().putString("lastFolder", folder).apply()

    /** Unpack (§20): unpacks these finished archives whatever S27 is; a locked one asks for its password again. */
    fun unpack(ids: List<ULong>) {
        scope.launch(Dispatchers.IO) { core.unpack(ids); refresh() }
    }

    /** The answer to a password ask: a password to try, or null (Skip, Cancel) to leave the archive packed. */
    fun answerPassword(id: ULong, password: String?) {
        _passwordAsks.value = _passwordAsks.value.filter { it.id != id }
        scope.launch(Dispatchers.IO) { core.answerPassword(id, password); refresh() }
    }

    fun setSettings(s: Settings) {
        core.setSettings(s)
        _settings.value = core.settings()
        refreshCategories()
    }

    fun setShowThumbnails(on: Boolean) {
        showThumbnails.value = on
        prefs.edit().putBoolean("showThumbnails", on).apply()
    }

    fun setCheckVpn(on: Boolean) {
        checkVpn.value = on
        // Turning the check off and on again brings a dismissed note back.
        vpnDismissedIn.value = null
        prefs.edit().putBoolean("checkVpn", on).remove("vpnDismissedIn").apply()
    }

    fun setOnlyWifi(on: Boolean) {
        onlyWifi.value = on
        prefs.edit().putBoolean("onlyWifi", on).apply()
        applyWifiRule()
    }

    /** Android says the phone's network changed. */
    fun networkChanged(wifi: Boolean) {
        onWifi.value = wifi
        applyWifiRule()
    }

    /** True while Only on Wi-Fi holds downloads back (on and off Wi-Fi). */
    val heldForWifi get() = onlyWifi.value && onWifi.value == false

    /**
     * Only on Wi-Fi: off Wi-Fi, running downloads pause and the queue stops, remembered; back on Wi-Fi (or with the
     * switch off) they go on by themselves. While Android hasn't said which network it is, held ones keep waiting.
     */
    private fun applyWifiRule() {
        synchronized(this) {
            // A network callback under way as the list was let go: its core may be closed already.
            if (closed) return
            if (heldForWifi) {
                if (heldBack.isEmpty() && !queueHeld) {
                    heldAt = synchronized(reading) { readings }
                    heldBack = core.rows().filter { it.status.isRunning }.map { it.id }
                    queueHeld = core.queueRunning()
                    core.pause(heldBack)
                    core.stopQueue()
                    saveHeld()
                    if (heldBack.isNotEmpty() || queueHeld) showNote(t("model.waitingForWifi"))
                }
            } else if ((heldBack.isNotEmpty() || queueHeld) && (!onlyWifi.value || onWifi.value == true)) {
                if (queueHeld) core.startQueue()
                core.resume(heldBack)
                // After the resume: a reading taken while it ran may still have them paused.
                resumedAt = synchronized(reading) { readings }
                heldBack = emptyList()
                queueHeld = false
                saveHeld()
            }
        }
        refresh()
    }

    private fun saveHeld() {
        if (heldBack.isEmpty() && !queueHeld) { heldFile.delete(); return }
        val o = org.json.JSONObject().put("ids", org.json.JSONArray(heldBack.map { it.toLong() })).put("queue", queueHeld)
        val tmp = File(dataDir, "wifi-held.json.tmp")
        // A full disk mustn't end the app on the network's thread: the held list in memory still holds.
        try {
            java.io.FileOutputStream(tmp).use { it.write(o.toString().toByteArray()); it.fd.sync() }
            tmp.renameTo(heldFile)
        } catch (e: java.io.IOException) {
            android.util.Log.w("hdm", "the downloads held for Wi-Fi couldn't be saved: $e")
        }
    }

    /**
     * Adds a download. A name another file has is kept under a new one, skipped or replaced as Settings say (New
     * Download asks first and passes the name it chose). Off Wi-Fi with Only on Wi-Fi, it waits in the queue.
     */
    fun add(
        url: String, mirrors: List<String>, folder: String, name: String?, size: ULong?, connections: UInt, start: Boolean,
        early: ULong?, stream: Boolean, soundOnly: Boolean, request: NewRequest?,
    ): AddResult? {
        var chosen = name
        if (name == null) {
            val plan = core.planAdd(url, null, folder, size, stream, soundOnly)
            if (plan is AddPlan.Clash) when (settings.value.whenFileExists) {
                WhenFileExists.SKIP -> { early?.let { core.cancelEarly(it) }; return null }
                WhenFileExists.REPLACE -> {
                    plan.id?.let { core.remove(listOf(it), true) }
                    if (plan.id == null) plan.path?.let { runCatching { core.trashFile(it) } }
                }
                else -> chosen = plan.keptName
            }
        }
        val go = start && !heldForWifi
        // A page's download goes as the page asked for it (its cookies, address and the browser's User-Agent).
        val page = request?.pageFor(url)
        if (page != null && request.incognito != true) SiteCookies.keep(this, listOf(url), page.cookies.orEmpty(), page.referer.orEmpty())
        val r = if (page != null) core.addFromPage(url, mirrors, folder, chosen, size, connections, go, early, stream, soundOnly, page)
        else core.add(url, mirrors, folder, chosen, size, connections, go, early, stream, soundOnly)
        if (start && !go) showNote(t("model.waitingForWifi"))
        else if (r.asMirror) showNote(t("model.addedAsMirror", "name" to core.rows().firstOrNull { it.id == r.id }?.name))
        refresh()
        return r
    }

    /**
     * Follows the phone's network: whether a VPN is on (Android says only that some VPN is, never which) and whether
     * it's on Wi-Fi ([onWifiNow]: the default network, with or without internet). Tests leave it off and say what the
     * network is themselves.
     */
    fun watchNetwork() {
        unwatchNetwork()
        val cm = ctx.getSystemService(ConnectivityManager::class.java)
        fun check() {
            val default = cm.activeNetwork
            val all = cm.allNetworks.mapNotNull { n -> cm.getNetworkCapabilities(n)?.let { n to it } }
            vpnChanged(all.any { it.second.hasTransport(NetworkCapabilities.TRANSPORT_VPN) })
            // No default network for a moment (Wi-Fi to mobile data, a reconnect): keep the last answer, else running
            // downloads would pause and go on again, and one that can't resume would start over.
            if (default == null) return
            networkChanged(onWifiNow(all.map { (n, c) ->
                Net(n == default, c.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || c.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET),
                    c.hasTransport(NetworkCapabilities.TRANSPORT_VPN), c.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED))
            }))
        }
        val callback = { object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = check()
            override fun onLost(network: Network) = check()
            override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) = check()
        } }
        val request = NetworkRequest.Builder().removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build()
        val any = callback()
        cm.registerNetworkCallback(request, any)
        // The default network changing (mobile data to Wi-Fi) is told here, after activeNetwork has moved.
        val default = callback()
        cm.registerDefaultNetworkCallback(default)
        watching = listOf(any, default)
        check()
    }

    @Volatile private var watching: List<ConnectivityManager.NetworkCallback> = emptyList()

    /** Stops following the network (Quit, or a test's new list): a let-go list mustn't hear of it any more. */
    private fun unwatchNetwork() {
        val cm = ctx.getSystemService(ConnectivityManager::class.java)
        watching.forEach { runCatching { cm.unregisterNetworkCallback(it) } }
        watching = emptyList()
    }

    /** Quit Herb's DM: pauses what runs (it goes on at the next launch, §10), stops the service and lets the list go. */
    fun quit() {
        closed = true
        unwatchNetwork()
        poll?.cancel()
        core.quit(5.0)
        Background.stopAll(ctx)
        synchronized(Companion) { if (model === this) model = null }
    }

    /** The VPN state changed: a note dismissed in another state shows again once no VPN is on. */
    fun vpnChanged(on: Boolean) {
        val was = vpnOn.value
        vpnOn.value = on
        if (was != null && was != on && on) {
            vpnDismissedIn.value = null
            prefs.edit().remove("vpnDismissedIn").apply()
        }
    }

    fun dismissVpnNote() {
        vpnDismissedIn.value = "off"
        prefs.edit().putString("vpnDismissedIn", "off").apply()
    }

    /** "Downloading “…”" after a page's download was added, for the browser's bubble (AddedBubble): its text and when. */
    val addedBubble = MutableStateFlow<Pair<String, Long>?>(null)

    fun showAdded(text: String) {
        addedBubble.value = text to System.nanoTime()
    }

    fun showNote(text: String, action: String? = null, run: (() -> Unit)? = null) {
        _note.value = Note(text, action, run)
    }

    fun clearNote(n: Note) {
        if (_note.value?.stamp == n.stamp) _note.value = null
    }

    // --- Actions on downloads (spec §4) -------------------------------------------------------------------------

    fun resume(ids: List<ULong>) = act { if (ids.isEmpty()) core.startQueue() else core.resume(ids) }
    fun pause(ids: List<ULong>) = act { core.pause(ids) }
    fun restart(ids: List<ULong>) = act { core.restart(ids) }
    fun startQueue() = act { core.startQueue() }
    fun stopQueue() = act { core.stopQueue() }
    fun stopAll() = act { core.pauseAll() }

    /** Delete: removes the entries, and with `files` moves their files to the app's Trash; "N removed" with Undo. */
    fun delete(ids: List<ULong>, files: Boolean) {
        scope.launch(Dispatchers.IO) { deleteNow(ids, files) }
    }

    /** Delete, waiting until it's done (a running download is let stop first, so call it off the main thread). */
    fun deleteNow(ids: List<ULong>, files: Boolean) {
        val kept = core.remove(ids, files)
        refresh()
        refreshTrash()
        val text = if (kept.isEmpty()) tn("model.removed", ids.size)
        else tn("model.removedKept", kept.size, "removed" to ids.size)
        showNote(text, t("common.undo")) { undoDelete() }
    }

    /** Move to Trash: the entries and their files go to the app's Trash (☰ ▸ Trash); "N moved to the Trash" with Undo. */
    fun trash(ids: List<ULong>) {
        scope.launch(Dispatchers.IO) { trashNow(ids) }
    }

    fun trashNow(ids: List<ULong>) {
        val kept = core.remove(ids, true)
        refresh()
        refreshTrash()
        val text = if (kept.isEmpty()) tn("model.trashed", ids.size)
        else tn("model.trashedKept", kept.size, "moved" to ids.size)
        showNote(text, t("common.undo")) { undoDelete() }
    }

    /**
     * Delete (enhancements.md 2026-12-03, Herbert: "delete deletes it permanently"): the entries and their files are
     * gone for good, not kept in the Trash. The core puts them in the Trash as it removes them; what it put there now is
     * erased at once, and a file it couldn't move is deleted where it is.
     */
    fun deleteForGood(ids: List<ULong>) {
        scope.launch(Dispatchers.IO) { deleteForGoodNow(ids) }
    }

    fun deleteForGoodNow(ids: List<ULong>) {
        val before = core.trashItems().map { it.id }.toSet()
        val kept = core.remove(ids, true)
        val added = core.trashItems().map { it.id }.filter { it !in before }
        core.deleteForever(added)
        val left = kept.filter { runCatching { !java.io.File(it).delete() }.getOrDefault(true) && java.io.File(it).exists() }
        refresh()
        refreshTrash()
        showNote(if (left.isEmpty()) tn("model.deleted", ids.size) else tn("model.deletedKept", left.size, "deleted" to ids.size))
    }

    fun undoDelete() {
        scope.launch {
            val n = withContext(Dispatchers.IO) { core.undoRemove() }
            refresh()
            refreshTrash()
            showNote(if (n == 0u) t("model.nothingToUndo") else tn("model.putBack", n.toLong()))
        }
    }

    fun restoreFromTrash(ids: List<ULong>) {
        scope.launch {
            val problems = withContext(Dispatchers.IO) { core.restoreFromTrash(ids) }
            refresh()
            refreshTrash()
            showNote(problems.firstOrNull() ?: tn("model.restored", ids.size))
        }
    }

    fun deleteForever(ids: List<ULong>) {
        scope.launch {
            withContext(Dispatchers.IO) { core.deleteForever(ids) }
            refreshTrash()
        }
    }

    fun emptyTrash() {
        scope.launch {
            withContext(Dispatchers.IO) { core.emptyTrash() }
            refreshTrash()
        }
    }

    private fun act(f: () -> Unit) {
        f()
        refresh()
    }

    /** The rows a chip and the search show, newest first (the core's order). */
    fun visible(rows: List<DownloadRow>, filter: Filter, search: String): List<DownloadRow> =
        rows.filter { filterMatches(filter, it.status) && (search.isEmpty() || searchMatches(it, search)) }

    companion object {
        @Volatile private var model: AppModel? = null

        /** The app's model, made at first use (the list lives in the app's own files; downloads go to Download). */
        fun get(ctx: Context): AppModel = model ?: synchronized(this) {
            model ?: AppModel(
                ctx.applicationContext,
                File(ctx.filesDir, "hdm").apply { mkdirs() },
                Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS),
            ).also { model = it; it.watchNetwork(); ScheduleAlarms.follow(it) }
        }

        /** Tests: a fresh list in its own folder (the old one is let go). */
        fun reset(ctx: Context, dataDir: File, downloadsDir: File): AppModel = synchronized(this) {
            // Every job of the old list stops first, and one in the middle of a refresh() finishes it: cancel alone
            // let a refresh call the closed core ("DownloadManager object has already been destroyed", flaky tests).
            model?.let { it.closed = true; it.unwatchNetwork(); kotlinx.coroutines.runBlocking { it.scope.coroutineContext[Job]!!.cancelAndJoin() }; it.core.quit(5.0); it.core.close() }
            Background.stopAll(ctx)
            ctx.getSharedPreferences("hdm", Context.MODE_PRIVATE).edit().clear().commit()
            AppModel(ctx.applicationContext, dataDir.apply { mkdirs() }, downloadsDir.apply { mkdirs() }).also { model = it }
        }
    }
}

/** Connecting, downloading or finishing (waiting in the queue isn't running). */
val DownloadStatus.isRunning get() = this is DownloadStatus.Connecting || this is DownloadStatus.Downloading ||
    this is DownloadStatus.Finishing
val DownloadStatus.isFinished get() = this is DownloadStatus.Finished
val DownloadStatus.isPaused get() = this is DownloadStatus.Paused
val DownloadStatus.isFailed get() = this is DownloadStatus.Failed
val DownloadStatus.isWaiting get() = this is DownloadStatus.Waiting
