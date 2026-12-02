package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.test.espresso.Espresso
import androidx.test.platform.app.InstrumentationRegistry
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.browser.Gecko
import com.herbertcisneros.herbsdownloadmanager.browser.Page
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Browse, the in-app browser (layout.md [41–45]), against hd-mock's test pages (tools/hd-mock/browse): the address
 * row, a page's download taken with its cookies and address, Found on this page, the ad blocker and its switch per
 * site, and each browser bug of android-bugs.md group 2 that applies to it.
 */
class BrowseTest : Base() {
    companion object {
        /**
         * yelp.com and www.example.net answer on the phone (hd-mock through adb reverse), over plain http, for uBlock Origin's yelp.com
         * cosmetic filter: Gecko preferences for the tests only (Gecko.kt reads the file in debug builds).
         */
        @org.junit.BeforeClass @JvmStatic fun geckoPrefs() {
            val ctx = InstrumentationRegistry.getInstrumentation().targetContext
            File(ctx.filesDir, "geckoview-config.yaml").writeText(
                "prefs:\n  network.dns.localDomains: \"yelp.com, www.example.net\"\n  dom.security.https_first: false\n  dom.security.https_first_schemeless: false\n" +
                    "  network.stricttransportsecurity.preloadlist: false\n"
            )
        }
    }

