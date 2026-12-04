package com.herbertcisneros.herbsdownloadmanager.browser

import android.content.Context
import android.net.Uri
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import com.herbertcisneros.herbsdownloadmanager.AppModel
import com.herbertcisneros.herbsdownloadmanager.isFinished
import com.herbertcisneros.herbsdownloadmanager.isFailed
import com.herbertcisneros.herbsdownloadmanager.isPaused
import com.herbertcisneros.herbsdownloadmanager.t
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONObject
import org.mozilla.geckoview.GeckoView

/**
 * A YouTube link given to New Download or the share sheet (android-bugs.md: a pasted YouTube link listed the page's
 * thumbnails): YouTube streams a video only through its own player, so the link is opened in a page run out of sight
 * (`Hidden`), whose player the desktop extension's youtube.js asks for the video (title, length, sizes) and then
 * downloads it from, as on the desktop. The page stays until its download ends.
 */
object YouTube {
    private val LINK = Regex("^https?://((www|m|music)\\.)?youtube\\.com/(watch\\?|shorts/|live/)|^https?://youtu\\.be/[\\w-]{6,}", RegexOption.IGNORE_CASE)

    fun isLink(url: String) = LINK.containsMatchIn(url.trim())

    /** youtu.be/ID as the watch page. */
    fun pageOf(url: String): String {
        val u = Uri.parse(url.trim())
        return if (u.host.equals("youtu.be", true)) "https://www.youtube.com/watch?v=${u.lastPathSegment}" else url.trim()
    }

    sealed interface Look {
        /** The video, as the extension lists it (its item), in the page that plays it. */
        data class Video(val page: Page, val item: JSONObject) : Look
        data object Live : Look
        data class Problem(val text: String) : Look
    }

    /** Opens the link out of sight, starts its player and waits for it to say what it plays (up to 90 s). */
    suspend fun look(ctx: Context, url: String): Look {
        Gecko.start(ctx)
        withTimeoutOrNull(60_000) { Gecko.ready.first { it } } ?: return Look.Problem(t("youtube.browserNoStart"))
        consentAsked()
        val page = Hidden.open(ctx, pageOf(url))
        val found = withTimeoutOrNull(90_000) {
            while (page.tabId == null) delay(200)
            val tab = page.tabId!!
            Gecko.ask(JSONObject().put("type", "hdm-mute").put("tabId", tab), 10)
            while (true) {
                // YouTube may send a page out of sight to its cookie page instead (2026-12-04, with the cookie set):
                // answered there, after which it goes on to the video.
                if (Uri.parse(page.url).host.equals("consent.youtube.com", true)) {
                    Gecko.ask(JSONObject().put("type", "hdm-youtube-reject").put("tabId", tab), 10)
                    delay(2_000)
                    continue
                }
                val video = Gecko.ask(JSONObject().put("type", "hdm-youtube").put("tabId", tab), 10) as? JSONObject
                if (video != null && video.optBoolean("live")) return@withTimeoutOrNull Look.Live
                page.refreshItems()
                val item = page.items.firstOrNull { it.optString("kind") == "youtube" && it.optLong("size") > 0 }
                if (item != null) {
                    // youtube.js downloads with the player's own stream, so the player must really play first.
                    return@withTimeoutOrNull if (startPlayer(tab, mute = true)) Look.Video(page, item)
                    else Look.Problem(t("youtube.playerNoStart"))
                }
                delay(500)
            }
            @Suppress("UNREACHABLE_CODE") null
        }
        if (found !is Look.Video) Hidden.close(page)
        return found ?: Look.Problem(t("youtube.noAnswer"))
    }

    /**
     * Makes sure the YouTube player in tab `tab` plays (its time moves) and youtube.js has seen its stream (`ready`),
     * which its download needs; on a phone the player doesn't start by itself (2026-12-02). Starts it when it doesn't
     * play: muted for a page out of sight (`mute`); in sight with its sound, muted only if the browser won't let it
     * start with sound. False if it didn't play within `seconds`.
     */
    suspend fun startPlayer(tab: Int, mute: Boolean, seconds: Int = 30): Boolean {
        var last: Double? = null
        for (i in 0 until seconds) {
            val time = playTime(tab)
            val ready = (Gecko.ask(JSONObject().put("type", "hdm-youtube").put("tabId", tab), 10) as? JSONObject)?.optBoolean("ready") == true
            if (time != null && last != null && time != last && ready) return true
            // Asked again every few seconds while it doesn't play (its player may not have been made yet).
            if (time == null && i % 4 == 0) {
                Gecko.ask(JSONObject().put("type", "hdm-play").put("tabId", tab).put("mute", mute || i >= 8), 10)
            }
            last = time
            delay(1_000)
        }
        return false
    }

    /** The time of the page's playing video, or null when none plays. */
    private suspend fun playTime(tab: Int): Double? {
        val videos = (Gecko.ask(JSONObject().put("type", "hdm-player").put("tabId", tab), 10) as? JSONObject)?.optJSONArray("videos") ?: return null
        return (0 until videos.length()).mapNotNull { videos.optJSONObject(it) }.filter { !it.optBoolean("paused", true) }
            .maxOfOrNull { it.optDouble("time") }
    }

    /** YouTube's cookie question (EU) answered "Reject all", unless answered before: a page out of sight can't ask. */
    suspend fun consentAsked() {
        Gecko.ask(JSONObject().put("type", "hdm-youtube-consent"), 10)
    }

    /** Downloads the video its page plays (the extension's add: the page streams it, the app joins it). */
    suspend fun add(look: Look.Video, start: Boolean, name: String?): JSONObject? {
        val m = JSONObject().put("type", "add").put("tabId", look.page.tabId).put("item", look.item).put("start", start)
        if (name != null) m.put("name", name)
        val answer = Gecko.ask(m, 120) as? JSONObject
        if (answer?.optBoolean("ok") == true) Hidden.keepUntilDone(look.page) else Hidden.close(look.page)
        return answer
    }
}

/**
 * Pages the app runs out of sight: in a view that is shown but can't be seen (transparent, behind everything), since
 * a player outside a shown view never really plays (CLAUDE.md, web views out of sight).
 */
object Hidden {
    val pages = mutableStateListOf<Page>()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    fun open(ctx: Context, url: String): Page {
        val page = Page(ctx.applicationContext, hidden = true)
        pages.add(page)
        page.go(url)
        return page
    }

    fun close(page: Page) {
        if (pages.remove(page)) page.close()
    }

    /** Keeps a page while a download it feeds runs (a fed download's link starts with hdm-feed:), then closes it. */
    fun keepUntilDone(page: Page) {
        scope.launch {
            while (true) {
                delay(5_000)
                // The app's model as it is now (a new list replaces the old one, whose core is then gone).
                val rows = runCatching { withContext(Dispatchers.IO) { AppModel.get(page.context).core.rows() } }.getOrNull() ?: break
                val fed = rows.filter { it.url.startsWith("hdm-feed:") }
                if (fed.all { it.status.isFinished || it.status.isFailed || it.status.isPaused }) break
            }
            close(page)
        }
    }
}

/** The views of the pages run out of sight; part of every window that may open one. */
@Composable
fun HiddenPages() {
    for (page in Hidden.pages) {
        Box(Modifier.size(320.dp, 180.dp).alpha(0f)) {
            AndroidView(
                factory = { c -> GeckoView(c).apply { setViewBackend(GeckoView.BACKEND_TEXTURE_VIEW); setSession(page.session) } },
                onRelease = { it.releaseSession() },
                modifier = Modifier.size(320.dp, 180.dp),
            )
        }
    }
}
