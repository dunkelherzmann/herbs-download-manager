package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasAnyDescendant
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
import com.herbertcisneros.herbsdownloadmanager.browser.Hidden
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
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            Browser.reset()
            // A YouTube page an earlier test left out of sight (it stays while its download runs).
            Hidden.pages.toList().forEach(Hidden::close)
        }
    }

    private val page: Page get() = Browser.page!!

    private fun browse() {
        rule.onNodeWithText("Browse").performClick()
        runCatching { waitUntil(90) { Gecko.ready.value && Gecko.ubo.value != null && Browser.page != null } }.onFailure {
            throw AssertionError("Browse didn't open: ready ${Gecko.ready.value}, uBlock Origin ${Gecko.ubo.value}, page ${Browser.page}", it)
        }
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
     * files it links to (real ones: GNU Hello's releases), with the At least filter and the selection bar.
     * android-bugs.md: TikTok videos showed no picture or length — the clip answers only a request with the page's
     * cookie and address, so its picture and length show only when the preview asks as the page would.
     */
    @Test fun foundOnThisPageListsWhatItPlayedAndItsFiles() {
        browse()
        open(pageUrl)
        runCatching { waitUntil(60) { page.items.size >= 3 } }.onFailure { throw AssertionError("played: ${page.items.map { it.optString("url") }}", it) }
        // The scan asks each linked file's server for its size (up to 120 s; GNU's server is far away and sometimes slow).
        runCatching { waitUntil(150) { page.files.any { it.name == "hello-2.10.tar.gz" } } }
            .onFailure { throw AssertionError("scanning ${page.scanning}, files ${page.files.map { it.name }}", it) }
        foundSheet()
        waitFor("Played on this page")
        rule.onNode(hasTestTag("picture") and hasAnyAncestor(hasTestTag("played:clip.mp4"))).let { pic ->
            waitUntil(30) { runCatching { pic.assertExists() }.isSuccess }
        }
        rule.onNode(hasText("0:06", substring = true) and hasAnyAncestor(hasTestTag("played:clip.mp4"))).assertExists()
        rule.onNode(hasText("HLS") and hasAnyAncestor(hasTestTag("played:Ubuntu 24.04.2 LTS"))).assertExists()
        rule.onNode(hasTestTag("Quality to download") and hasText("1080p") and hasAnyAncestor(hasTestTag("played:Ubuntu 24.04.2 LTS"))).assertExists()
        rule.onNodeWithTag("file:hello-2.10.tar.gz").performScrollTo()
        rule.onNodeWithTag("Smallest file to show").performClick()
        rule.onNodeWithText("10 MB").performClick()
        // Both are smaller: they leave the list (files of unknown size stay).
        waitUntil { !rule.exists("hello-2.12.1.tar.gz") && !rule.exists("hello-2.10.tar.gz") }
        rule.onNodeWithTag("Smallest file to show").performClick()
        rule.onNodeWithText("any").performClick()
        rule.onNodeWithTag("file:hello-2.12.1.tar.gz").performScrollTo().performClick()
        rule.onNodeWithTag("file:hello-2.10.tar.gz").performScrollTo().performClick()
        waitFor("2 selected")
        rule.onNodeWithTag("download-selected").performClick()
        finished(2, 180)
        // GNU Hello's releases, real files on a real server.
        assertEquals(1_033_297L, File(dl, "hello-2.12.1.tar.gz").length())
        assertEquals(725_946L, File(dl, "hello-2.10.tar.gz").length())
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
        // Herbert, 2026-12-03: a tiny bubble says it was added, over the sheet too.
        // (After the app has checked the file with its server.)
        runCatching { waitUntil(30) { shown(hasText("Downloading “framed.mp4”", substring = true) and hasAnyAncestor(hasTestTag("added-bubble"))) } }
            .onFailure { throw AssertionError("no bubble over the sheet; the last one posted: ${model.addedBubble.value}", it) }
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

    /**
     * bugs.md 2026-12-02 (Herbert's phone): the helper's icon on a video showed a red "!". content.js asks the
     * background script "hello" before each tap and refuses unless it names the manifest's version (an old background
     * script still running); background.js said 1.38 under a 1.39 manifest, so every tap failed.
     */
    @Test fun theHelperOnAVideoFindsTheExtensionsOwnVersion() {
        browse()
        val answer = kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "hello"), 20) } as org.json.JSONObject
        assertEquals(Gecko.hdm.value!!.metaData.version, answer.optString("script"))
    }

    /**
     * bugs.md 2026-12-02: Found on this page ended the app. A real video page over HTTPS (MDN's CC0 flower clip): the
     * core's HTTPS failed on Android (reqwest's certificate check wants a JVM handle the core never had: "Expect
     * rustls-platform-verifier to be initialized"), so its preview and its download failed. The clip downloads whole.
     */
    @Test fun aRealVideoOverHttpsIsListedAndDownloads() {
        browse()
        open("https://interactive-examples.mdn.mozilla.net/pages/tabbed/video.html")
        waitUntil(60) { page.items.any { it.optString("url").contains("/media/cc0-videos/flower.") } }
        val label = page.items.first { it.optString("url").contains("/media/cc0-videos/flower.") }.optString("url").substringAfterLast('/')
        foundSheet()
        rule.onNode(hasTestTag("picture") and hasAnyAncestor(hasTestTag("played:$label"))).let { pic ->
            waitUntil(60) { runCatching { pic.assertExists() }.isSuccess }
        }
        inCard(label, "Download").performScrollTo().performClick()
        finished(1, 120)
        val row = model.rows.value.single()
        assertTrue("$label is whole: ${row.size} bytes", row.size != null && row.size!! > 100_000uL && File(row.path!!).length().toULong() == row.size)
    }

    /**
     * bugs.md 2026-12-02: a stream's preview is made by the core (the extension's "preview"); its error over HTTPS
     * reached Gecko.kt as an exception it didn't catch, and the app closed as the Found sheet opened. A public Vimeo
     * video, played: the core answers its preview (Vimeo's stream says it's protected, so a refusal) and the app stays.
     */
    @Test fun aRealStreamsPreviewOverHttpsAnswersAndTheAppStays() {
        browse()
        open("https://vimeo.com/76979871")
        val streamed = setOf("stream", "dash", "page-dash")
        // Its player starts when asked (android.js's hdm-play), every few seconds until the stream is listed.
        var asked = 0L
        waitUntil(120) {
            val tab = page.tabId
            if (tab != null && System.currentTimeMillis() - asked > 5000) {
                asked = System.currentTimeMillis()
                kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "hdm-play").put("tabId", tab).put("mute", true), 10) }
            }
            page.items.any { it.optString("kind") in streamed }
        }
        val item = page.items.first { it.optString("kind") in streamed }
        val answer = kotlinx.coroutines.runBlocking {
            Gecko.ask(org.json.JSONObject().put("type", "preview").put("tabId", page.tabId).put("item", item), 60)
        } as org.json.JSONObject
        assertTrue("the core answered: $answer", answer.has("ok") && (answer.optBoolean("ok") || answer.optString("error").isNotEmpty()))
        foundSheet()
        waitFor("Played on this page")
        inCard(page.title, "Download").assertExists()
    }

    /**
     * Found in testing 2026-12-02: a long quality ("2160p · 712.4 MB", Big Buck Bunny in 4K on YouTube) squeezed the
     * card's Download button into a column of letters. The buttons keep their size; the picker takes what's left.
     */
    @Test fun aLongQualityLeavesTheCardsButtonsWhole() {
        browse()
        kotlinx.coroutines.runBlocking { com.herbertcisneros.herbsdownloadmanager.browser.YouTube.consentAsked() }
        rule.runOnUiThread { page.go("https://m.youtube.com/watch?v=aqz-KE-bpKQ") }
        waitUntil(120) { page.items.any { it.optString("kind") == "youtube" && (it.optJSONArray("qualities")?.length() ?: 0) > 1 } }
        val title = page.items.first { it.optString("kind") == "youtube" }.optString("title")
        foundSheet()
        // (The sheet draws its cards as it opens: waited for, not asked at once; it failed so once, 2026-12-03.)
        waitUntil(30) { shown(hasTestTag("Quality to download") and hasAnyAncestor(hasTestTag("played:$title"))) }
        val download = inCard(title, "Download").fetchSemanticsNode().size
        assertTrue("Download is ${download.width}×${download.height}", download.width > download.height)
    }

    // ---- The helper's button on a page's video (content.js), tapped as a person taps it -----------------------------

    /**
     * Where the page's view is on the screen, in pixels. A window of another app over the app's (the emulator's Google
     * services once opened their sign-in error over it) is sent away with Back first.
     */
    private fun geckoOnScreen(): android.graphics.Rect {
        val resumed = {
            var any = false
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                any = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
                    .getActivitiesInStage(androidx.test.runner.lifecycle.Stage.RESUMED).isNotEmpty()
            }
            any
        }
        if (runCatching { waitUntil(5) { resumed() } }.isFailure) {
            androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation()).pressBack()
            waitUntil(10) { resumed() }
        }
        var bounds: android.graphics.Rect? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val activity = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
                .getActivitiesInStage(androidx.test.runner.lifecycle.Stage.RESUMED).first()
            fun find(v: android.view.View): org.mozilla.geckoview.GeckoView? = v as? org.mozilla.geckoview.GeckoView
                ?: (v as? android.view.ViewGroup)?.let { g -> (0 until g.childCount).firstNotNullOfOrNull { find(g.getChildAt(it)) } }
            val gecko = find(activity.window.decorView) ?: error("no GeckoView on screen")
            val at = IntArray(2).also(gecko::getLocationOnScreen)
            bounds = android.graphics.Rect(at[0], at[1], at[0] + gecko.width, at[1] + gecko.height)
        }
        return bounds!!
    }

    /**
     * android.js's hdm-player: the page's videos and its frames' (each with its `rect` in the page), and the page's
     * size in CSS pixels (`view`).
     */
    private fun players(): org.json.JSONObject = kotlinx.coroutines.runBlocking {
        Gecko.ask(org.json.JSONObject().put("type", "hdm-player").put("tabId", page.tabId).put("frames", true), 10)
    } as? org.json.JSONObject ?: org.json.JSONObject()

    /** The top part of the page a test page's video fills (helper.html, reels.html, stories.html: 100% × 60vh). */
    private fun topOfPage(): android.graphics.RectF {
        val view = players().getJSONObject("view")
        return android.graphics.RectF(0f, 0f, view.getDouble("width").toFloat(), 0.6f * view.getDouble("height").toFloat())
    }

    /**
     * Taps `css` (a video's place in the page, CSS pixels) halfway down and `across` its width with a real tap, which Gecko turns into the
     * mouse move content.js shows its helper button at, then taps that button where content.js puts it on a touch
     * screen (the middle of what's on screen of the video), until the app has the download (a tap made before the page's video was
     * ready gets a red "!" and is tried again).
     */
    private fun tapTheHelper(across: Float = 0.5f, css: () -> android.graphics.RectF) {
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val tries = mutableListOf<String>()
        for (attempt in 1..5) {
            val gecko = geckoOnScreen()
            val view = players().getJSONObject("view")
            val scale = gecko.width() / view.getDouble("width")
            val r = css()
            fun x(c: Float) = (gecko.left + c * scale).toInt()
            fun y(c: Float) = (gecko.top + c * scale).toInt()
            device.click(x(r.left + across * r.width()), y(r.centerY()))
            Thread.sleep(700)
            // On a touch screen the button sits in the middle of what's on screen of the element.
            val w = view.getDouble("width").toFloat()
            val h = view.getDouble("height").toFloat()
            device.click(x((maxOf(r.left, 0f) + minOf(r.right, w)) / 2), y((maxOf(r.top, 0f) + minOf(r.bottom, h)) / 2))
            if (runCatching { waitUntil(15) { model.rows.value.isNotEmpty() } }.isSuccess) return
            tries += "try $attempt: $r at ×$scale in $gecko"
            // A download that came late is the one asked for: no second tap, which would add another.
            Thread.sleep(2000)
            if (model.rows.value.isNotEmpty()) return
        }
        throw AssertionError("the helper's button gave the app nothing: $tries")
    }

    /** The one download, once finished: its file whole. */
    private fun theDownload(seconds: Long = 120): File {
        finished(1, seconds)
        val row = model.rows.value.single()
        val file = File(row.path!!)
        assertEquals("${row.name} (${row.url}) is whole", row.size, file.length().toULong())
        return file
    }

    private fun sha256(f: File) = java.security.MessageDigest.getInstance("SHA-256").digest(f.readBytes()).joinToString("") { "%02x".format(it) }

    /** MDN's CC0 flower clip (interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4). */
    private val flowerSize = 1_128_375L

    /** Waits until helper.html's video has its picture (a page out of reach of hdm-player: a few seconds). */
    private fun openHelper(layout: String) {
        browse()
        open("$L/browse/helper.html?$layout")
        Thread.sleep(4000)
    }

    /**
     * bugs.md 2026-12-02 (Herbert's phone): the helper's button on a video, end to end on a real page over HTTPS
     * (MDN's video example): tapped, it downloads the video the page plays, whole.
     */
    @Test fun theHelpersButtonDownloadsARealPagesVideoWhole() {
        browse()
        open("https://interactive-examples.mdn.mozilla.net/pages/tabbed/video.html")
        // (Its video loads nothing before it's played on a phone: its place is what the tap needs.)
        waitUntil(60) { (players().optJSONArray("videos")?.optJSONObject(0)?.optJSONObject("rect")?.optDouble("bottom") ?: 0.0) > 50 }
        // Off the middle, where the page's own controls have their play button.
        tapTheHelper(0.2f) {
            val r = players().getJSONArray("videos").getJSONObject(0).getJSONObject("rect")
            android.graphics.RectF(r.getDouble("left").toFloat(), r.getDouble("top").toFloat(), r.getDouble("right").toFloat(), r.getDouble("bottom").toFloat())
        }
        val file = theDownload()
        assertTrue("${file.name} is the flower clip", file.name.startsWith("flower.") && file.length() > 100_000)
    }

    /**
     * android-bugs.md: the page's button on a paused Instagram feed video downloaded its cover picture. A picture laid
     * over most of the paused video stands for it: the MP4 is taken, not the picture.
     */
    @Test fun theHelperOnACoveredPausedVideoTakesTheVideoNotItsCover() {
        openHelper("cover")
        tapTheHelper(css = ::topOfPage)
        // The helper's add says so too (the bubble over the page).
        assertTrue("${model.addedBubble.value}", model.addedBubble.value?.first?.startsWith("Downloading") == true)
        val file = theDownload()
        assertEquals("flower.mp4", file.name)
        assertEquals(flowerSize, file.length())
    }

    /**
     * android-bugs.md: videos playing on WhatsApp Web couldn't be downloaded. The page fetched an encrypted file and plays
     * its own decrypted copy from a blob: address: the page's copy is handed over and kept byte for byte.
     */
    @Test fun theHelperHandsOverAPagesOwnCopyWhole() {
        openHelper("blob")
        tapTheHelper(css = ::topOfPage)
        val file = theDownload()
        // tools/hd-mock/browse/clip.mp4, which the page decrypted.
        assertEquals("1132139a1c734008c954a8e3c571b2f8e9be6986c7d3162cb1cdf903d8db8af6", sha256(file))
    }

    /** android-bugs.md: embedded content — a video in a frame the page wrote itself (srcdoc). */
    @Test fun theHelperFindsAVideoInAFrameThePageWrote() {
        openHelper("srcdoc")
        tapTheHelper(css = ::topOfPage)
        assertEquals(flowerSize, theDownload().length())
    }

    /** android-bugs.md: embedded content — a video in an about:blank frame the page wrote into (document.write). */
    @Test fun theHelperFindsAVideoInABlankFrameThePageWroteInto() {
        openHelper("written")
        tapTheHelper(css = ::topOfPage)
        assertEquals(flowerSize, theDownload().length())
    }

    /**
     * android-bugs.md: embedded content — YouTube's embed on another site. A person starts its player with a tap on its
     * play button (youtube.js needs the player's own stream), then taps the helper off the player's middle.
     */
    @Test fun theHelperDownloadsAYouTubeEmbedOnAnotherSite() {
        openHelper("youtube")
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val playing = {
            val videos = players().optJSONArray("videos")
            videos != null && (0 until videos.length()).any { videos.getJSONObject(it).let { v -> !v.optBoolean("paused", true) && v.optDouble("time") > 1 } }
        }
        for (attempt in 1..3) {
            val gecko = geckoOnScreen()
            val r = topOfPage()
            val scale = gecko.width() / players().getJSONObject("view").getDouble("width")
            device.click((gecko.left + r.centerX() * scale).toInt(), (gecko.top + r.centerY() * scale).toInt())
            if (runCatching { waitUntil(30) { playing() } }.isSuccess) break
        }
        assertTrue("YouTube's embed plays", playing())
        // At the playing video's own place: its picture is letterboxed inside the frame, and the frame's top holds
        // YouTube's title bar, whose cover picture the helper offers there.
        tapTheHelper(0.2f) {
            val videos = players().getJSONArray("videos")
            val v = (0 until videos.length()).map { videos.getJSONObject(it) }.first { !it.optBoolean("paused", true) }.getJSONObject("rect")
            android.graphics.RectF(v.getDouble("left").toFloat(), v.getDouble("top").toFloat(), v.getDouble("right").toFloat(), v.getDouble("bottom").toFloat())
        }
        val file = theDownload(600)
        assertTrue("${file.name}: ${file.length()} bytes", file.name.endsWith(".mp4") && file.length() > 100_000)
    }

    /**
     * bugs.md 2026-12-03 (Herbert, Facebook's stories): no helper on a story's picture or video. Facebook makes them
     * ignore the pointer under a layer that takes the taps, so the point found neither; a picture or video whose box
     * holds the point is taken all the same.
     */
    @Test fun theHelperFindsAPictureThatIgnoresThePointer() {
        openHelper("inert-picture")
        tapTheHelper(css = ::topOfPage)
        val file = theDownload()
        assertEquals("grapefruit-slice-332-332.jpg", file.name)
    }

    @Test fun theHelperFindsAPlayingVideoThatIgnoresThePointer() {
        openHelper("inert-video")
        tapTheHelper(css = ::topOfPage)
        assertEquals(flowerSize, theDownload().length())
    }

    /** bugs.md 2026-12-03 (Herbert, WhatsApp's statuses): a picture the page shows from its own blob: comes whole. */
    @Test fun theHelperHandsOverAPicturesPageCopy() {
        openHelper("own-picture")
        tapTheHelper(css = ::topOfPage)
        val file = theDownload()
        assertTrue("${file.name}", file.name.endsWith(".jpg"))
        // MDN's grapefruit-slice-332-332.jpg.
        assertEquals(java.net.URL("https://interactive-examples.mdn.mozilla.net/media/cc0-images/grapefruit-slice-332-332.jpg").openStream().use { it.readBytes() }.size.toLong(), file.length())
    }

    /**
     * bugs.md 2026-12-03 (Herbert, WhatsApp's statuses): a video at its own site's address that only the page's service
     * worker answers (the network says 404) comes from the page's copy.
     */
    @Test fun theHelperHandsOverAVideoOnlyThePagesServiceWorkerServes() {
        openHelper("sw")
        Thread.sleep(4000)
        tapTheHelper(css = ::topOfPage)
        assertEquals(flowerSize, theDownload().length())
    }

    /**
     * enhancements.md 2026-12-03 (Herbert): a long press on the helper's button asks, in a small pop-up under it
     * (Cancel, Hide), and Hide takes the button off that video until the page loads again: tapped again, nothing.
     */
    @Test fun aLongPressOnTheHelperOffersToHideIt() {
        openHelper("cover")
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val gecko = geckoOnScreen()
        val view = players().getJSONObject("view")
        val scale = gecko.width() / view.getDouble("width")
        val r = topOfPage()
        val cx = r.centerX()
        val cy = r.centerY()
        fun at(x: Float, y: Float) = intArrayOf((gecko.left + x * scale).toInt(), (gecko.top + y * scale).toInt())
        val middle = at(cx, cy)
        device.click(middle[0], middle[1])
        Thread.sleep(700)
        // Held a second: the pop-up opens under the button (44 px), its Hide 72 px wide right of Cancel.
        device.swipe(middle[0], middle[1], middle[0], middle[1], 200)
        Thread.sleep(700)
        val hide = at(cx + 39, cy + 52)
        device.click(hide[0], hide[1])
        Thread.sleep(700)
        // The button is gone from this video: two taps (the second where it was) add nothing.
        device.click(middle[0], middle[1])
        Thread.sleep(700)
        device.click(middle[0], middle[1])
        Thread.sleep(8000)
        assertEquals("nothing downloaded", 0, model.rows.value.size)
    }

    /** android-bugs.md: embedded content — a video inside a web component's closed shadow root. */
    @Test fun theHelperFindsAVideoInAShadowRoot() {
        openHelper("shadow")
        tapTheHelper(css = ::topOfPage)
        assertEquals(flowerSize, theDownload().length())
    }

    /**
     * android-bugs.md: the page's button turned red on an Instagram reel. A reel playing from a MediaSource in a feed is
     * found through the manifest of the post the link beside it names (Cfeed001); the site's other posts lead nowhere.
     */
    @Test fun theHelperFindsAFeedsReelByTheLinkBesideIt() {
        browse()
        open("$L/browse/reels.html")
        waitUntil(60) { page.items.count { it.optString("kind") == "page-dash" } >= 4 }
        tapTheHelper(css = ::topOfPage)
        assertTrue(theDownload().length() > 50_000)
    }

    /**
     * android-bugs.md: the page's button still turned red on Instagram stories. A story is matched by the id in its
     * address (/stories/herb/31415926/), the only one of the site's posts that leads to a file.
     */
    @Test fun theHelperFindsAStoryByTheIdInItsAddress() {
        browse()
        open("$L/browse/stories/herb/31415926/")
        waitUntil(60) { page.items.count { it.optString("kind") == "page-dash" } >= 4 }
        tapTheHelper(css = ::topOfPage)
        assertTrue(theDownload().length() > 50_000)
    }

    /**
     * enhancements.md 2026-12-03 (WhatsApp Web turns phones away): ☰ ▸ Desktop site loads the page again as a computer's
     * browser at a computer's width, its check shows while it's on, and downloads go with that User-Agent; again, off.
     */
    @Test fun desktopSiteLoadsThePageAsAComputerAndBack() {
        browse()
        open("$L/browse/ua.html")
        waitUntil(30) { page.title == "phone narrow" }
        rule.onNodeWithContentDescription("Main Menu", substring = true).performClick()
        rule.onNodeWithText("Desktop site").performClick()
        waitUntil(30) { page.title == "computer wide" }
        assertTrue(page.desktop && !page.userAgent.contains("Mobile"))
        rule.onNodeWithContentDescription("Main Menu", substring = true).performClick()
        rule.onNode(hasText("Desktop site") and hasClickAction()).assertExists()
        rule.onNodeWithContentDescription("On").assertExists()
        rule.onNodeWithText("Desktop site").performClick()
        waitUntil(30) { page.title == "phone narrow" }
        assertTrue(!page.desktop && page.userAgent.contains("Mobile"))
    }

    /**
     * bugs.md 2026-12-03 (Herbert, hdm-signin): a Dailymotion video failed. Its master playlist
     * (cdndirector.dailymotion.com …m3u8?sec=…) answers anyone but its player 403, while its quality and sound playlists
     * don't: the extension reads it and hands its text to the app. A real video, played in the page, downloads whole
     * from Found on this page.
     */
    @Test fun aDailymotionVideoDownloadsWhole() {
        browse()
        open("https://www.dailymotion.com/video/xbvb2eu")
        // Dailymotion's cookie question (EU) holds its player back: answered as a person would, "Continue without
        // accepting".
        // (It may show late, after the page has loaded: looked for while the stream is awaited.)
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val streamed = setOf("stream", "dash", "page-dash")
        var asked = 0L
        runCatching {
            waitUntil(180) {
                device.findObject(androidx.test.uiautomator.By.text("Continue without accepting"))?.click()
                val tab = page.tabId
                if (tab != null && System.currentTimeMillis() - asked > 5000) {
                    asked = System.currentTimeMillis()
                    kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "hdm-play").put("tabId", tab).put("mute", true), 10) }
                }
                page.items.any { it.optString("kind") in streamed }
            }
        }.onFailure { throw AssertionError("no stream listed: ${page.items}", it) }
        val item = page.items.first { it.optString("kind") in streamed }
        android.util.Log.i("HDMTEST", "dailymotion item: $item")
        // bugs.md 2026-12-03 (Herbert): with a quality chosen, a while after the page loaded, Download was refused. The
        // master's token runs out: the copy the extension kept when it listed the video goes then. Two minutes, a
        // lower quality, as he did.
        Thread.sleep(120_000)
        foundSheet()
        rule.onNode(hasTestTag("Quality to download") and hasAnyAncestor(hasTestTag("played:${page.title}"))).performScrollTo().performClick()
        rule.onNode(hasText("480p", substring = true) and hasClickAction()).performClick()
        inCard(page.title, "Download").performScrollTo().performClick()
        runCatching { waitUntil(300) { model.rows.value.size == 1 && model.rows.value.single().status.let { it.isFinished || it is com.herbertcisneros.herbsdownloadmanager.core.DownloadStatus.Failed } } }
        val row = model.rows.value.singleOrNull()
        assertTrue("row: ${row?.status} ${row?.statusText} ${row?.url}; item $item", row != null && row.status.isFinished)
        val file = File(row!!.path!!)
        assertTrue("${file.name}: ${file.length()} bytes", file.length() > 1_000_000 && row.size == file.length().toULong())
        // An MP4 the picture and sound were joined into.
        assertTrue(file.inputStream().use { String(it.readNBytes(12), Charsets.ISO_8859_1) }.contains("ftyp"))
    }

    /**
     * A streaming site whose player is embedded from another domain (Herbert's example: animeav1.com's episodes play in
     * player.zilla-networks.com's frame). On a real site's own page: the University of Oregon's Vimeo guide, whose
     * videos play in Vimeo's player (player.vimeo.com) framed by the page. Vimeo's player plays from a JSON playlist of
     * its own, so nothing was listed; its settings name the video's HLS playlist, which is. Found on this page lists the
     * 3:24 video before it plays, and it downloads whole and plays: a picture and a sound track that both run 3:24.
     */
    @Test fun aStreamFromAPlayerEmbeddedFromAnotherDomainDownloadsWholeAndPlays() {
        browse()
        open("https://digital.uoregon.edu/drupal/videos/vimeo")
        // "Building an earthquake-resilient society in Cascadia and beyond", 204 s.
        runCatching { waitUntil(90) { page.items.any { it.optString("kind") == "stream" && it.optDouble("seconds") == 204.0 } } }
            .onFailure { throw AssertionError("not listed: ${page.items.map { "${it.optString("kind")} ${it.optDouble("seconds")} ${it.optString("url").take(60)}" }}", it) }
        foundSheet()
        rule.onNode(hasText("Download") and hasClickAction() and hasAnyAncestor(hasTestTag("played:${page.title}") and hasAnyDescendant(hasText("3:24", substring = true))))
            .performScrollTo().performClick()
        runCatching { waitUntil(300) { model.rows.value.size == 1 && model.rows.value.single().status.let { it.isFinished || it is com.herbertcisneros.herbsdownloadmanager.core.DownloadStatus.Failed } } }
        val row = model.rows.value.singleOrNull()
        assertTrue("row: ${row?.status} ${row?.statusText} ${row?.url}", row != null && row.status.isFinished)
        val file = File(row!!.path!!)
        assertTrue("${file.name}: ${file.length()} bytes", file.length() > 1_000_000 && row.size == file.length().toULong())
        // Plays: the phone's own media reader finds a picture and a sound, each the video's length.
        val reader = android.media.MediaExtractor().apply { setDataSource(file.path) }
        val tracks = (0 until reader.trackCount).map { reader.getTrackFormat(it) }
        reader.release()
        val seconds = { mime: String -> tracks.firstOrNull { it.getString(android.media.MediaFormat.KEY_MIME)!!.startsWith(mime) }?.getLong(android.media.MediaFormat.KEY_DURATION)?.div(1_000_000.0) }
        android.util.Log.i("HDMTEST", "embedded file ${file.path} ${file.length()} bytes: picture ${seconds("video/")} s, sound ${seconds("audio/")} s")
        assertTrue("tracks: $tracks", (seconds("video/") ?: 0.0) in 200.0..208.0 && (seconds("audio/") ?: 0.0) in 200.0..208.0)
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
