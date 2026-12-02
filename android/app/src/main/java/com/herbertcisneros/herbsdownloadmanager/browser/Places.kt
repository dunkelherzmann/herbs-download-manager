package com.herbertcisneros.herbsdownloadmanager.browser

import android.net.Uri
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** A page in History: its address, its title (empty until the page names itself) and when it was last visited. */
data class Visit(val url: String, val title: String, val at: Long)

/** A favorite: the page's address and the name it's kept under. */
data class Favorite(val url: String, val name: String)

/**
 * The in-app browser's History and Favorites (layout.md [49–51]), kept in the app's own storage (two JSON files in its
 * data folder), so they survive restarts. History holds each address once, at its last visit, newest first;
 * Favorites keep the order they were added in. Each change has its way back: [restoreVisit], [restoreFavorite].
 */
class Places(private val dir: File) {
    @OptIn(ExperimentalCoroutinesApi::class)
    private val writer = CoroutineScope(SupervisorJob() + Dispatchers.IO.limitedParallelism(1))
    private val historyFile = File(dir, "browser-history.json")
    private val favoritesFile = File(dir, "browser-favorites.json")

    private val _history = MutableStateFlow(readHistory())
    val history: StateFlow<List<Visit>> = _history
    private val _favorites = MutableStateFlow(readFavorites())
    val favorites: StateFlow<List<Favorite>> = _favorites

    // History.

    /** A visit: the address goes to the top, keeping its title until the page names itself again. */
    @Synchronized fun visit(url: String, title: String, at: Long = System.currentTimeMillis()) {
        val old = _history.value.firstOrNull { it.url == url }
        val now = Visit(url, title.ifBlank { old?.title.orEmpty() }, at)
        setHistory((_history.value.filter { it.url != url } + now).sortedByDescending { it.at }.take(MAX_VISITS))
    }

    /** The page named itself (its title came after its address). */
    @Synchronized fun retitle(url: String, title: String) {
        if (title.isBlank()) return
        val list = _history.value
        val i = list.indexOfFirst { it.url == url }
        if (i < 0 || list[i].title == title) return
        setHistory(list.toMutableList().also { it[i] = it[i].copy(title = title) })
    }

    /** ✕: takes one page out; returns it for Undo. */
    @Synchronized fun removeVisit(url: String): Visit? {
        val gone = _history.value.firstOrNull { it.url == url } ?: return null
        setHistory(_history.value.filter { it.url != url })
        return gone
    }

    /** Undo of ✕: the page back in its place (by its time), unless it was visited again meanwhile. */
    @Synchronized fun restoreVisit(v: Visit) {
        if (_history.value.any { it.url == v.url }) return
        setHistory((_history.value + v).sortedByDescending { it.at })
    }

    /** How many pages Clear History would take: those visited at or after `since` (0: everything). */
    fun countSince(since: Long) = _history.value.count { it.at >= since }

    /** Clear History: takes out the pages visited at or after `since`; returns how many went. */
    @Synchronized fun clearSince(since: Long): Int {
        val before = _history.value.size
        setHistory(_history.value.filter { it.at < since })
        return before - _history.value.size
    }

    // Favorites.

    fun isFavorite(url: String) = _favorites.value.any { it.url == url }

    /** Add to Favorites: the page under its title (its site when it has none); newest added last. */
    @Synchronized fun addFavorite(url: String, title: String) {
        if (isFavorite(url)) return
        setFavorites(_favorites.value + Favorite(url, title.ifBlank { siteOf(url) }))
    }

    /** Remove from Favorites, or Remove in Edit Favorite: returns where it was and what, for Undo. */
    @Synchronized fun removeFavorite(url: String): Pair<Int, Favorite>? {
        val i = _favorites.value.indexOfFirst { it.url == url }
        if (i < 0) return null
        val gone = _favorites.value[i]
        setFavorites(_favorites.value.filterIndexed { j, _ -> j != i })
        return i to gone
    }

    /** Undo of a removal: back in its place. */
    @Synchronized fun restoreFavorite(at: Int, f: Favorite) {
        if (isFavorite(f.url)) return
        setFavorites(_favorites.value.toMutableList().also { it.add(at.coerceIn(0, it.size), f) })
    }

    @Synchronized fun renameFavorite(url: String, name: String) {
        setFavorites(_favorites.value.map { if (it.url == url) it.copy(name = name) else it })
    }

    // Storage: each change is written in order, out of the way, to a file replaced whole.

    private fun setHistory(list: List<Visit>) {
        _history.value = list
        val json = JSONArray(list.map { JSONObject().put("url", it.url).put("title", it.title).put("at", it.at) }).toString()
        writer.launch { write(historyFile, json) }
    }

    private fun setFavorites(list: List<Favorite>) {
        _favorites.value = list
        val json = JSONArray(list.map { JSONObject().put("url", it.url).put("name", it.name) }).toString()
        writer.launch { write(favoritesFile, json) }
    }

    /** A file that can't be written (a full disk) is logged; the list in memory stays as it is. */
    private fun write(file: File, text: String) {
        runCatching {
            dir.mkdirs()
            val tmp = File(dir, file.name + ".tmp")
            tmp.writeText(text)
            check(tmp.renameTo(file)) { "couldn't replace ${file.name}" }
        }.onFailure { android.util.Log.e("HDMBROWSE", "History or Favorites couldn't be saved", it) }
    }

    private fun read(file: File): JSONArray = runCatching { JSONArray(file.readText()) }.getOrDefault(JSONArray())

    private fun readHistory() = read(historyFile).let { a ->
        (0 until a.length()).mapNotNull { a.optJSONObject(it) }.map { Visit(it.optString("url"), it.optString("title"), it.optLong("at")) }
            .filter { it.url.isNotEmpty() }.sortedByDescending { it.at }
    }

    private fun readFavorites() = read(favoritesFile).let { a ->
        (0 until a.length()).mapNotNull { a.optJSONObject(it) }.map { Favorite(it.optString("url"), it.optString("name")) }
            .filter { it.url.isNotEmpty() }
    }

    companion object {
        /** History keeps the last 5,000 pages. */
        const val MAX_VISITS = 5000

        /**
         * The letter on a page's tile: its site's own name (ubuntu for releases.ubuntu.com, wikipedia for
         * en.wikipedia.org); an address in numbers gives its first digit.
         */
        fun letterOf(url: String): String {
            val host = Uri.parse(url).host.orEmpty()
            val labels = host.split('.').filter { it.isNotEmpty() }
            val name = if (labels.size >= 2 && !host.all { it.isDigit() || it == '.' }) labels[labels.size - 2] else host
            return name.take(1).uppercase().ifEmpty { "?" }
        }

        /** A page's site, as rows show it: its host without "www.". */
        fun siteOf(url: String): String = Uri.parse(url).host.orEmpty().removePrefix("www.").ifEmpty { url }
    }
}