    override fun beforeLaunch() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync { Browser.reset() }
    }

    private val page: Page get() = Browser.page!!

    private fun browse() {
        rule.onNodeWithText("Browse").performClick()
        waitUntil(90) { Gecko.ready.value && Gecko.ubo.value != null && Browser.page != null }
    }

    /** Opens an address and waits until it has loaded. */
    private fun open(url: String) {
        rule.runOnUiThread { page.go(url) }
        waitUntil(60) { page.url == url && !page.loading }
    }

    private fun foundSheet() = rule.onNode(hasText("Found on this page", substring = true) and hasClickAction()).performClick()

    private fun inCard(label: String, text: String) =
        rule.onNode(hasText(text) and hasClickAction() and hasAnyAncestor(hasTestTag("played:$label")))

    private fun finished(n: Int, seconds: Long = 90) =
        waitUntil(seconds) { model.rows.value.size == n && model.rows.value.all { it.status.isFinished } }

    private val pageUrl get() = "$L/browse/page.html"

    @Test fun theAddressRowOpensAPageAndBackReturnsToTheListKeepingIt() {
        browse()
        // No last page yet: a blank page with the address field ready.
        rule.onNodeWithTag("address").assertIsFocused()
        rule.onNodeWithTag("address").performTextInput(pageUrl)
        rule.onNodeWithTag("address").performImeAction()
        waitUntil(60) { page.title == "Ubuntu 24.04.2 LTS" }
        waitUntil { !page.loading }
        rule.onNodeWithTag("address").assertTextContains("127.0.0.1:8480/browse/page.html")
        // Its player in a frame from another site (frame.html, :8481) never takes the address.
        Thread.sleep(3000)
        assertEquals(pageUrl, page.url)
        Espresso.pressBack()
        waitFor("No downloads yet")
        browse()
        waitFor("Found on this page")
        assertEquals("leaving the browser keeps the page", pageUrl, page.url)
    }

    @Test fun theAddressFieldTakesAnAddressOrWords() {
        assertEquals("https://example.org", Page.addressOf("example.org"))
        assertEquals("http://127.0.0.1:8480/x", Page.addressOf("http://127.0.0.1:8480/x"))
        assertEquals("https://localhost:8480/x", Page.addressOf("localhost:8480/x"))
        assertEquals("https://www.google.com/search?q=ubuntu%20iso", Page.addressOf("ubuntu iso"))
        assertEquals("guarded.bin", Page.dispositionName("attachment; filename=\"guarded.bin\""))
        assertEquals("Ä b.zip", Page.dispositionName("attachment; filename=\"x.zip\"; filename*=UTF-8''%C3%84%20b.zip"))
    }

    /**
     * A page's download opens New Download with the page's cookies, address and User-Agent, and the server that
     * wants them gives the file (layout.md [45]). android-bugs.md: "Take downloads" turned itself off on reloads —
     * here the browser takes them always, through any number of reloads.
     */
    @Test fun aPagesDownloadOpensNewDownloadAndGoesWithItsCookiesThroughReloads() {
        browse()
        open(pageUrl)
        repeat(3) {
            rule.runOnUiThread { page.reload() }
            waitUntil { page.loading }
            // (Its looping video and frame don't always let the page say it finished: the reload is what counts.)
            runCatching { waitUntil(20) { !page.loading } }
        }
        rule.runOnUiThread { page.session.loadUri("$pageUrl#download") }
        waitFor("From 127.0.0.1, with its cookies", 60)
        // Checked with the page's cookies and address: guarded.bin answers 401 to anything else.
        waitFor("resumable", 60)
        rule.onNodeWithTag("name").assertTextContains("guarded.bin")
        rule.onNode(hasText("Download") and hasClickAction() and !hasText("New") and !hasText("64-bit")).performClick()
        finished(1)
        assertEquals(2L shl 20, File(dl, "guarded.bin").length())
    }

    /**
     * Found on this page lists what the page played (a stream, a video file, a player in another site's frame) and the
     * files it links to, with the At least filter and the selection bar. android-bugs.md: TikTok videos showed no
     * picture or length — the clip answers only a request with the page's cookie and address, so its picture and
     * length show only when the preview asks as the page would.
     */
    @Test fun foundOnThisPageListsWhatItPlayedAndItsFiles() {
        browse()
        open(pageUrl)
        waitUntil(60) { page.items.size >= 3 && page.files.any { it.name == "sum.bin" } }
        foundSheet()
        waitFor("Played on this page")
        rule.onNode(hasTestTag("picture") and hasAnyAncestor(hasTestTag("played:clip.mp4"))).let { pic ->
            waitUntil(30) { runCatching { pic.assertExists() }.isSuccess }
        }
        rule.onNode(hasText("0:06", substring = true) and hasAnyAncestor(hasTestTag("played:clip.mp4"))).assertExists()
        rule.onNode(hasText("HLS") and hasAnyAncestor(hasTestTag("played:Ubuntu 24.04.2 LTS"))).assertExists()
        rule.onNode(hasTestTag("Quality to download") and hasText("1080p") and hasAnyAncestor(hasTestTag("played:Ubuntu 24.04.2 LTS"))).assertExists()
        rule.onNodeWithTag("file:sum.bin").performScrollTo()
        rule.onNodeWithTag("Smallest file to show").performClick()
        rule.onNodeWithText("10 MB").performClick()
        // Both are smaller: they leave the list (files of unknown size stay).
        waitUntil { !rule.exists("small.bin") && !rule.exists("sum.bin") }
        rule.onNodeWithTag("Smallest file to show").performClick()
        rule.onNodeWithText("any").performClick()
        rule.onNodeWithTag("file:small.bin").performScrollTo().performClick()
        rule.onNodeWithTag("file:sum.bin").performScrollTo().performClick()
        waitFor("2 selected")
        rule.onNodeWithTag("download-selected").performClick()
        finished(2)
        assertEquals(4L shl 20, File(dl, "small.bin").length())
        assertEquals(2L shl 20, File(dl, "sum.bin").length())
    }

    /**
     * android-bugs.md: embedded content — a video in another site's frame is listed, and goes with its frame's own
     * address as Referer (framed.mp4 answers nothing else).
     */
    @Test fun aVideoInAnotherSitesFrameDownloadsWithTheFramesAddress() {
        browse()
        open(pageUrl)
        waitUntil(60) { page.items.any { it.optString("url").endsWith("/framed.mp4") } }
        foundSheet()
        inCard("framed.mp4", "Download").performScrollTo().performClick()
        finished(1)
        assertTrue(File(dl, "framed.mp4").length() > 100_000)
    }

    /**
     * android-bugs.md: an embedded player's stream (/m3u8/<id>) failed with 403 — a playlist whose address has no
     * .m3u8 file is recognised, and the player's own headers (here its token) go with the playlist and every piece.
     */
    @Test fun aPlaylistNamedByAPathPartIsFoundAndGetsThePlayersHeaders() {
        browse()
        open("$L/browse/player.html")
        waitUntil(60) { page.items.any { it.optString("kind") == "stream" } }
        foundSheet()
        inCard("Embedded player", "Download").performClick()
        finished(1)
        assertTrue(File(dl, "Embedded player.mp4").length() > 50_000)
    }

    /**
     * android-bugs.md: Instagram reels and stories — a feed's reel whose DASH manifest comes in a data reply (its <
     * escaped) is listed and downloaded, and stays listed while the tab stays on the site.
     */
    @Test fun aFeedsManifestIsListedKeptOnTheSiteAndDownloaded() {
        browse()
        open("$L/browse/feed.html")
        waitUntil(60) { page.items.any { it.optString("kind") == "page-dash" } }
        open("$L/browse/story.html")
        waitUntil(30) { page.items.any { it.optString("kind") == "page-dash" } }
        foundSheet()
        rule.onNode(hasText("Video with sound · 90p · 0:06", substring = true) and hasAnyAncestor(hasTestTag("played:Story"))).assertExists()
        inCard("Story", "Download").performClick()
        finished(1)
        assertTrue(File(dl, "Story.mp4").length() > 50_000)
    }

    /**
     * The ad blocker (layout.md [43]): uBlock Origin blocks a banner its lists name and hides a box its cosmetic
     * filters name, and counts them; its switch lets one site's ads through, remembered for that site only.
     */
    @Test fun theAdBlockerBlocksAndHidesAndItsSwitchIsPerSite() {
        browse()
        // yelp.com (the phone itself here): a banner blocked by address, a box hidden by a generic cosmetic filter and
        // one by yelp.com's own.
        val yelp = "http://yelp.com:8480/browse/ads.html"
        val blocked = "Ads: box hidden, yelp box hidden, picture blocked"
        open(yelp)
        runCatching { waitUntil(30) { page.title == blocked } }
        assertEquals(blocked, page.title)
        waitUntil(10) { page.blocked >= 1 }
        rule.onNodeWithTag("shield").performClick()
        waitFor("blocked on this page")
        rule.onNodeWithText("Block ads on yelp.com").assertExists()
        rule.onNodeWithTag("block-ads").performClick()
        waitUntil(30) { page.title == "Ads: checking" }
        val shown = "Ads: box shown, yelp box shown, picture loaded"
        runCatching { waitUntil(30) { page.title == shown } }
        assertEquals(shown, page.title)
        Espresso.pressBack()
        // Another site keeps its ads blocked (yelp.com's own filter doesn't apply there); yelp.com stays as it was set.
        // (A named site: uBlock Origin applies no generic cosmetic filters to a bare address such as 127.0.0.1.)
        val other = "http://www.example.net:8480/browse/ads.html"
        open(other)
        val elsewhere = "Ads: box hidden, yelp box shown, picture blocked"
        runCatching { waitUntil(30) { page.title == elsewhere } }
        assertEquals(elsewhere, page.title)
        relaunch()
        assertTrue(!Browser.blocksAds(ctx, yelp) && Browser.blocksAds(ctx, other))
    }

    @Test fun aYouTubeShortIsFoundFromItsPlayerAndDownloadsWhole() {
        browse()
        // A Short Google's own Shorts guide for artists links to (the Shorts feed asks about cookies first in the EU).
        // YouTube's cookie question (EU) answered as before, "Reject all": in sight a person answers it in the page.
        kotlinx.coroutines.runBlocking { com.herbertcisneros.herbsdownloadmanager.browser.YouTube.consentAsked() }
        rule.runOnUiThread { page.go("https://m.youtube.com/shorts/urnPpXD8el0") }
        waitUntil(90) { Regex("/shorts/[\\w-]{11}").containsMatchIn(page.url) }
        waitUntil(120) { page.items.any { it.optString("kind") == "youtube" && it.optLong("size") > 0 } }
        val title = page.items.first { it.optString("kind") == "youtube" }.optString("title")
        foundSheet()
        inCard(title, "Download").performClick()
        finished(1, 600)
        val row = model.rows.value.single()
        assertTrue("${row.name} is whole", File(row.path!!).length() > 100_000 && File(row.path!!).length().toULong() == row.size)
    }

    /**
     * android-bugs.md: a pasted YouTube link listed the page's pictures — New Download lists the video (its title and
     * size) from its player, and downloads it. Needs the internet.
     */
    @Test fun aPastedYouTubeLinkListsTheVideoAndDownloadsIt() {
        rule.onNodeWithContentDescription("New Download").performClick()
        rule.onNodeWithTag("link").performTextClearance()
        rule.onNodeWithTag("link").performTextInput("https://www.youtube.com/watch?v=jNQXAC9IVRw")
        waitFor("YouTube video ·", 120)
        rule.onNodeWithTag("name").assertTextContains("Me at the zoo", substring = true)
        rule.onNode(hasText("YouTube video ·", substring = true) and hasText("0:19", substring = true) and hasTestTag("size")).assertExists()
        rule.onNode(hasText("Download") and hasClickAction() and !hasText("New")).performClick()
        finished(1, 300)
        assertTrue(File(model.rows.value.single().path!!).length() > 100_000)
    }

    @Test fun zzDiagnoseYouTube() {
        browse()
        kotlinx.coroutines.runBlocking { com.herbertcisneros.herbsdownloadmanager.browser.YouTube.consentAsked() }
        rule.runOnUiThread { page.go("https://m.youtube.com/shorts/urnPpXD8el0") }
        fun log(what: String) {
            val tab = page.tabId ?: return
            val p = kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "hdm-player").put("tabId", tab), 10) }
            val d = kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "hdm-youtube").put("tabId", tab), 10) }
            val rows = model.rows.value.joinToString { "${it.name} ${it.status} ${it.downloaded}/${it.size} ${it.url.take(40)}" }
            android.util.Log.i("HDMDIAG", "$what url=${page.url} player=$p ready=${(d as? org.json.JSONObject)?.optBoolean("ready")} rows=$rows")
        }
        repeat(5) { Thread.sleep(2000); log("before") }
        // A person's tap on the page's middle.
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        device.click(device.displayWidth / 2, device.displayHeight / 2)
        repeat(5) { Thread.sleep(2000); log("tapped") }
        kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "hdm-play").put("tabId", page.tabId), 10) }
        repeat(5) { Thread.sleep(2000); log("played") }
        val item = page.items.firstOrNull { it.optString("kind") == "youtube" }
        android.util.Log.i("HDMDIAG", "item=$item")
        if (item != null) {
            val a = kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "add").put("tabId", page.tabId).put("item", item).put("start", true), 120) }
            android.util.Log.i("HDMDIAG", "add=$a")
            repeat(20) { Thread.sleep(3000); model.refresh(); log("after") }
        }
    }

    @Test fun browseOpensTheLastPageAfterARestart() {
        browse()
        open(pageUrl)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { Browser.reset() }
        relaunch()
        browse()
        waitUntil(60) { page.url == pageUrl }
    }
}
