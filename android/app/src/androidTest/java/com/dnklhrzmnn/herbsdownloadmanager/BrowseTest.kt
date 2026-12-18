package com.dnklhrzmnn.herbsdownloadmanager

import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.test.espresso.Espresso
import androidx.test.platform.app.InstrumentationRegistry
import com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
import com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko
import com.dnklhrzmnn.herbsdownloadmanager.browser.Hidden
import com.dnklhrzmnn.herbsdownloadmanager.browser.Page
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Browse, the in-app browser (layout.md [41–45]): the address row, a page's download taken with its cookies and
 * address, Found on this page, the ad blocker and its switch per site, and each browser bug of android-bugs.md group 2
 * that applies to it. On real sites' own pages with their real files (2026-12-03: "use real sites and not
 * pseudo sites you serve"); hd-mock's pages (tools/hd-mock/browse) only where no public page shows the case without
 * signing in, each test saying why: a guard (the page's cookie, Referer or token), Instagram's, Facebook's and
 * WhatsApp's signed-in layouts. Needs the emulator's internet.
 */
class BrowseTest : Base() {
    companion object {
        /**
         * hd-mock's pages answer over plain http at 127.0.0.1: Gecko preferences for the tests only (Gecko.kt reads the
         * file in debug builds). www.example.net is the phone itself for ShotsTest's ad-blocker picture: uBlock Origin
         * hides no ad box on a bare address. One file for every class, since Gecko reads it once per test process.
         */
        @org.junit.BeforeClass @JvmStatic fun geckoPrefs() {
            val ctx = InstrumentationRegistry.getInstrumentation().targetContext
            File(ctx.filesDir, "geckoview-config.yaml").writeText(
                "prefs:\n  network.dns.localDomains: \"www.example.net\"\n  dom.security.https_first: false\n  dom.security.https_first_schemeless: false\n"
            )
        }
    }

    /**
     * No test runs for good: past [limitMinutes] it fails with where the test and the main thread were and what was on
     * screen. whatAPageFoundStaysWithItsTab once ran until mc-exec's hour and held the emulator, and the next run
     * couldn't start (bugs.d/fix-addon-takeover.md, 2026-12-07). Outermost (order -10), so Base's @Before and @After
     * count too.
     */
    @get:org.junit.Rule(order = -10) val limit = org.junit.rules.TestRule { base, description ->
        object : org.junit.runners.model.Statement() {
            override fun evaluate() {
                var failure: Throwable? = null
                val test = Thread({ try { base.evaluate() } catch (e: Throwable) { failure = e } }, "test ${description.methodName}")
                test.start()
                test.join(limitMinutes * 60_000)
                if (test.isAlive) {
                    val stuck = stacks(test, android.os.Looper.getMainLooper().thread)
                    val screen = screenText()
                    val why = "${description.methodName} still running after $limitMinutes min.\n$stuck\non screen: $screen"
                    test.interrupt()
                    test.join(30_000)
                    if (test.isAlive) {
                        // It ignored the interrupt (stuck on the main thread, or one that swallows it): the next tests
                        // would share the app with it, or wait on the same main thread, so the run ends here.
                        android.util.Log.e("HDMTEST", "$why\nIt didn't stop when interrupted: the run ends.")
                        android.os.Process.killProcess(android.os.Process.myPid())
                    }
                    throw AssertionError(why)
                }
                failure?.let { throw it }
            }
        }
    }

    private val limitMinutes = 10L

    private fun stacks(vararg threads: Thread) = threads.joinToString("\n") { t ->
        "${t.name} (${t.state}):\n" + t.stackTrace.take(40).joinToString("\n") { "  at $it" }
    }

    /** The texts and labels on screen (UiAutomator's dump), given up after 20 s: the app may be what hangs. */
    private fun screenText(): String {
        var text = "(no dump in 20 s)"
        val dump = Thread {
            text = runCatching {
                val out = java.io.ByteArrayOutputStream()
                androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation()).dumpWindowHierarchy(out)
                Regex("""(?:text|content-desc)="([^"]+)"""").findAll(out.toString()).map { it.groupValues[1] }.toList().toString()
            }.getOrElse { "(no dump: $it)" }
        }
        dump.start()
        dump.join(20_000)
        return text
    }

    override fun beforeLaunch() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            Browser.reset()
            // A YouTube page an earlier test left out of sight (it stays while its download runs).
            Hidden.pages.toList().forEach(Hidden::close)
        }
    }

    /** The page of the web tab in sight. */
    private val page: Page get() = Browser.shown!!
    private val ui get() = com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!

    private fun browse() {
        if (ui.screen !is com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Web) {
            // (A restored tab may be in sight: Browse is on Downloads.)
            if (ui.screen != com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Main) rule.runOnUiThread { ui.home() }
            rule.onNodeWithTag("browser-button").performClick()
        }
        runCatching { waitUntil(90) { Gecko.ready.value && Gecko.ubo.value != null && Browser.shown != null } }.onFailure {
            throw AssertionError("Browser didn't open: ready ${Gecko.ready.value}, uBlock Origin ${Gecko.ubo.value}, page ${Browser.shown}", it)
        }
        settleKeyboard()
    }

    /**
     * Browser raises no keyboard; one left up (a test's typing) goes, and the view is whole again before a page opens.
     * A page opened while the keyboard slid was laid out for the smaller view, part of it stayed black, and the tests'
     * taps landed on the wrong things (Dailymotion's cookie question took "Personalise" for "Continue without accepting").
     */
    private fun settleKeyboard() {
        Espresso.closeSoftKeyboard()
        waitUntil(10) { !keyboardShown() }
        Thread.sleep(700) // the view grown back to its whole height
    }

    /** Opens an address and waits until it has loaded (at `lands`: a site may send the page on to another address). */
    private fun open(url: String, lands: (String) -> Boolean = { it == url }) {
        rule.runOnUiThread { page.go(url) }
        runCatching { waitUntil(60) { lands(Browser.shown?.url.orEmpty()) && !(Browser.shown?.loading ?: true) } }
            .onFailure { throw AssertionError("$url didn't load: at ${Browser.shown?.url}, loading ${Browser.shown?.loading}, \"${Browser.shown?.title}\"", it) }
        // Drawn at the view's whole height before a test taps it.
        if (keyboardShown()) settleKeyboard() else Thread.sleep(700)
    }

    /**
     * A site's cookie question (in the EU) answered as a person would, with its least choice (`answer`, its button's
     * words), if it shows within `seconds`: it lies over the page and takes the taps meant for it. The button is found
     * in the page (android.js's hdm-probe `find`: Gecko doesn't always give a frame's or a web component's buttons to
     * Android's accessibility) and tapped where it is, with a real tap.
     */
    private fun answerCookies(answer: String, seconds: Long = 20) {
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val where = {
            val probe = kotlinx.coroutines.runBlocking {
                Gecko.ask(org.json.JSONObject().put("type", "hdm-probe").put("tabId", page.tabId).put("find", answer), 10)
            } as? org.json.JSONObject
            val frames = probe?.optJSONArray("frames")
            (0 until (frames?.length() ?: 0)).flatMap { i ->
                val found = frames!!.optJSONObject(i)?.optJSONArray("found") ?: org.json.JSONArray()
                (0 until found.length()).map { found.getJSONObject(it) }
            }.firstOrNull { it.optBoolean("placed") }?.let { rectOf(it.getJSONObject("rect")) }
        }
        val end = System.currentTimeMillis() + seconds * 1000
        var tapped = false
        while (System.currentTimeMillis() < end) {
            val r = where()
            if (r == null) {
                if (tapped) return
            } else {
                val gecko = geckoOnScreen()
                val scale = gecko.width() / players().getJSONObject("view").getDouble("width")
                device.click((gecko.left + r.centerX() * scale).toInt(), (gecko.top + r.centerY() * scale).toInt())
                tapped = true
            }
            Thread.sleep(1500)
        }
        if (tapped) throw AssertionError("\"$answer\" tapped, and the cookie question stayed")
    }

    private fun foundSheet() = rule.onNodeWithTag("found-button").performClick()

    /**
     * Opens Found on this page and waits until `ready` holds, tapping again (up to three times) if the sheet didn't
     * show it: a tab whose page came back (Page.revive) still lays out its page and bars, and a tap then missed.
     */
    private fun foundSheetUntil(ready: () -> Boolean) {
        for (round in 1..3) {
            if (round == 1) foundSheet() else runCatching { foundSheet() }
            if (runCatching { waitUntil(10) { ready() } }.isSuccess) return
        }
    }

    /**
     * Opens the Format picker of the card `card` matches, waiting for the card and trying again while the sheet settles.
     * Found in the unmerged tree: in a full run (#342, 2026-12-09) the merged tree once had no Format button under
     * "Me at the zoo" just after it was shown, while the unmerged tree had it.
     */
    private fun openFormats(card: androidx.compose.ui.test.SemanticsMatcher, what: String) {
        val button = hasTestTag("Format to download") and hasAnyAncestor(card)
        runCatching { waitUntil(30) { rule.onAllNodes(button, useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty() } }
            .onFailure { throw AssertionError("no format to pick for $what", it) }
        var last: Throwable? = null
        for (round in 1..5) {
            if (shown(hasTestTag("format:mp4"))) return // a slow picker opened by the last tap: tapping again would shut it
            runCatching { rule.onNode(button, useUnmergedTree = true).performScrollTo().performClick() }.onFailure { last = it }
            if (runCatching { waitUntil(3) { shown(hasTestTag("format:mp4")) } }.isSuccess) return
        }
        throw AssertionError("the Format picker for $what didn't open", last)
    }

    private fun inCard(label: String, text: String) =
        rule.onNode(hasText(text) and hasClickAction() and hasAnyAncestor(hasTestTag("played:$label")))

    private fun finished(n: Int, seconds: Long = 90) =
        waitUntil(seconds) { model.rows.value.size == n && model.rows.value.all { it.status.isFinished } }

    /**
     * As [finished], for a real site's file: past `seconds` it waits on while the rows' bytes still move (a slow link,
     * which once kept MDN's clip unfinished at 120 s on Linux's emulator, bugs.md 2026-12-10), up to `most` s, and gives
     * up at once when they have stood still for 30 s past `seconds`; given up, it says each row's state.
     */
    private fun finishedWhileMoving(n: Int, seconds: Long, most: Long) {
        val start = System.currentTimeMillis()
        var bytes = -1L
        var moved = start
        var stalled = false
        val rows = { model.rows.value.map { "${it.name} ${it.status} ${it.statusText} ${it.downloaded} of ${it.size}" } }
        runCatching {
            waitUntil(most) {
                val now = System.currentTimeMillis()
                val sum = model.rows.value.sumOf { it.downloaded.toLong() }
                if (sum != bytes) { bytes = sum; moved = now }
                val done = model.rows.value.size == n && model.rows.value.all { it.status.isFinished }
                stalled = !done && now - start > seconds * 1000 && now - moved > 30_000
                done || stalled
            }
        }.onFailure { throw AssertionError("not finished in $most s; rows: ${rows()}", it) }
        if (stalled) throw AssertionError("not finished in $seconds s and no byte for 30 s since; rows: ${rows()}")
        val took = (System.currentTimeMillis() - start) / 1000
        if (took > seconds) android.util.Log.w("HDMTEST", "finished only after $took s (still moving at $seconds s)")
    }

    /** hd-mock's page whose download, video and stream answer only its cookie and address (the guard tests). */
    private val pageUrl get() = "$L/browse/page.html"

    /** The University of Oregon's guide to Vimeo videos: three of Vimeo's players framed by the page (player.vimeo.com). */
    private val vimeoGuide = "https://digital.uoregon.edu/drupal/videos/vimeo"

    /** Wikimedia Commons' Example.jpg page: a real page that links its picture in several sizes. */
    private val commonsFile = "https://commons.wikimedia.org/wiki/File:Example.jpg"

    /**
     * kernel.org's Linux 1.0 folder, a real server's own list of some 50 real files (the GNU Hello list it replaced, on GNU's
     * FTP server, timed out over IPv4 from the test network on 2026-12-18).
     */
    private val kernelOne = "https://cdn.kernel.org/pub/linux/kernel/v1.0/"

    /** MDN's video example: its CC0 flower clip (interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4). */
    private val mdnVideo = "https://interactive-examples.mdn.mozilla.net/pages/tabbed/video.html"

    @Test fun theAddressRowOpensAPageAndBackReturnsToTheListKeepingIt() {
        model.places.addFavorite("https://releases.ubuntu.com/", "Ubuntu releases")
        browse()
        // No last page yet: Browser shows the blank page's Favorites, with no keyboard and the field not focused
        // (enhancements.md 2026-12-18): typing waits for a tap on the field.
        waitUntil(10) { shown(hasTestTag("tile:Ubuntu releases")) }
        Thread.sleep(3500) // past every round in which a ☰ New tab asks for the keyboard
        rule.onNodeWithTag("address").assertIsNotFocused()
        org.junit.Assert.assertFalse("Browser raised the keyboard", keyboardShown())
        rule.onNodeWithTag("address").performClick()
        waitUntil(10) { runCatching { rule.onNodeWithTag("address").assertIsFocused() }.isSuccess }
        runCatching { waitUntil(10) { keyboardShown() } }.onFailure { throw AssertionError("a tap on the field raised no keyboard", it) }
        rule.onNodeWithTag("address").performTextInput(vimeoGuide)
        rule.onNodeWithTag("address").performImeAction()
        waitUntil(60) { page.title.contains("Vimeo") }
        waitUntil(60) { !(Browser.shown?.loading ?: true) }
        // Out of editing the field shows the site (layout.md [63]).
        rule.onNodeWithTag("address").assertTextContains("digital.uoregon.edu")
        // TalkBack reads the site once: the visible host is drawn over the field, which holds the same text, so the drawn
        // copy stays out of the field's semantics (it read "digital.uoregon.edu digital.uoregon.edu", 2026-12-04).
        val address = rule.onNodeWithTag("address").fetchSemanticsNode().config
        val spoken = address.getOrElse(SemanticsProperties.Text) { emptyList() }.map { it.text } +
            listOfNotNull(address.getOrElseNullable(SemanticsProperties.EditableText) { null }?.text)
        assertEquals("the address field's text: $spoken", 1, spoken.count { it.contains("digital.uoregon.edu") })
        // A frame's address never takes the page's (Page.kt's onLocationChange guard). No test fails without that guard
        // now: GeckoView 161 reported no frame's address here, nor on hd-mock's page that once showed it (2026-12-03).
        Thread.sleep(5000)
        assertEquals(vimeoGuide, page.url)
        val couldGoBack = page.canBack
        Espresso.pressBack()
        try {
            waitFor("No downloads yet")
        } catch (failure: AssertionError) {
            val current = Browser.shown
            throw AssertionError(
                "Back did not show downloads. canBack before=$couldGoBack, after=${current?.canBack}, url=${current?.url}",
                failure,
            )
        }
        browse()
        waitUntil(30) { shown(hasTestTag("found-button")) }
        assertEquals("leaving the browser keeps the page", vimeoGuide, page.url)
    }

    /**
     * enhancements.md 2026-12-06: a link shared to Herb's DM opens its page in a new tab, in sight, not in New Download:
     * some links work only once a browser has opened them.
     */
    @Test fun aSharedLinkOpensItsPageInANewTab() {
        val before = ui.tabs.size
        val intent = android.content.Intent(ctx, ShareActivity::class.java).setAction(android.content.Intent.ACTION_SEND)
            .setType("text/plain").putExtra(android.content.Intent.EXTRA_TEXT, "Look at this: $vimeoGuide")
        androidx.test.core.app.ActivityScenario.launch<ShareActivity>(intent)
        runCatching { waitUntil(90) { Browser.shown?.url == vimeoGuide && !(Browser.shown?.loading ?: true) } }
            .onFailure { throw AssertionError("the shared page didn't open: at ${Browser.shown?.url}, screen ${ui.screen}, New Download ${ui.newDownload}", it) }
        assertEquals("one new tab", before + 1, ui.tabs.size)
        assertTrue("the new tab is in sight", ui.screen is com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Web)
        assertNull("no New Download", ui.newDownload)
        waitUntil(30) { shown(hasTestTag("found-button")) }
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
     * On hd-mock: the point is the guard (guarded.bin answers 401 without the page's cookie and address), and no public
     * page's download refuses a request without its cookie, so a real page passes with the cookies lost.
     */
    @Test fun aPagesDownloadOpensNewDownloadAndGoesWithItsCookiesThroughReloads() {
        browse()
        open(pageUrl)
        repeat(3) {
            rule.runOnUiThread { page.reload() }
            waitUntil { (Browser.shown?.loading ?: true) }
            // (Its looping video and frame don't always let the page say it finished: the reload is what counts.)
            runCatching { waitUntil(20) { !(Browser.shown?.loading ?: true) } }
        }
        rule.runOnUiThread { page.session.loadUri("$pageUrl#download") }
        waitFor("From 127.0.0.1, with its cookies", 60)
        // Checked with the page's cookies and address: guarded.bin answers 401 to anything else.
        waitFor("resumable", 60)
        rule.onNodeWithTag("name").assertTextContains("guarded.bin")
        rule.onNode(hasText("Download") and hasClickAction() and !hasText("New") and !hasText("64-bit")).inSight().performClick()
        finished(1)
        assertEquals(2L shl 20, File(dl, "guarded.bin").length())
    }

    /**
     * Found on this page lists the files a page links to, with the At least filter and the selection bar: kernel.org's
     * Linux 1.0 folder, a real server's own list of its files, two of them downloaded whole.
     */
    @Test fun foundOnThisPageListsARealPagesFilesAndDownloadsTheSelected() {
        browse()
        open(kernelOne)
        // The scan asks each linked file's server for its size (up to 120 s).
        runCatching { waitUntil(150) { page.files.any { it.name == "linux-1.0.tar.gz" } && page.files.any { it.name == "linux-1.0.patch.pl15.gz" } } }
            .onFailure { throw AssertionError("scanning ${page.scanning}, files ${page.files.map { it.name }}", it) }
        foundSheet()
        rule.onNodeWithTag("file:linux-1.0.tar.gz").performScrollTo()
        // Each file shows its type (enhancements.md 2026-12-03): GZ for a .tar.gz, and an archive's icon, no picture.
        rule.onNode(hasTestTag("file-type") and hasText("GZ") and hasAnyAncestor(hasTestTag("file:linux-1.0.tar.gz")), useUnmergedTree = true).assertExists()
        // (Its list is long: the picker at its top is scrolled back to.)
        rule.onNodeWithTag("Smallest file to show").performScrollTo().performClick()
        rule.onNodeWithText("10 MB").performClick()
        // Both are smaller: they leave the list (files of unknown size stay).
        waitUntil { !rule.exists("linux-1.0.patch.pl15.gz") && !rule.exists("linux-1.0.tar.gz") }
        rule.onNodeWithTag("Smallest file to show").performScrollTo().performClick()
        rule.onNodeWithText("any").performClick()
        rule.onNodeWithTag("file:linux-1.0.patch.pl15.gz").performScrollTo().performClick()
        rule.onNodeWithTag("file:linux-1.0.tar.gz").performScrollTo().performClick()
        waitFor("2 selected")
        rule.onNodeWithTag("download-selected").performClick()
        finished(2, 180)
        // Linux 1.0 and its last patch, real files on a real server.
        assertEquals(108_650L, sorted("Archives", "linux-1.0.patch.pl15.gz").length())
        assertEquals(1_259_161L, sorted("Archives", "linux-1.0.tar.gz").length())
    }

    /**
     * android-bugs.md: TikTok videos showed no picture or length in Found on this page — the clip answers only a request
     * with the page's cookie and address, so its picture and length show only when the preview asks as the page would.
     * On hd-mock: the point is the guard, and TikTok's own pages hold their videos back from a phone's browser signed
     * out (checked 2026-12-03: a profile shows "Get the full app experience" and no video), as no other public page we
     * found guards a video by the page's cookie.
     */
    @Test fun aGuardedVideosPictureAndLengthComeAsThePageAsks() {
        browse()
        open(pageUrl)
        runCatching { waitUntil(60) { page.items.any { it.optString("url").endsWith("/clip.mp4") } } }
            .onFailure { throw AssertionError("played: ${page.items.map { it.optString("url") }}", it) }
        foundSheet()
        waitFor("Played on this page")
        rule.onNode(hasTestTag("picture") and hasAnyAncestor(hasTestTag("played:clip.mp4"))).let { pic ->
            waitUntil(30) { runCatching { pic.assertExists() }.isSuccess }
        }
        rule.onNode(hasText("0:06", substring = true) and hasAnyAncestor(hasTestTag("played:clip.mp4"))).assertExists()
    }

    /**
     * android-bugs.md: embedded content — a video in another site's frame is listed, and goes with its frame's own
     * address as Referer (framed.mp4 answers nothing else).
     * On hd-mock: the point is the guard (a real frame's video, MDN's in whatAPageFoundStaysWithItsTab, downloads with
     * any Referer, so a wrong one passes there).
     */
    @Test fun aVideoInAnotherSitesFrameDownloadsWithTheFramesAddress() {
        browse()
        open(pageUrl)
        waitUntil(60) { page.items.any { it.optString("url").endsWith("/framed.mp4") } }
        foundSheet()
        inCard("framed.mp4", "Download").performScrollTo().performClick()
        // 2026-12-03: a tiny bubble says it was added, over the sheet too.
        // (After the app has checked the file with its server.)
        runCatching { waitUntil(30) { shown(hasText("Downloading “framed.mp4”", substring = true) and hasAnyAncestor(hasTestTag("added-bubble"))) } }
            .onFailure { throw AssertionError("no bubble over the sheet; the last one posted: ${model.addedBubble.value}", it) }
        finished(1)
        assertTrue(sorted("Videos", "framed.mp4").length() > 100_000)
    }

    /**
     * android-bugs.md: an embedded player's stream (/m3u8/<id>) failed with 403 — a playlist whose address has no
     * .m3u8 file is recognised, and the player's own headers (here its token) go with the playlist and every piece.
     * On hd-mock: the point is the guard (the player's own token header), which the site that showed the bug keeps
     * behind its sign-in and no public player we know asks for.
     */
    @Test fun aPlaylistNamedByAPathPartIsFoundAndGetsThePlayersHeaders() {
        browse()
        open("$L/browse/player.html")
        waitUntil(60) { page.items.any { it.optString("kind") == "stream" } }
        foundSheet()
        inCard("Embedded player", "Download").performClick()
        finished(1)
        assertTrue(sorted("Videos", "Embedded player.mp4").length() > 50_000)
    }

    /**
     * android-bugs.md: Instagram reels and stories — a feed's reel whose DASH manifest comes in a data reply (its <
     * escaped) is listed and downloaded, and stays listed while the tab stays on the site.
     * On hd-mock: Instagram's feed and stories show only signed in.
     */
    @Test fun aFeedsManifestIsListedKeptOnTheSiteAndDownloaded() {
        browse()
        open("$L/browse/feed.html")
        waitUntil(60) { page.items.any { it.optString("kind") == "page-dash" } }
        open("$L/browse/story.html")
        waitUntil(30) { page.items.any { it.optString("kind") == "page-dash" } }
        foundSheet()
        rule.onNode(hasText("Video with audio · 90p · 0:06", substring = true) and hasAnyAncestor(hasTestTag("played:Story"))).assertExists()
        inCard("Story", "Download").performClick()
        finished(1)
        assertTrue(sorted("Videos", "Story.mp4").length() > 50_000)
    }

    /** How many of the page's elements `sel` matches, and how many of them show (android.js's hdm-probe), all frames. */
    private fun boxes(sel: String): Pair<Int, Int> {
        val answer = kotlinx.coroutines.runBlocking {
            Gecko.ask(org.json.JSONObject().put("type", "hdm-probe").put("tabId", page.tabId).put("css", org.json.JSONArray().put(sel)), 10)
        } as? org.json.JSONObject ?: return 0 to 0
        val frames = answer.optJSONArray("frames") ?: return 0 to 0
        var n = 0
        var shown = 0
        for (i in 0 until frames.length()) {
            val c = frames.optJSONObject(i)?.optJSONArray("css")?.optJSONObject(0) ?: continue
            n += c.optInt("n")
            shown += c.optInt("shown")
        }
        return n to shown
    }

    /**
     * The ad blocker (layout.md [43]) on real sites: uBlock Origin blocks W3Schools' ad networks and hides its ad box
     * (#bottomads, EasyList's generic ###bottomads), and counts them; its switch lets that site's ads through,
     * remembered for that site only: Tutorialspoint keeps its ad box (.google-bottom-ads, EasyList's generic
     * ##.google-bottom-ads) hidden.
     */
    @Test fun theAdBlockerBlocksAndHidesAndItsSwitchIsPerSite() {
        browse()
        val w3 = "https://www.w3schools.com/html/"
        open(w3)
        runCatching { waitUntil(60) { page.blocked >= 1 && boxes("#bottomads").let { it.first >= 1 && it.second == 0 } } }
            .onFailure { throw AssertionError("blocked ${page.blocked}, #bottomads (matched, shown) ${boxes("#bottomads")}", it) }
        rule.onNodeWithTag("shield").performClick()
        waitFor("blocked on this page")
        rule.onNodeWithText("Block ads on www.w3schools.com").assertExists()
        rule.onNodeWithTag("block-ads").performClick()
        // The page loads again with its ads.
        runCatching { waitUntil(60) { boxes("#bottomads").second >= 1 } }
            .onFailure { throw AssertionError("#bottomads (matched, shown) ${boxes("#bottomads")}", it) }
        Espresso.pressBack()
        // Another site keeps its ads blocked; W3Schools stays as it was set.
        val other = "https://www.tutorialspoint.com/python/index.htm"
        open(other)
        runCatching { waitUntil(60) { boxes(".google-bottom-ads").let { it.first >= 1 && it.second == 0 } } }
            .onFailure { throw AssertionError(".google-bottom-ads (matched, shown) ${boxes(".google-bottom-ads")}", it) }
        relaunch()
        assertTrue(!Browser.blocksAds(ctx, w3) && Browser.blocksAds(ctx, other))
    }

    @Test fun aYouTubeShortIsFoundFromItsPlayerAndDownloadsWhole() {
        browse()
        // A Short Google's own Shorts guide for artists links to (the Shorts feed asks about cookies first in the EU).
        // YouTube's cookie question (EU) answered as before, "Reject all": in sight a person answers it in the page.
        kotlinx.coroutines.runBlocking { com.dnklhrzmnn.herbsdownloadmanager.browser.YouTube.consentAsked() }
        rule.runOnUiThread { page.go("https://m.youtube.com/shorts/urnPpXD8el0") }
        waitUntil(90) { Regex("/shorts/[\\w-]{11}").containsMatchIn(Browser.shown?.url.orEmpty()) }
        waitUntil(120) { page.items.any { it.optString("kind") == "youtube" && it.optLong("size") > 0 } }
        val title = page.items.first { it.optString("kind") == "youtube" }.optString("title")
        foundSheet()
        inCard(title, "Download").performClick()
        val file = theDownload(600)
        assertTrue("${file.name}: ${file.length()} bytes", file.length() > 100_000)
    }

    /**
     * enhancements.md 2026-12-04 ("same-quality as source transcoder to download video/audio sources as
     * .mp3"): a YouTube video and a YouTube Music song saved as MP3 from Found on this page. YouTube sends AAC-LC; the
     * page streams only the sound and the app converts it on the phone at LAME V0 (Part I §15): an MP3 the phone
     * plays, as long as the song, at the bitrate ffmpeg's own LAME V0 gives the same YouTube AAC (V0's bitrate follows
     * the sound, not the source's 128 kb/s; measured on the Mac, 2026-12-05: 97 kb/s for "Me at the zoo" (0:19), 244
     * kb/s for Kevin MacLeod's "Monkeys Spinning Monkeys" (CC BY 4.0, 2:05) on YouTube Music), but never below the
     * source's own 128 kb/s (enhancements.md 2026-12-06, "MP3 should keep the quality of the original source": LAME's
     * hard floor), so "Me at the zoo" gives 128. Needs the internet.
     */
    private data class Mp3Case(val row: Int, val url: String, val seconds: Double, val kbps: Double)

    @Test fun aYouTubeVideoAndAYouTubeMusicSongAreSavedAsMp3() {
        browse()
        kotlinx.coroutines.runBlocking { com.dnklhrzmnn.herbsdownloadmanager.browser.YouTube.consentAsked() }
        val seen = mutableSetOf<Any>()
        // (row, page, seconds, ffmpeg + LAME -q:a 0's kb/s on YouTube's own AAC of it)
        for ((n, url, seconds, reference) in listOf(Mp3Case(1, "https://m.youtube.com/watch?v=jNQXAC9IVRw", 19.0, 97.2),
                                                     Mp3Case(2, "https://music.youtube.com/watch?v=MdzF0rFOC9Y", 125.0, 244.0))) {
            rule.runOnUiThread { page.go(url) }
            // YouTube Music's own page once left the song for its home (music.youtube.com/) 0.6 s after it loaded, and
            // nothing was found (the phone, main at 78e89ec, 2026-12-12; not seen again in 15 more opens, bugs.md). The
            // song is opened again, as a person would, up to three times, and the log says so each time ("left the
            // song's page"); once was too few to count on, since nothing shows the page won't leave again.
            val id = url.substringAfter("v=")
            var there = false
            var reopened = 0
            waitUntil(180) {
                val at = Browser.shown?.url.orEmpty()
                if (id in at) there = true
                else if (there && reopened < 3) {
                    reopened++
                    there = false
                    android.util.Log.w("HDMTEST", "left the song's page: $url went to $at; opened again ($reopened)")
                    rule.runOnUiThread { page.go(url) }
                }
                page.items.any { it.optString("kind") == "youtube" && it.optLong("size") > 0 && it.optString("url").contains(id) }
            }
            val title = page.items.first { it.optString("kind") == "youtube" && it.optString("url").contains(url.substringAfter("v=")) }.optString("title")
            foundSheet()
            openFormats(hasTestTag("played:$title"), title)
            rule.onNodeWithTag("format:mp3").assertIsEnabled().performClick()
            inCard(title, "Download").performScrollTo().performClick()
            runCatching { finished(n, 600) }.getOrElse {
                throw AssertionError("rows: ${model.rows.value.map { "${it.name} ${it.status} ${it.statusText}" }}", it)
            }
            val file = savedFile(model.rows.value.first { it.id !in seen }.also { seen += it.id })
            assertTrue(file.name, file.name.endsWith(".mp3"))
            val head = file.inputStream().use { it.readNBytes(16) }
            val said = "${file.name}, ${file.length()} bytes, starts ${head.joinToString(" ") { "%02x".format(it) }}"
            assertTrue("an MP3 at its start: $said", head.copyOf(3).contentEquals("ID3".toByteArray()) || (head[0] == 0xFF.toByte() && (head[1].toInt() and 0xE0) == 0xE0))
            val tracks = tracksOf(file)
            val kbps = file.length() * 8 / tracks[0].second / 1000
            android.util.Log.i("HDMTEST", "mp3 ${file.name} ${file.length()} bytes, $tracks, ${kbps.toInt()} kb/s")
            assertTrue("$tracks", tracks.size == 1 && tracks[0].first == "audio/mpeg" && kotlin.math.abs(tracks[0].second - seconds) < 2.0)
            val expected = maxOf(reference, 128.0) // LAME V0, or the source's 128 kb/s when V0 would give less
            assertTrue("$kbps kb/s against $expected (LAME V0's $reference, the source's 128)", kbps >= 127.0 && kotlin.math.abs(kbps - expected) < expected * 0.1)
            assertTrue("no .m4a left", noneLeft { it.name.endsWith(".m4a") })
        }
    }

    /**
     * android-bugs.md: a pasted YouTube link listed the page's pictures — New Download lists the video (its title and
     * size) from its player, and downloads it. Needs the internet.
     */
    @Test fun aPastedYouTubeLinkListsTheVideoAndDownloadsIt() {
        rule.onNodeWithContentDescription("New download").performClick()
        rule.onNodeWithTag("link").performTextClearance()
        rule.onNodeWithTag("link").performTextInput("https://www.youtube.com/watch?v=jNQXAC9IVRw")
        waitFor("YouTube video ·", 120)
        rule.onNodeWithTag("name").assertTextContains("Me at the zoo", substring = true)
        rule.onNode(hasText("YouTube video ·", substring = true) and hasText("0:19", substring = true) and hasTestTag("size")).assertExists()
        rule.onNode(hasText("Download") and hasClickAction() and !hasText("New")).inSight().performClick()
        assertTrue(theDownload(300).length() > 100_000)
    }

    /**
     * bugs.md 2026-12-04 (my phone): YouTube Music didn't download. Its phone player is told to stream with plain
     * requests (`useServerDrivenAbr: false`), so youtube.js never saw a stream; youtube.js now turns the switch on. A
     * song played on music.youtube.com in Browse is listed and downloads from Found on this page. NCS's "Heroes Tonight"
     * (copyright free): YouTube Music refuses videos that aren't music. Needs the internet.
     */
    @Test fun aSongPlayedOnYouTubeMusicDownloads() {
        browse()
        kotlinx.coroutines.runBlocking { com.dnklhrzmnn.herbsdownloadmanager.browser.YouTube.consentAsked() }
        rule.runOnUiThread { page.go("https://music.youtube.com/watch?v=3nQNiWdeH2Q") }
        waitUntil(90) { Browser.shown?.url.orEmpty().contains("3nQNiWdeH2Q") && page.tabId != null }
        // A person taps Play; out of reach of a tap here, the app's own start does it.
        val started = kotlinx.coroutines.runBlocking { com.dnklhrzmnn.herbsdownloadmanager.browser.YouTube.startPlayer(page.tabId!!, mute = true, seconds = 60) }
        runCatching { waitUntil(120) { page.items.any { it.optString("kind") == "youtube" && it.optLong("size") > 0 } } }.onFailure {
            val said = kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "hdm-youtube").put("tabId", page.tabId!!), 10) }
            throw AssertionError("not listed (player started $started); items ${page.items.map { i -> i.optString("kind") + " " + i.optLong("size") }}, says $said", it)
        }
        val title = page.items.first { it.optString("kind") == "youtube" }.optString("title")
        foundSheet()
        inCard(title, "Download").performClick()
        val file = theDownload(600)
        assertTrue("${file.name}: ${file.length()} bytes", file.length() > 1_000_000)
    }

    /**
     * bugs.md 2026-12-02 (my phone): the helper's icon on a video showed a red "!". content.js asks the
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
        finishedWhileMoving(1, 120, 300)
        val row = model.rows.value.single()
        assertTrue("$label: ${row.size} bytes", row.size != null && row.size!! > 100_000uL)
        savedFile(row)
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
        var played: Any? = null
        runCatching {
            waitUntil(120) {
                val tab = page.tabId
                if (tab != null && System.currentTimeMillis() - asked > 5000) {
                    asked = System.currentTimeMillis()
                    played = kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "hdm-play").put("tabId", tab).put("mute", true), 10) }
                }
                page.items.any { it.optString("kind") in streamed }
            }
        }.onFailure {
            throw AssertionError("no stream listed: at ${page.url} (loading ${page.loading}, tab ${page.tabId}), items " +
                "${page.items.map { i -> "${i.optString("kind")} ${i.optString("url").take(60)}" }}, last play answer $played, " +
                "players ${players()}; on screen ${screenText()}", it)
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
        kotlinx.coroutines.runBlocking { com.dnklhrzmnn.herbsdownloadmanager.browser.YouTube.consentAsked() }
        rule.runOnUiThread { page.go("https://m.youtube.com/watch?v=aqz-KE-bpKQ") }
        waitUntil(120) { page.items.any { it.optString("kind") == "youtube" && (it.optJSONArray("qualities")?.length() ?: 0) > 1 } }
        val title = page.items.first { it.optString("kind") == "youtube" }.optString("title")
        foundSheet()
        // (The sheet draws its cards as it opens: waited for, not asked at once; it failed so once, 2026-12-03.)
        // (60 s: on the phone in a full run the sheet once hadn't drawn the card after 30 s, main at 98c354a, 2026-12-12.)
        waitUntil(60) { shown(hasTestTag("Quality to download") and hasAnyAncestor(hasTestTag("played:$title"))) }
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

    private fun rectOf(o: org.json.JSONObject) =
        android.graphics.RectF(o.getDouble("left").toFloat(), o.getDouble("top").toFloat(), o.getDouble("right").toFloat(), o.getDouble("bottom").toFloat())

    /**
     * The place in the page (CSS pixels) of the first video `which` picks: a video in a frame that can't see where it is
     * (another site's, a sandboxed one) is placed by its frame in the page, the first shown one `frame` picks.
     */
    private fun videoAt(frame: (org.json.JSONObject) -> Boolean = { true }, which: (org.json.JSONObject) -> Boolean = { true }): android.graphics.RectF? {
        val p = players()
        val videos = p.optJSONArray("videos") ?: return null
        val v = (0 until videos.length()).map { videos.getJSONObject(it) }.firstOrNull(which) ?: return null
        val r = rectOf(v.getJSONObject("rect"))
        if (v.optBoolean("placed", true)) return r
        val iframes = p.optJSONArray("iframes") ?: return null
        val f = (0 until iframes.length()).map { iframes.getJSONObject(it) }.firstOrNull { it.optBoolean("shown") && frame(it) } ?: return null
        val at = rectOf(f.getJSONObject("rect"))
        return android.graphics.RectF(r.left + at.left, r.top + at.top, r.right + at.left, r.bottom + at.top)
    }

    /** The place in the page (CSS pixels) of the first shown frame `frame` picks. */
    private fun frameAt(frame: (org.json.JSONObject) -> Boolean): android.graphics.RectF? {
        val iframes = players().optJSONArray("iframes") ?: return null
        return (0 until iframes.length()).map { iframes.getJSONObject(it) }.firstOrNull { it.optBoolean("shown") && frame(it) }?.let { rectOf(it.getJSONObject("rect")) }
    }

    /**
     * Scrolls the page as a finger does, slowly (no fling), until `css` (a place in the page, CSS pixels) is in sight
     * away from the view's edges (a real page's video is often far down it), or wholly in sight on a page a swipe
     * doesn't move (W3Schools' Tryit editor). The finger moves near the view's left edge, off the page's players.
     */
    private fun bringIntoView(css: () -> android.graphics.RectF?) {
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        var last: android.graphics.RectF? = null
        // Up to 30 swipes of 60% of the view: the Oregon guide's first Vimeo player is ~6,800 px down (12 weren't enough).
        for (round in 1..30) {
            val r = css()
            val view = players().optJSONObject("view")
            if (r == null || view == null) { Thread.sleep(1000); continue }
            val h = view.getDouble("height").toFloat()
            val fits = if (r.height() < 0.7f * h) r.top >= 0.12f * h && r.bottom <= 0.88f * h else r.top <= 0.15f * h && r.top >= -0.15f * h
            if (fits || (r == last && r.top >= 0 && r.bottom <= h)) return
            last = r
            val gecko = geckoOnScreen()
            val scale = gecko.width() / view.getDouble("width")
            // Down by how far its middle is from the view's (its top, for one taller than the view).
            val by = ((if (r.height() < 0.7f * h) r.centerY() - h / 2 else r.top - 0.05f * h) * scale).toInt().coerceIn(-gecko.height() * 6 / 10, gecko.height() * 6 / 10)
            val x = gecko.left + gecko.width() / 20
            device.swipe(x, gecko.centerY() + by / 2, x, gecko.centerY() - by / 2, 80)
            Thread.sleep(1500)
        }
        throw AssertionError("not brought into view: ${css()} in ${players().optJSONObject("view")}")
    }

    /** The top part of the page a test page's video fills (helper.html, reels.html, stories.html: 100% × 60vh). */
    private fun topOfPage(): android.graphics.RectF {
        val view = players().getJSONObject("view")
        return android.graphics.RectF(0f, 0f, view.getDouble("width").toFloat(), 0.6f * view.getDouble("height").toFloat())
    }

    /**
     * The middle of the helper's button over `r` (CSS pixels) in a page `w` × `h` wide, where content.js's `place()`
     * puts it on a touch screen: level with the middle of what's on screen of the element, its near edge 48 px right of
     * that middle (left when the right has no room, in the middle when neither has); the button is 44 px.
     */
    private fun helperAt(r: android.graphics.RectF, w: Float, h: Float): android.graphics.PointF {
        val size = 44f
        val beside = 48f
        val l = maxOf(r.left, 0f)
        val rr = minOf(r.right, w)
        val middle = (l + rr) / 2
        val left = when {
            middle + beside + size <= rr - 4 -> middle + beside
            middle - beside - size >= l + 4 -> middle - beside - size
            else -> middle - size / 2
        }
        return android.graphics.PointF(left + size / 2, (maxOf(r.top, 0f) + minOf(r.bottom, h)) / 2)
    }

    /** The helper's button in each frame that has one (hdm-probe's `helper`: its class first, "shown" while it shows). */
    private fun helperStates(): List<String> {
        val answer = kotlinx.coroutines.runBlocking {
            Gecko.ask(org.json.JSONObject().put("type", "hdm-probe").put("tabId", page.tabId), 10)
        } as? org.json.JSONObject
        val frames = answer?.optJSONArray("frames") ?: org.json.JSONArray()
        return (0 until frames.length()).mapNotNull { i -> frames.optJSONObject(i)?.optString("helper")?.takeIf { it.isNotEmpty() && it != "null" } }
    }

    /**
     * Taps `css` (a video's place in the page, CSS pixels) halfway down and `across` its width with a real tap, which Gecko turns into the
     * mouse move content.js shows its helper button at, then taps that button where content.js puts it on a touch
     * screen (right of the middle of what's on screen of the video, [helperAt]), which opens its pop-up, and taps its
     * first choice there (a picture's Download, a video's MP4 video: 2026-12-04), until the app has the
     * download (a tap made before the page's video was ready gets a red "!" and is tried again).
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
            val button = helperAt(r, view.getDouble("width").toFloat(), view.getDouble("height").toFloat())
            device.click(x(button.x), y(button.y))
            // The tap opens the pop-up; a video's formats come once background.js answers.
            val choice = runCatching { waitUntil(10) { askButtons().any { it.name == "get" || it.name == "mp4" } } }
                .map { askButtons().first { it.name == "get" || it.name == "mp4" }.name }.getOrNull()
            if (choice != null) tapAsk(choice) else Thread.sleep(1000)
            // The button's state right after the tap (busy, ok, bad and why), which it keeps only a few seconds.
            val after: List<String> = try {
                val answer = kotlinx.coroutines.runBlocking {
                    Gecko.ask(org.json.JSONObject().put("type", "hdm-probe").put("tabId", page.tabId)
                        .put("tap", org.json.JSONArray().put(button.x.toDouble()).put(button.y.toDouble())), 10)
                } as? org.json.JSONObject
                val frames = answer?.optJSONArray("frames") ?: org.json.JSONArray()
                (0 until frames.length()).mapNotNull { i ->
                    val f = frames.optJSONObject(i) ?: return@mapNotNull null
                    val h = f.optString("helper").takeIf { h -> h.isNotEmpty() && h != "null" } ?: return@mapNotNull null
                    "$h; under the tap ${f.opt("under")} in a frame at ${f.opt("corner")}"
                }
            } catch (e: Exception) { listOf("probe failed: $e") }
            if (runCatching { waitUntil(15) { model.rows.value.isNotEmpty() } }.isSuccess) return
            tries += "try $attempt: $r at ×$scale in $gecko, tapped ${x(button.x)},${y(button.y)}, chose $choice, then $after"
            // A download that came late is the one asked for: no second tap, which would add another.
            Thread.sleep(2000)
            if (model.rows.value.isNotEmpty()) return
        }
        val r = css()
    val view = players().getJSONObject("view")
    val probe = kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "hdm-probe").put("tabId", page.tabId)
        .put("fx", r.centerX() / view.getDouble("width")).put("fy", r.centerY() / view.getDouble("height")), 10) }
    throw AssertionError("the helper's button gave the app nothing: $tries; videos ${players()}; at the video's middle $probe")
    }

    /** The one download, once finished: its file whole, wherever Auto-categorize put it (`savedFile`). */
    private fun theDownload(seconds: Long = 120): File {
        finished(1, seconds)
        return savedFile(model.rows.value.single())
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
     * bugs.md 2026-12-02 (my phone): the helper's button on a video, end to end on a real page over HTTPS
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
     * On hd-mock (helper.html?cover, with MDN's real clip and picture): Instagram's feed shows only signed in, and no
     * public page we found lays a picture over a paused video (checked 2026-12-03: Pexels, Wikipedia, video.js, Plyr,
     * Vimeo, TED).
     */
    @Test fun theHelperOnACoveredPausedVideoTakesTheVideoNotItsCover() {
        openHelper("cover")
        tapTheHelper(css = ::topOfPage)
        // The helper's add says so too (the bubble over the page).
        // (Set just after the list is refreshed with the new row: waited for, not read at once.)
        runCatching { waitUntil(10) { model.addedBubble.value?.first?.startsWith("Downloading") == true } }
        assertTrue("${model.addedBubble.value}", model.addedBubble.value?.first?.startsWith("Downloading") == true)
        val file = theDownload()
        assertEquals("flower.mp4", file.name)
        assertEquals(flowerSize, file.length())
    }

    /**
     * bugs.md 2026-12-04 (my phone): on YouTube Music the helper saved a picture, not the song. The tap on a search
     * card's Play button lands on the card's picture, then the song's player opens over it, and the helper, tapped,
     * took the card's picture still under the player. What is under the button when it's tapped counts: the video.
     * On hd-mock (helper.html?opens-player): the same steps on a page of our own, with MDN's real clip and picture.
     */
    @Test fun theHelperTakesThePlayerATapOpenedOverAPicture() {
        openHelper("opens-player")
        tapTheHelper(css = ::topOfPage)
        val file = theDownload()
        assertEquals("flower.mp4", file.name)
        assertEquals(flowerSize, file.length())
    }

    /**
     * android-bugs.md: videos playing on WhatsApp Web couldn't be downloaded. The page fetched an encrypted file and plays
     * its own decrypted copy from a blob: address: the page's copy is handed over and kept byte for byte.
     * On hd-mock (helper.html?blob): WhatsApp's encrypted files show only signed in.
     */
    @Test fun theHelperHandsOverAPagesOwnCopyWhole() {
        openHelper("blob")
        tapTheHelper(css = ::topOfPage)
        val file = theDownload()
        // tools/hd-mock/browse/clip.mp4, which the page decrypted.
        assertEquals("1132139a1c734008c954a8e3c571b2f8e9be6986c7d3162cb1cdf903d8db8af6", sha256(file))
    }

    /**
     * android-bugs.md: embedded content — a video in a frame the page wrote itself (srcdoc). Svelte's own "Media
     * elements" example plays Blender Studio's Caminandes: Llamigos (CC-BY) in its result frame, a sandboxed srcdoc one.
     */
    @Test fun theHelperFindsAVideoInAFrameThePageWrote() {
        browse()
        open("https://svelte.dev/playground/media-elements")
        val video = { videoAt({ it.optBoolean("srcdoc") }) { it.optString("src").contains("caminandes") } }
        runCatching { waitUntil(90) { video() != null } }.onFailure { throw AssertionError("no video placed: ${players()}", it) }
        bringIntoView(video)
        tapTheHelper(0.3f) { video()!! }
        val file = theDownload(300)
        assertEquals("caminandes-llamigos.mp4", file.name)
        assertEquals(13_230_908L, file.length())
    }

    /**
     * android-bugs.md: embedded content — a video in an about:blank frame the page wrote into (document.write).
     * W3Schools' Tryit editor writes its example's result so (document.open and write), here its video example.
     */
    @Test fun theHelperFindsAVideoInABlankFrameThePageWroteInto() {
        browse()
        open("https://www.w3schools.com/html/tryit.asp?filename=tryhtml5_video")
        answerCookies("Decline")
        val video = { videoAt { it.optString("src").contains("mov_bbb") } }
        runCatching { waitUntil(90) { video() != null } }.onFailure { throw AssertionError("no video: ${players()}", it) }
        bringIntoView(video)
        // Off the middle, where its controls have their play button.
        tapTheHelper(0.2f) { video()!! }
        val file = theDownload()
        assertEquals("mov_bbb.mp4", file.name)
        assertEquals(788_493L, file.length())
    }

    /**
     * android-bugs.md: embedded content — YouTube's embed on another site: the University of Oregon's guide to YouTube
     * videos, far down its page. A person scrolls to it, starts its player with a tap on its play button (youtube.js
     * needs the player's own stream), then taps the helper off the player's middle.
     */
    @Test fun theHelperDownloadsAYouTubeEmbedOnAnotherSite() {
        browse()
        open("https://digital.uoregon.edu/drupal/videos/youtube")
        val embed = { f: org.json.JSONObject -> f.optString("src").contains("youtube.com/embed/") }
        runCatching { waitUntil(60) { frameAt(embed) != null } }.onFailure { throw AssertionError("no embed: ${players()}", it) }
        bringIntoView { frameAt(embed) }
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val playing = {
            val videos = players().optJSONArray("videos")
            videos != null && (0 until videos.length()).any { videos.getJSONObject(it).let { v -> !v.optBoolean("paused", true) && v.optDouble("time") > 1 } }
        }
        for (attempt in 1..3) {
            val gecko = geckoOnScreen()
            val r = frameAt(embed)!!
            val scale = gecko.width() / players().getJSONObject("view").getDouble("width")
            device.click((gecko.left + r.centerX() * scale).toInt(), (gecko.top + r.centerY() * scale).toInt())
            if (runCatching { waitUntil(30) { playing() } }.isSuccess) break
        }
        assertTrue("YouTube's embed plays: ${players()}", playing())
        // At the playing video's own place: its picture is letterboxed inside the frame, and the frame's top holds
        // YouTube's title bar, whose cover picture the helper offers there.
        tapTheHelper(0.2f) { videoAt(embed) { !it.optBoolean("paused", true) }!! }
        val file = theDownload(600)
        assertTrue("${file.name}: ${file.length()} bytes", file.name.endsWith(".mp4") && file.length() > 100_000)
    }

    /**
     * bugs.md 2026-12-03 (Facebook's stories): no helper on a story's picture or video. Facebook makes them
     * ignore the pointer under a layer that takes the taps, so the point found neither; a picture or video whose box
     * holds the point is taken all the same.
     * On hd-mock (helper.html?inert-picture, ?inert-video, with MDN's real clip and picture): Facebook's stories show
     * only signed in, and the public pages we found with such pictures move them as the page scrolls or slides
     * (checked 2026-12-03: Spotify's and Webflow's front pages), which a tap can't hold on to.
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

    /**
     * bugs.md 2026-12-03 (WhatsApp's statuses): a picture the page shows from its own blob: comes whole.
     * On hd-mock (helper.html?own-picture, MDN's real picture): WhatsApp's statuses show only signed in.
     */
    @Test fun theHelperHandsOverAPicturesPageCopy() {
        openHelper("own-picture")
        tapTheHelper(css = ::topOfPage)
        val file = theDownload()
        assertTrue("${file.name}", file.name.endsWith(".jpg"))
        // MDN's grapefruit-slice-332-332.jpg.
        assertEquals(java.net.URL("https://interactive-examples.mdn.mozilla.net/media/cc0-images/grapefruit-slice-332-332.jpg").openStream().use { it.readBytes() }.size.toLong(), file.length())
    }

    /**
     * bugs.md 2026-12-03 (WhatsApp's statuses): a video at its own site's address that only the page's service
     * worker answers (the network says 404) comes from the page's copy.
     * On hd-mock (helper.html?sw, MDN's real clip): WhatsApp's statuses show only signed in.
     */
    @Test fun theHelperHandsOverAVideoOnlyThePagesServiceWorkerServes() {
        openHelper("sw")
        Thread.sleep(4000)
        tapTheHelper(css = ::topOfPage)
        assertEquals(flowerSize, theDownload().length())
    }

    /**
     * enhancements.md 2026-12-04: a tap on the helper's button opens its pop-up (formats, Cancel, Hide)
     * and downloads nothing by itself; Hide takes the button off that video until the page loads again: tapped
     * again, nothing.
     */
    @Test fun aTapOnTheHelperOffersToHideIt() {
        browse()
        open(mdnVideo)
        val video = { videoAt() }
        waitUntil(60) { (video()?.bottom ?: 0f) > 50 }
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val gecko = geckoOnScreen()
        val view = players().getJSONObject("view")
        val scale = gecko.width() / view.getDouble("width")
        val r = video()!!
        fun at(x: Float, y: Float) = intArrayOf((gecko.left + x * scale).toInt(), (gecko.top + y * scale).toInt())
        val b = helperAt(r, view.getDouble("width").toFloat(), view.getDouble("height").toFloat())
        val button = at(b.x, b.y)
        // A tap off the middle (the page's own play button is there) shows the button.
        val side = at(r.left + 0.2f * r.width(), r.centerY())
        device.click(side[0], side[1])
        Thread.sleep(700)
        assertTrue("the button shows: ${helperStates()}", helperStates().any { it.startsWith("shown") })
        // Tapped: the pop-up opens by the button, and nothing is downloaded yet (2026-12-04: the menu is what a
        // tap opens). MDN's clip is one whole file: it offers MP4 and dims MP3, which, tapped, says why and adds
        // nothing.
        device.click(button[0], button[1])
        Thread.sleep(700)
        assertTrue("the pop-up opens: ${helperStates()}", helperStates().any { it.contains("(ask open") })
        runCatching { waitUntil(10) { askButtons().any { it.name == "mp3" } } }.onFailure { throw AssertionError("no formats: ${askButtons()}", it) }
        assertEquals(mapOf("mp4" to false, "mp3" to true),
                     askButtons().filter { it.name.length == 3 }.associate { it.name to it.dimmed })
        // MDN's output frame is too small for the pop-up above, below or beside the button: the pop-up goes against
        // its far side and the button moves beside it (the button was hidden under it, 2026-12-04).
        assertTrue("the pop-up covers the helper's button: ${askButtons()} ${helperStates()}", !askCoversTheHelper())
        picture("helper-formats-whole")
        tapAsk("mp3")
        runCatching { waitUntil(10) { askWhy().contains("whole file") } }.onFailure { throw AssertionError("no reason: '${askWhy()}'", it) }
        assertEquals("a dimmed format adds nothing", 0, model.rows.value.size)
        tapAsk("drop")
        Thread.sleep(700)
        // The button is gone from this video: a tap that would show it, then one where it was, add nothing.
        device.click(side[0], side[1])
        Thread.sleep(700)
        assertTrue("the button stays hidden: ${helperStates()}", helperStates().none { it.startsWith("shown") })
        device.click(button[0], button[1])
        Thread.sleep(8000)
        assertEquals("nothing downloaded", 0, model.rows.value.size)
    }

    /** A button of the helper's open pop-up: its name (keep, drop, or a format), place (CSS px) and look. */
    private data class AskButton(val name: String, val rect: android.graphics.RectF, val dimmed: Boolean, val text: String = "")

    /**
     * The helper's pop-up, as hdm-probe reads it in whichever frame has it open, and where that frame is in
     * the page: a frame from another site (Vimeo's player) can't see where it is, so its place is its iframe's.
     */
    private fun askProbe(): Pair<org.json.JSONObject, android.graphics.PointF>? = askProbeFramed()?.let { (ask, at, _) -> ask to at }

    /**
     * The helper's open pop-up, what to add to its places to have the page's, and its frame's place in the page (its
     * iframe's rect, or the frame's own corner and size when it can tell, its places then already the page's).
     */
    private fun askProbeFramed(): Triple<org.json.JSONObject, android.graphics.PointF, android.graphics.RectF>? {
        val answer = kotlinx.coroutines.runBlocking {
            Gecko.ask(org.json.JSONObject().put("type", "hdm-probe").put("tabId", page.tabId), 10)
        } as? org.json.JSONObject
        val frames = answer?.optJSONArray("frames") ?: return null
        val frame = (0 until frames.length()).mapNotNull { frames.optJSONObject(it) }.firstOrNull { it.optJSONObject("ask") != null } ?: return null
        val ask = frame.getJSONObject("ask")
        frame.optJSONArray("corner")?.let { c ->
            // Its buttons' places are already the page's.
            return Triple(ask, android.graphics.PointF(0f, 0f), android.graphics.RectF(c.getInt(0).toFloat(), c.getInt(1).toFloat(), (c.getInt(0) + c.getInt(2)).toFloat(), (c.getInt(1) + c.getInt(3)).toFloat()))
        }
        val href = frame.optString("href")
        val iframes = players().optJSONArray("iframes") ?: org.json.JSONArray()
        val at = (0 until iframes.length()).map { iframes.getJSONObject(it) }
            .firstOrNull {
                // A frame the page wrote itself (srcdoc, about:blank) has no address of its own: its shown iframe without one.
                it.optBoolean("shown") && if (href.startsWith("about:")) it.optString("src").isEmpty()
                else it.optString("src").substringBefore("?").let { src -> src.isNotEmpty() && href.startsWith(src) }
            }
            ?.let { rectOf(it.getJSONObject("rect")) } ?: throw AssertionError("no iframe for the pop-up's frame $href in $iframes")
        return Triple(ask, android.graphics.PointF(at.left, at.top), at)
    }

    private fun askButtons(): List<AskButton> {
        val (ask, at) = askProbe() ?: return emptyList()
        val buttons = ask.optJSONArray("buttons") ?: return emptyList()
        return (0 until buttons.length()).map { buttons.getJSONObject(it) }.map {
            val r = rectOf(it.getJSONObject("rect"))
            AskButton(it.optString("name"), android.graphics.RectF(r.left + at.x, r.top + at.y, r.right + at.x, r.bottom + at.y), it.optBoolean("dimmed"), it.optString("text"))
        }
    }

    /**
     * With `shots` (light or dark) and `shotsDir` (a run of the format tests by hand, as shots.sh passes them), the
     * format tests picture their menus for the design check into Download/shotsDir; without them, nothing.
     */
    private val shotsMode = InstrumentationRegistry.getArguments().getString("shots")
    private fun shell(command: String) = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command).close()
    @org.junit.Before fun shotsMode() {
        if (shotsMode == null) return
        shell("cmd uimode night ${if (shotsMode == "dark") "yes" else "no"}")
        Thread.sleep(1500)
    }
    @org.junit.After fun lightAgain() {
        if (shotsMode != null) shell("cmd uimode night no")
    }
    private fun picture(name: String) {
        if (shotsMode == null) return
        rule.waitForIdle()
        Thread.sleep(700)
        val dir = File(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS),
            InstrumentationRegistry.getArguments().getString("shotsDir") ?: "hdm-shots").apply { mkdirs() }
        File(dir, "$name-$shotsMode.png").outputStream().use {
            InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot().compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it)
        }
    }

    private fun askWhy(): String = askProbe()?.first?.optString("why") ?: ""

    /** The pop-up's Quality list, as it reads, when it shows one (empty when it doesn't). */
    private fun askQualities(): List<String> {
        val list = askProbe()?.first?.optJSONArray("qualities") ?: return emptyList()
        return (0 until list.length()).map { list.getString(it) }
    }

    /** Whether any of the open pop-up's buttons overlaps the helper's own button, where it is now. */
    private fun askCoversTheHelper(): Boolean {
        val (ask, at) = askProbe() ?: throw AssertionError("no pop-up open")
        val h = rectOf(ask.getJSONObject("helper"))
        val helper = android.graphics.RectF(h.left + at.x, h.top + at.y, h.right + at.x, h.bottom + at.y)
        // The pop-up's box keeps a gap from it too (the Spanish one met it, 2026-12-05).
        val box = ask.optJSONObject("box")?.let { rectOf(it) }?.let { android.graphics.RectF(it.left + at.x, it.top + at.y, it.right + at.x, it.bottom + at.y) }
        val near = android.graphics.RectF(helper.left - 3, helper.top - 3, helper.right + 3, helper.bottom + 3)
        return askButtons().any { android.graphics.RectF.intersects(it.rect, helper) } || (box != null && android.graphics.RectF.intersects(box, near))
    }

    /** Taps the pop-up's button `name` with a real tap where it is on screen. */
    private fun tapAsk(name: String) {
        val b = askButtons().firstOrNull { it.name == name } ?: throw AssertionError("no $name in the pop-up: ${askButtons()}")
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val gecko = geckoOnScreen()
        val scale = gecko.width() / players().getJSONObject("view").getDouble("width")
        device.click((gecko.left + b.rect.centerX() * scale).toInt(), (gecko.top + b.rect.centerY() * scale).toInt())
        Thread.sleep(700)
    }

    /** What the phone's own media reader finds in `file`: each track's kind (video/, audio/) and length in seconds. */
    private fun tracksOf(file: File): List<Pair<String, Double>> {
        val reader = android.media.MediaExtractor().apply { setDataSource(file.path) }
        val tracks = (0 until reader.trackCount).map { reader.getTrackFormat(it) }
        reader.release()
        return tracks.map { it.getString(android.media.MediaFormat.KEY_MIME)!! to it.getLong(android.media.MediaFormat.KEY_DURATION) / 1_000_000.0 }
    }

    /** The Oregon guide's 3:24 Vimeo video (a stream with AAC sound), listed once its player was asked to play. */
    private fun vimeoStreamListed(beforeOpen: () -> Unit = {}) {
        browse()
        beforeOpen()
        open(vimeoGuide)
        runCatching { waitUntil(90) { page.items.any { it.optString("kind") == "stream" && it.optDouble("seconds") == 204.0 } } }
            .onFailure { throw AssertionError("not listed: at ${page.url} (loading ${page.loading}, tab ${page.tabId}), items " +
                "${page.items.map { "${it.optString("kind")} ${it.optDouble("seconds")} ${it.optString("url").take(60)}" }}, players ${players()}; on screen ${screenText()}", it) }
    }

    /**
     * bugs.md 2026-12-10: a found video's Format offers MP4 or MP3 only, as the extension's pop-up does on a
     * computer ("Simplify the extension download as MP4 and MP3 only", 2026-12-06). The Vimeo guide's stream: its sound
     * is AAC, and MP3 converts it (Part I §15), an .mp3 as long as the video, 3:24.
     */
    @Test fun foundOnThisPageSavesAStreamAsMp4OrItsSoundAsMp3() {
        vimeoStreamListed()
        foundSheet()
        val card = hasTestTag("played:${page.title}") and hasAnyDescendant(hasText("3:24", substring = true))
        runCatching { waitUntil(30) { shown(hasTestTag("Format to download") and hasAnyAncestor(card)) } }
            .onFailure { throw AssertionError("no format to pick", it) }
        if (shotsMode != null) {
            // For the pictures: every card's preview drawn (each is read from the stream, a few seconds), and the
            // Format picker's tooltip, shown by a long press; a tap elsewhere lets it go.
            runCatching { waitUntil(60) { rule.onAllNodes(hasTestTag("picture")).fetchSemanticsNodes().size >= page.items.count { it.optString("kind") == "stream" } } }
            rule.onNode(hasTestTag("Format to download") and hasAnyAncestor(card)).performScrollTo().performTouchInput { longClick() }
            Thread.sleep(500)
            picture("found-format-tip")
            rule.onNode(hasText("Found on this page", substring = true) and !hasTestTag("found-button")).performClick()
            runCatching { waitUntil(10) { !shown(hasText("An MP3 made from other audio", substring = true)) } }
                .onFailure { throw AssertionError("the tooltip stays", it) }
        }
        openFormats(card, page.title)
        rule.onNodeWithTag("format:mp4").assertIsEnabled()
        rule.onNodeWithTag("format:mp3").assertIsEnabled()
        for (gone in listOf("mkv", "aac")) rule.onAllNodesWithTag("format:$gone").assertCountEquals(0)
        picture("found-format-menu")
        rule.onNodeWithTag("format:mp3").performClick()
        // The sound alone needs no quality.
        rule.onAllNodes(hasTestTag("Quality to download") and hasAnyAncestor(card)).assertCountEquals(0)
        picture("found-format-mp3")
        rule.onNode(hasText("Download") and hasClickAction() and hasAnyAncestor(card)).performScrollTo().performClick()
        finished(1, 300)
        val sound = sorted("Music", File(model.rows.value.single().path!!).name)
        assertTrue(sound.name, sound.name.endsWith(".mp3"))
        val tracks = tracksOf(sound)
        assertTrue("$tracks", tracks.size == 1 && tracks[0].first == "audio/mpeg" && tracks[0].second in 200.0..208.0)
    }

    /**
     * enhancements.md 2026-12-04: the helper's pop-up on a streamed video offers its formats too, and its
     * qualities when it has more than one (Highest first): MP4 and MP3 only (bugs.md 2026-12-10). MP4 downloads it,
     * picture and sound. The Vimeo guide's video, in Vimeo's player framed by the page.
     */
    @Test fun theHelpersPopUpSavesAStreamAsMp4() {
        vimeoStreamListed()
        val vimeo = { v: org.json.JSONObject -> v.optString("frame").contains("player.vimeo.com") }
        val tries = openTheVimeoHelpersMenu()
        val formats = askButtons().filter { it.name.length == 3 }.associate { it.name to it.dimmed }
        assertEquals("$tries", mapOf("mp4" to false, "mp3" to false), formats)
        val qualities = askQualities()
        assertTrue("qualities: $qualities", qualities.isEmpty() || (qualities.size > 1 && qualities[0] == "Highest"))
        picture("helper-formats")
        tapAsk("mp4")
        val file = runCatching { theDownload(300) }.getOrElse {
            throw AssertionError("rows: ${model.rows.value.map { "${it.name} ${it.status} ${it.statusText} ${it.url.take(80)}" }}; button ${helperStates()}", it)
        }
        assertTrue(file.name, file.name.endsWith(".mp4"))
        val tracks = tracksOf(file)
        // Whole: video and sound as long as the player tapped (the page has several Vimeo guides, of 0:27 to 3:24).
        val videos = players().optJSONArray("videos")!!
        val seconds = (0 until videos.length()).map { videos.getJSONObject(it) }.first(vimeo).optDouble("seconds")
        val picture = tracks.firstOrNull { it.first.startsWith("video/") }
        val sound = tracks.firstOrNull { it.first.startsWith("audio/") }
        assertTrue("$tracks, the player $seconds s", picture != null && sound != null && seconds > 5 &&
            kotlin.math.abs(picture.second - seconds) < 1 && kotlin.math.abs(sound.second - seconds) < 1)
        // The check that Vimeo's menu stayed shut can see it: a long press on the player itself opens it.
        val gecko = geckoOnScreen()
        val r = videoAt({ it.optString("src").contains("player.vimeo.com") }, vimeo)!!
        val scale = gecko.width() / players().getJSONObject("view").getDouble("width")
        val x = (gecko.left + (r.left + 0.2f * r.width()) * scale).toInt()
        val y = (gecko.top + r.centerY() * scale).toInt()
        androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation()).swipe(x, y, x, y, 200)
        runCatching { waitUntil(10) { vimeoMenu().contains("keyboard shortcuts") } }.onFailure { throw AssertionError("Vimeo's menu unseen: '${vimeoMenu()}'", it) }
    }

    /** W3Schools' page on HTML video: its Big Buck Bunny clip, a whole MP4 file (H.264, two AAC tracks) in the page. */
    private val w3Video = "https://www.w3schools.com/html/html5_video.asp"
    private val w3Clip = { v: org.json.JSONObject -> v.optString("src").contains("mov_bbb.mp4") && v.optString("frame").isEmpty() }

    /** W3Schools' clip, listed once the page has fetched it (played, muted, if its page doesn't fetch it by itself). */
    private fun w3ClipListed() {
        browse()
        open(w3Video)
        answerCookies("Decline")
        val listed = { page.items.any { it.optString("url").endsWith("/mov_bbb.mp4") } }
        if (runCatching { waitUntil(20) { listed() } }.isFailure) {
            kotlinx.coroutines.runBlocking { Gecko.ask(org.json.JSONObject().put("type", "hdm-play").put("tabId", page.tabId).put("mute", true), 10) }
        }
        runCatching { waitUntil(60) { listed() } }
            .onFailure { throw AssertionError("not listed: ${page.items.map { "${it.optString("kind")} ${it.optString("url").take(80)}" }}", it) }
    }

    /**
     * enhancements.md 2026-12-04: a whole video file (progressive MP4, not a stream) can be saved as its
     * sound from Found on this page, as a stream can: downloaded, then its AAC sound taken out and converted to MP3
     * (Part I §15), the MP4 removed. MP4 and MP3 only (bugs.md 2026-12-10). W3Schools' Big Buck Bunny clip, 10 s.
     */
    @Test fun foundOnThisPageSavesAWholeMp4AsItsSoundInMp3() {
        w3ClipListed()
        foundSheet()
        val card = hasTestTag("played:mov_bbb.mp4")
        openFormats(card, "mov_bbb.mp4")
        for (gone in listOf("mkv", "aac")) rule.onAllNodesWithTag("format:$gone").assertCountEquals(0)
        rule.onNodeWithTag("format:mp3").assertIsEnabled().performClick()
        rule.onNode(hasText("Download") and hasClickAction() and hasAnyAncestor(card)).performScrollTo().performClick()
        val sound = theDownload(180)
        assertEquals("mov_bbb.mp3", sound.name)
        assertTrue("the MP4 it came as is gone", noneLeft { it.name == "mov_bbb.mp4" })
        val tracks = tracksOf(sound)
        assertTrue("$tracks", tracks.size == 1 && tracks[0].first == "audio/mpeg" && tracks[0].second in 9.5..10.5)
    }

    /**
     * enhancements.md 2026-12-04: the helper's pop-up on a whole MP4 file offers MP3 too; MP3 takes its
     * AAC sound out and converts it on the phone (Part I §15). W3Schools' clip, in the page itself.
     */
    @Test fun theHelpersPopUpSavesAWholeMp4AsItsSound() {
        browse()
        open(w3Video)
        answerCookies("Decline")
        val tries = openTheHelpersMenu { videoAt(which = w3Clip) }
        val formats = askButtons().filter { it.name.length == 3 }.associate { it.name to it.dimmed }
        assertEquals("$tries", mapOf("mp4" to false, "mp3" to false), formats)
        tapAsk("mp3")
        val file = runCatching { theDownload(180) }.getOrElse {
            throw AssertionError("rows: ${model.rows.value.map { "${it.name} ${it.status} ${it.statusText}" }}; button ${helperStates()}", it)
        }
        assertEquals("mov_bbb.mp3", file.name)
        assertTrue("the MP4 and .m4a are gone", !File(file.parentFile, "mov_bbb.mp4").exists() && !File(file.parentFile, "mov_bbb.m4a").exists())
        val tracks = tracksOf(file)
        assertTrue("$tracks", tracks.size == 1 && tracks[0].first == "audio/mpeg" && tracks[0].second in 9.5..10.5)
    }

    /**
     * Taps the helper's button on the Vimeo guide's framed player until its pop-up offers the formats (up to
     * four tries: the player's controls may take the first tap), and checks the pop-up lies clear of the button: the
     * frame is too short for it above or below, so it goes beside it (it was drawn over the button, 2026-12-04). Then,
     * a moment later, that Vimeo's own menu ("View keyboard shortcuts") didn't open behind it. Returns what
     * each failed try saw.
     */
    private fun openTheVimeoHelpersMenu(): String {
        val vimeo = { v: org.json.JSONObject -> v.optString("frame").contains("player.vimeo.com") }
        val video = { videoAt({ it.optString("src").contains("player.vimeo.com") }, vimeo) }
        // Played first, as a person does: Vimeo's player loads its video only when played (no source, 0 s, until then),
        // and the helper on it then sent 0 s, which matched no stream by length, so the guide's 0:27 background clip,
        // listed first, was saved instead (2026-12-07, Linux emulator).
        val seconds = { players().optJSONArray("videos")?.let { v -> (0 until v.length()).map { v.getJSONObject(it) }.firstOrNull(vimeo)?.optDouble("seconds") } ?: 0.0 }
        runCatching { waitUntil(60) { video() != null } }.onFailure { throw AssertionError("no video placed: ${players()}", it) }
        bringIntoView(video)
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        for (attempt in 1..3) {
            if (seconds() > 5) break
            val gecko = geckoOnScreen()
            val scale = gecko.width() / players().getJSONObject("view").getDouble("width")
            val r = video()!!
            device.click((gecko.left + r.centerX() * scale).toInt(), (gecko.top + r.centerY() * scale).toInt())
            runCatching { waitUntil(20) { seconds() > 5 } }
        }
        if (seconds() <= 5) throw AssertionError("the Vimeo player didn't play: ${players()}; on screen ${screenText()}")
        val tries = openTheHelpersMenu(video)
        Thread.sleep(1500)
        assertTrue("Vimeo's own menu opened too: ${vimeoMenu()}", vimeoMenu().isEmpty())
        return tries
    }

    /**
     * Taps the helper's button on the video at `video` (CSS pixels in the page) until its pop-up offers the
     * formats, up to four tries, and checks the pop-up lies clear of the button. Returns what each failed try saw.
     */
    private fun openTheHelpersMenu(video: () -> android.graphics.RectF?): String {
        runCatching { waitUntil(60) { video() != null } }.onFailure { throw AssertionError("no video placed: ${players()}", it) }
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        bringIntoView(video)
        var tries = ""
        var helper = android.graphics.PointF()
        for (attempt in 1..4) {
            val gecko = geckoOnScreen()
            val view = players().getJSONObject("view")
            val scale = gecko.width() / view.getDouble("width")
            val r = video()!!
            fun at(x: Float, y: Float) = intArrayOf((gecko.left + x * scale).toInt(), (gecko.top + y * scale).toInt())
            val side = at(r.left + 0.2f * r.width(), r.centerY())
            device.click(side[0], side[1])
            Thread.sleep(700)
            // Tapped only once the button shows: a tap on the bare player's middle may start or stop it.
            if (helperStates().none { it.startsWith("shown") }) {
                tries += "try $attempt: not shown ${helperStates()}; "
                continue
            }
            helper = helperAt(r, view.getDouble("width").toFloat(), view.getDouble("height").toFloat())
            val button = at(helper.x, helper.y)
            device.click(button[0], button[1])
            if (runCatching { waitUntil(10) { askButtons().any { it.name == "mp3" } } }.isSuccess) break
            tries += "try $attempt: ${helperStates()}; "
        }
        if (askButtons().none { it.name == "mp3" }) throw AssertionError("no formats in the helper's pop-up after 4 tries: $tries" +
            "pop-up ${askButtons().map { it.name }}, why \"${askWhy()}\", players ${players()}; on screen ${screenText()}")
        assertTrue("the pop-up covers the helper's button: ${askButtons()}", !askCoversTheHelper())
        assertCancelAndHideInSight()
        return tries
    }

    /**
     * Cancel and Hide lie inside the open pop-up's frame, Quality and a reason shown or not (they were cut off in
     * Vimeo's short framed player, 2026-12-05).
     */
    private fun assertCancelAndHideInSight() {
        val frame = askProbeFramed()?.third ?: throw AssertionError("no pop-up open")
        val out = askButtons().filter { (it.name == "keep" || it.name == "drop") && !(it.rect.top >= frame.top - 1 && it.rect.bottom <= frame.bottom + 1) }
        assertTrue("Cancel or Hide outside the frame $frame: $out", out.isEmpty() && askButtons().count { it.name == "keep" || it.name == "drop" } == 2)
    }

    /** The text of Vimeo's own long-press menu in its player's frame while it shows ("" when it doesn't). */
    private fun vimeoMenu(): String {
        val answer = kotlinx.coroutines.runBlocking {
            Gecko.ask(org.json.JSONObject().put("type", "hdm-probe").put("tabId", page.tabId), 10)
        } as? org.json.JSONObject ?: return ""
        val frames = answer.optJSONArray("frames") ?: return ""
        return (0 until frames.length()).mapNotNull { frames.optJSONObject(it) }
            .filter { it.optString("href").contains("player.vimeo.com") }
            .map { it.optString("menu").trim() }.filter { it.isNotEmpty() }.joinToString(" | ")
    }

    /**
     * The helper's pop-up speaks the app's language (2026-12-04: a phone in Spanish showed it in English):
     * with the app in Spanish, the Vimeo guide's pop-up reads "Descargar como", "Video MP4", "Cancelar". The extension
     * reads its words as the page loads, so the language is picked first. Pictured for the design check.
     */
    @Test fun theHelpersPopUpSpeaksTheAppsLanguage() {
        try {
            // Picked once Browse is open (its button is found by its English name), before the page loads.
            vimeoStreamListed { InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, "es") } }
            openTheVimeoHelpersMenu()
            val texts = askButtons().associate { it.name to (it.text) }
            assertEquals(mapOf("mp4" to "Video MP4", "mp3" to "Sonido MP3", "keep" to "Cancelar", "drop" to "Ocultar"), texts)
            picture("helper-formats-es")
            // Found on this page's Format picker in Spanish too: its tooltip, then its menu.
            if (shotsMode != null) {
                tapAsk("keep")
                rule.onNodeWithTag("found-button").performClick()
                runCatching { waitUntil(30) { shown(hasTestTag("Format to download")) } }.onFailure { throw AssertionError("no format to pick", it) }
                runCatching { waitUntil(60) { rule.onAllNodes(hasTestTag("picture")).fetchSemanticsNodes().size >= page.items.count { it.optString("kind") == "stream" } } }
                rule.onAllNodes(hasTestTag("Format to download")).onFirst().performScrollTo().performTouchInput { longClick() }
                Thread.sleep(500)
                picture("found-format-tip-es")
                rule.onNode(hasText("Encontrado en esta página", substring = true) and !hasTestTag("found-button")).performClick()
                runCatching { waitUntil(10) { !shown(hasText("Un MP3 hecho de otro sonido", substring = true)) } }.onFailure { throw AssertionError("the tooltip stays", it) }
                rule.onAllNodes(hasTestTag("Format to download")).onFirst().performClick()
                Thread.sleep(500)
                picture("found-format-menu-es")
            }
        } finally {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, null) }
        }
    }

    /**
     * android-bugs.md: embedded content — a video inside a web component's shadow root (where the point finds only the
     * component). Reddit's player keeps its video in its own: a post's video (r/aww, "Bunnies flop over when they feel
     * completely safe", 0:30) downloads whole and plays.
     */
    @Test fun theHelperFindsAVideoInAShadowRoot() {
        browse()
        open("https://www.reddit.com/r/aww/comments/exng3g/bunnies_flop_over_when_they_feel_completely_safe/") { it.contains("/comments/exng3g/") }
        answerCookies("Reject Optional Cookies")
        val video = { videoAt { it.optString("src").contains("redd.it") } }
        runCatching { waitUntil(90) { video() != null } }.onFailure { throw AssertionError("no video: ${players()}", it) }
        bringIntoView(video)
        tapTheHelper(0.2f) { video()!! }
        val file = theDownload(300)
        val reader = android.media.MediaExtractor().apply { setDataSource(file.path) }
        val tracks = (0 until reader.trackCount).map { reader.getTrackFormat(it) }
        reader.release()
        val picture = tracks.firstOrNull { it.getString(android.media.MediaFormat.KEY_MIME)!!.startsWith("video/") }
        assertTrue("${file.name} plays: $tracks", picture != null && picture.getLong(android.media.MediaFormat.KEY_DURATION) / 1_000_000.0 in 28.0..32.0)
    }

    /**
     * android-bugs.md: the page's button turned red on an Instagram reel. A reel playing from a MediaSource in a feed is
     * found through the manifest of the post the link beside it names (Cfeed001); the site's other posts lead nowhere.
     * On hd-mock: Instagram's feed shows only signed in.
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
     * On hd-mock: Instagram's stories show only signed in.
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
    /**
     * enhancements.md 2026-12-03: Found's items with "thumbnail and filetype". Wikimedia Commons' page of
     * Example.jpg: the scan lists the page's own pictures (its donate.png, donate.gif on 2026-12-03, not the linked
     * full-size picture). The first picture's row shows the picture, fetched as the page would, and its type.
     */
    @Test fun foundFilesShowTheirPictureAndType() {
        browse()
        open("https://commons.wikimedia.org/wiki/File:Example.jpg") { it.contains("commons") && it.contains("Example.jpg") }
        val isPicture = { n: String -> Regex("\\.(png|jpe?g|gif|webp)$", RegexOption.IGNORE_CASE).containsMatchIn(n) }
        runCatching { waitUntil(120) { page.files.any { isPicture(it.name) } } }
            .onFailure { throw AssertionError("scanning ${page.scanning}, files ${page.files.map { it.name }}", it) }
        val name = page.files.first { isPicture(it.name) }.name
        foundSheet()
        rule.onNodeWithTag("file:$name").performScrollTo()
        val type = name.substringAfterLast('.').uppercase()
        rule.onNode(hasTestTag("file-type") and hasText(type) and hasAnyAncestor(hasTestTag("file:$name")), useUnmergedTree = true).assertExists()
        val picture = hasTestTag("file-picture") and hasAnyAncestor(hasTestTag("file:$name"))
        runCatching { rule.waitUntil(30_000) { rule.onAllNodes(picture, useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty() } }
            .onFailure { throw AssertionError("no picture for $name: ${page.files.firstOrNull { it.name == name }}", it) }
    }

    /**
     * enhancements.md 2026-12-03: "a minimal or fullscreen mode on the browser mode to be able to access
     * webpage controls without having them obscured by HDM's own ui". ☰ ▸ Full Screen hides the address row, the button
     * row, Found on this page and Android's bars, and the page grows into their room; the small button brings them back,
     * and so does Back (without leaving the page).
     */
    @Test fun fullScreenGivesThePageTheWholeScreen() {
        browse()
        val url = "https://en.m.wikipedia.org/wiki/Web_browser"
        open(url) { it.contains("wikipedia.org/wiki/Web_browser") }
        val pageHeight = { rule.onNodeWithTag("page").fetchSemanticsNode().size.height }
        val before = pageHeight()
        val barsShown = {
            var shown = true
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                val activity = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
                    .getActivitiesInStage(androidx.test.runner.lifecycle.Stage.RESUMED).first()
                shown = androidx.core.view.ViewCompat.getRootWindowInsets(activity.window.decorView)
                    ?.isVisible(androidx.core.view.WindowInsetsCompat.Type.statusBars()) ?: true
            }
            shown
        }
        fun hidden() {
            rule.onNodeWithTag("address").assertDoesNotExist()
            rule.onNodeWithContentDescription("Main menu", substring = true).assertDoesNotExist()
            assertTrue(!shown(hasTestTag("found-button")))
            rule.onNodeWithTag("leave-full-screen").assertExists()
            waitUntil(10) { !barsShown() && pageHeight() > before }
        }
        fun shown() {
            rule.onNodeWithTag("address").assertExists()
            rule.onNodeWithTag("leave-full-screen").assertDoesNotExist()
            waitUntil(10) { barsShown() && pageHeight() == before }
        }
        tile("Full screen")
        hidden()
        // ⤡ has its tooltip on a long press, as every icon button (full-screen.svg); it goes by itself.
        rule.onNodeWithTag("leave-full-screen").performTouchInput { longClick() }
        val tip = "Show the address bar and the buttons again"
        waitUntil(10) { rule.exists(tip) }
        waitUntil(10) { !rule.exists(tip) }
        rule.onNodeWithTag("leave-full-screen").performClick()
        shown()
        tile("Full screen")
        hidden()
        // Espresso's Back waits 10 s for the app's window to have the focus; another window holding it is named.
        val focus = { deviceShell("dumpsys window").lines().firstOrNull { "mCurrentFocus" in it }?.trim() ?: "" }
        val focused = (1..100).any { focus().contains(ctx.packageName) || run { Thread.sleep(100); false } }
        assertTrue("another window has the focus: ${focus()}", focused)
        Espresso.pressBack()
        shown()
        assertTrue("Back left full screen, not the page: ${page.url}", page.url.contains("wikipedia.org/wiki/Web_browser"))
    }

    @Test fun desktopSiteLoadsThePageAsAComputerAndBack() {
        browse()
        // Wikipedia's mobile page, laid out at the phone's width.
        open("https://en.m.wikipedia.org/wiki/Web_browser") { it.contains("wikipedia.org/wiki/Web_browser") }
        // What the page sees: how wide it is, and which browser it was told it is.
        val sees = { players().optJSONObject("view") }
        val computer = { v: org.json.JSONObject? -> v != null && v.optDouble("width") >= 900 && !v.optString("ua").contains("Mobile") }
        val phone = { v: org.json.JSONObject? -> v != null && v.optDouble("width") < 900 && v.optString("ua").contains("Mobile") }
        runCatching { waitUntil(30) { phone(sees()) } }.onFailure { throw AssertionError("as a phone: ${sees()}", it) }
        tile("Desktop site")
        runCatching { waitUntil(60) { !page.loading && computer(sees()) } }.onFailure { throw AssertionError("as a computer: ${sees()}", it) }
        assertTrue(page.desktop && !page.userAgent.contains("Mobile"))
        rule.onNodeWithContentDescription("Main menu", substring = true).performClick()
        rule.onNode(hasTestTag("tile:Desktop site") and androidx.compose.ui.test.SemanticsMatcher.expectValue(
            androidx.compose.ui.semantics.SemanticsProperties.StateDescription, "On")).performClick()
        runCatching { waitUntil(60) { !page.loading && phone(sees()) } }.onFailure { throw AssertionError("as a phone again: ${sees()}", it) }
        assertTrue(!page.desktop && page.userAgent.contains("Mobile"))
    }

    /**
     * enhancements.md 2026-12-03: "I just don't want the app to use it's own password manager but the
     * system's". A real sign-in page (GitHub's): Gecko has no login store of the app's to fill from or save into, and
     * the page's user and password fields reach Android's autofill (the GeckoView's own delegate, which hands them to
     * the phone's password manager: Google, Bitwarden, Edge…).
     */
    @Test fun signInFieldsGoToThePhonesPasswordManagerNotTheApps() {
        browse()
        open("https://github.com/login") { it.startsWith("https://github.com/login") }
        assertTrue("the app keeps no login store", rule.runOnIdle { Gecko.runtime.autocompleteStorageDelegate == null })
        fun hints(n: org.mozilla.geckoview.Autofill.Node?): List<Int> = n?.let { listOf(it.hint) + it.children.flatMap { c -> hints(c) } }.orEmpty()
        val seen = { rule.runOnIdle { hints(page.session.autofillSession.root) } }
        val P = org.mozilla.geckoview.Autofill.Hint.PASSWORD
        val U = setOf(org.mozilla.geckoview.Autofill.Hint.USERNAME, org.mozilla.geckoview.Autofill.Hint.EMAIL_ADDRESS)
        runCatching { waitUntil(60) { seen().let { h -> P in h && h.any { it in U } } } }
            .onFailure { throw AssertionError("autofill fields: ${seen().map { org.mozilla.geckoview.Autofill.Hint.toString(it) }}", it) }
        assertTrue("the GeckoView hands the fields to Android's autofill", rule.runOnIdle { page.session.autofillDelegate != null })
    }

    /**
     * bugs.md 2026-12-03 (hdm-signin): a Dailymotion video failed. Its master playlist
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
                // Tapped where the page's accessibility places it (they were a status bar too high, bugs.md 2026-12-03).
                device.findObject(androidx.test.uiautomator.By.text("Continue without accepting"))?.let { button ->
                    val b = button.visibleBounds
                    device.click(b.centerX(), b.centerY())
                }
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
        // bugs.md 2026-12-03: with a quality chosen, a while after the page loaded, Download was refused. The
        // master's token runs out: the copy the extension kept when it listed the video goes then. Two minutes, a
        // lower quality, as I did.
        Thread.sleep(120_000)
        foundSheet()
        rule.onNode(hasTestTag("Quality to download") and hasAnyAncestor(hasTestTag("played:${page.title}"))).performScrollTo().performClick()
        rule.onNode(hasText("480p", substring = true) and hasClickAction()).performClick()
        inCard(page.title, "Download").performScrollTo().performClick()
        runCatching { waitUntil(300) { model.rows.value.size == 1 && model.rows.value.single().status.let { it.isFinished || it is com.dnklhrzmnn.herbsdownloadmanager.core.DownloadStatus.Failed } } }
        val row = model.rows.value.singleOrNull()
        assertTrue("row: ${row?.status} ${row?.statusText} ${row?.url}; item $item", row != null && row.status.isFinished)
        val file = savedFile(row!!)
        assertTrue("${file.name}: ${file.length()} bytes", file.length() > 1_000_000)
        // An MP4 the picture and sound were joined into.
        assertTrue(file.inputStream().use { String(it.readNBytes(12), Charsets.ISO_8859_1) }.contains("ftyp"))
    }

    /**
     * A streaming site whose player is embedded from another domain (my example: animeav1.com's episodes play in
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
            .onFailure { throw AssertionError("not listed: at ${page.url} (loading ${page.loading}, tab ${page.tabId}), items " +
                "${page.items.map { "${it.optString("kind")} ${it.optDouble("seconds")} ${it.optString("url").take(60)}" }}, players ${players()}; on screen ${screenText()}", it) }
        foundSheet()
        // Its card says it's a stream, with its qualities to pick from (once the core has read its playlist).
        val card = hasTestTag("played:${page.title}") and hasAnyDescendant(hasText("3:24", substring = true))
        rule.onNode(hasText("HLS") and hasAnyAncestor(card)).assertExists()
        runCatching { waitUntil(30) { shown(hasTestTag("Quality to download") and hasAnyAncestor(card)) } }
            .onFailure { throw AssertionError("no quality to pick", it) }
        rule.onNode(hasText("Download") and hasClickAction() and hasAnyAncestor(card)).performScrollTo().performClick()
        runCatching { waitUntil(300) { model.rows.value.size == 1 && model.rows.value.single().status.let { it.isFinished || it is com.dnklhrzmnn.herbsdownloadmanager.core.DownloadStatus.Failed } } }
        val row = model.rows.value.singleOrNull()
        assertTrue("row: ${row?.status} ${row?.statusText} ${row?.url}", row != null && row.status.isFinished)
        val file = savedFile(row!!)
        assertTrue("${file.name}: ${file.length()} bytes", file.length() > 1_000_000)
        // Plays: the phone's own media reader finds a picture and a sound, each the video's length.
        val reader = android.media.MediaExtractor().apply { setDataSource(file.path) }
        val tracks = (0 until reader.trackCount).map { reader.getTrackFormat(it) }
        reader.release()
        val seconds = { mime: String -> tracks.firstOrNull { it.getString(android.media.MediaFormat.KEY_MIME)!!.startsWith(mime) }?.getLong(android.media.MediaFormat.KEY_DURATION)?.div(1_000_000.0) }
        android.util.Log.i("HDMTEST", "embedded file ${file.path} ${file.length()} bytes: picture ${seconds("video/")} s, sound ${seconds("audio/")} s")
        assertTrue("tracks: $tracks", (seconds("video/") ?: 0.0) in 200.0..208.0 && (seconds("audio/") ?: 0.0) in 200.0..208.0)
    }


    /** The tab button: Tabs, every tab. */
    private fun tabs() = rule.onNodeWithTag("tabs-button").performClick()

    /** A hold on the tab button: Tabs in the other mode (your tabs ↔ incognito). */
    private fun holdTabs() {
        val was = ui.incognitoMode
        rule.onNodeWithTag("tabs-button").performTouchInput { longClick() }
        runCatching { waitUntil(10) { ui.showTabs && ui.tabsIncognito != was } }.onFailure {
            throw AssertionError("after the hold: showTabs ${ui.showTabs}, tabsIncognito ${ui.tabsIncognito} (was $was), " +
                                 "keyboard ${keyboardShown()}, tabs ${ui.tabs.map { t -> t.root }}", it)
        }
        rule.waitForIdle()
    }

    /** Taps the Undo of the note in sight. */
    private fun undo() = rule.onNode(hasText("Undo") and hasClickAction()).performClick()

    /** ☰ ▸ a tile of its grid. */
    private fun tile(name: String) {
        if (name == "Full screen") noFullScreenNotice()
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithTag("tile:$name").performClick()
    }

    /**
     * A hold on the tab button right after ☰ ▸ New Tab, before its field has the keyboard, switches Tabs' mode: the new
     * tab's field asks for the focus a few times until the keyboard shows, and a request during the hold took the
     * button row (it goes while typing) from under the finger, so the hold did nothing (2026-12-06). Once Tabs shows,
     * the field doesn't take it back.
     */
    @Test fun aHoldRightAfterANewTabIsntLostToItsField() {
        browse()
        open(kernelOne)
        tile("New tab")
        waitUntil { Browser.shown != null && Browser.shown?.url != kernelOne }
        assertFalse("the keyboard came before the hold: the case isn't tested", keyboardShown())
        holdTabs()
        assertTrue(ui.tabsIncognito)
        Thread.sleep(4000) // past the field's last request for the focus
        assertTrue("Tabs stays, in incognito", ui.showTabs && ui.tabsIncognito)
    }

    /**
     * Tabs (layout.md [54–57, 97–100]): ☰ ▸ New Tab opens a second page in a tab of its own; the tab button counts every
     * tab; Tabs switches between them, each keeping its page; ✕ closes one with Undo, which brings it back with its
     * page; Close All leaves Downloads, with Undo.
     */
    @Test fun tabsOpenSwitchAndCloseWithUndo() {
        browse()
        open(kernelOne)
        val first = page
        waitUntil(30) { first.title.isNotEmpty() }
        tile("New tab")
        waitUntil { Browser.shown != null && Browser.shown !== first }
        runCatching { waitUntil(10) { keyboardShown() } }.onFailure { throw AssertionError("☰ ▸ New Tab's field has no keyboard", it) }
        open(vimeoGuide)
        waitUntil(30) { page.title.contains("Vimeo") }
        rule.onNodeWithContentDescription("Tabs, 2 open").assertExists()
        tabs()
        rule.onNodeWithTag("tab:Downloads").assertDoesNotExist()
        rule.onNodeWithTag("tab:${first.title}").performClick()
        waitUntil { Browser.shown === first }
        assertEquals("each tab keeps its page", kernelOne, page.url)
        // ✕ on the other tab: closed, then back with its page through Undo.
        tabs()
        val playerTitle = ui.tabs.mapNotNull { t -> (t.root as? com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Web)?.let { Browser.pages[it.page] } }
            .first { it !== first }.title
        rule.onNodeWithContentDescription("Close tab $playerTitle").performClick()
        waitFor("Tab closed")
        assertEquals(2, ui.tabs.size)
        undo()
        waitUntil { ui.tabs.size == 3 }
        rule.onNodeWithTag("tab:$playerTitle").performClick()
        waitUntil(60) { Browser.shown != null && Browser.shown?.url == vimeoGuide && !(Browser.shown?.loading ?: true) }
        // Close all: every page closes (Downloads isn't a tab), with Undo.
        tabs()
        rule.onNodeWithContentDescription("Close all").performClick()
        waitFor("2 tabs closed")
        assertEquals(1, ui.tabs.size)
        rule.onNodeWithContentDescription("Tabs, 0 open").assertExists()
        undo()
        waitUntil { ui.tabs.size == 3 }
    }

    /**
     * A page opened in a new tab while the keyboard is up is painted whole once the keyboard goes down: the part the
     * keyboard covered stayed black (under the drop-down's choice box, prompts.png) while the page was drawn as a
     * SurfaceView, in two rounds of five; drawn as a TextureView it is painted whole.
     */
    @Test fun aPageOpenedWhileTheKeyboardIsUpIsPaintedWholeAfterIt() {
        browse()
        for (round in 1..3) {
            tile("New tab") // ☰ ▸ New tab raises the keyboard (Browser doesn't)
            waitUntil(10) { keyboardShown() }
            val opened = Browser.shown!!
            rule.runOnUiThread { opened.go(featuresUrl) }
            waitUntil(60) { opened.title == "Browser features" && !opened.loading }
            waitUntil(10) { !keyboardShown() }
            Thread.sleep(3000) // the view grown back and painted
            val v = geckoOnScreen()
            val shot = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
            val black = listOf(0.6, 0.75, 0.9).filter { f -> shot.getPixel(v.centerX(), v.top + (v.height() * f).toInt()) and 0xffffff == 0 }
            assertTrue("round $round: the page's lower part is black at $black of the view's height", black.isEmpty())
        }
    }

    /**
     * Reader View [70] leaves out a picture's caption with the picture: Wikipedia's article on Big Buck Bunny captions
     * its poster "Film poster", which stood alone under the title as the article's first line. Its strip has the Aa
     * pill, which opens the text settings with − and + (find-reader.png).
     */
    @Test fun readerViewLeavesOutTheCaptionsOfThePicturesItDrops() {
        browse()
        open("https://en.wikipedia.org/wiki/Big_Buck_Bunny") { it.contains("Big_Buck_Bunny") }
        waitUntil(30) { page.readable }
        // Its text size from 100% (the setting is kept for every reader page, across runs too).
        androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().targetContext
            .getSharedPreferences("hdm", android.content.Context.MODE_PRIVATE).edit().putInt("readerSize", 100).commit()
        rule.runOnUiThread { page.readerView(true) }
        waitUntil(30) { page.reader != null }
        val html = page.reader!!.html
        assertTrue("the article's text is there", html.contains("Blender", ignoreCase = true))
        // The words Reader View shows (a picture's alt text goes with its tag).
        val shown = Regex("<[^>]+>").replace(com.dnklhrzmnn.herbsdownloadmanager.ui.readableHtml(html), " ")
        assertFalse("no caption of a dropped picture: ${shown.substringBefore("Film poster").takeLast(300)}", shown.contains("Film poster"))
        // Nor the infobox's loose title and rows (find-reader.svg shows none).
        assertFalse("no infobox rows: ${shown.substringBefore("Running time").takeLast(300)}", shown.contains("Running time"))
        assertFalse(com.dnklhrzmnn.herbsdownloadmanager.ui.readableHtml("<figure><img src=a.png><figcaption>Film poster</figcaption></figure><p>Text</p>").contains("Film poster"))
        rule.onNodeWithTag("reader-strip").assertExists()
        rule.onNodeWithContentDescription("Text settings").performClick()
        waitFor("Reader view text")
        rule.onNodeWithContentDescription("Larger text").performClick()
        waitFor("110%")
        rule.onNodeWithContentDescription("Smaller text").performClick()
        waitFor("100%")
        // Each colour choice is filled with its reading colours and picks them (find-reader.svg, third).
        rule.onNodeWithTag("reader-colors:Sepia").performClick()
        waitUntil { androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().targetContext
            .getSharedPreferences("hdm", android.content.Context.MODE_PRIVATE).getString("readerColors", null) == "Sepia" }
        rule.onNodeWithTag("reader-colors:Light").performClick()
    }

    /**
     * An article laid out in a table that holds pictures, inside a wrapper whose class names captions (paulgraham.com's
     * desktop essays; phones get its table-free mobile page, so hd-mock's copy is the test) still opens in Reader View
     * with its text: only an infobox, or a caption itself, goes (the Reviewer, #118: dropping every table with a
     * picture left Reader View empty, and nothing happened).
     */
    @Test fun readerViewKeepsAnArticleLaidOutInATableWithPictures() {
        browse()
        open("$L/browse/table-article.html") { it.contains("table-article") }
        waitUntil(30) { page.readable }
        rule.runOnUiThread { page.readerView(true) }
        runCatching { waitUntil(30) { page.reader != null } }.onFailure { throw AssertionError("no Reader View for a table-laid article", it) }
        val shown = Regex("<[^>]+>").replace(com.dnklhrzmnn.herbsdownloadmanager.ui.readableHtml(page.reader!!.html), " ")
        assertTrue("the essay's text is there: ${shown.take(300)}", shown.contains("Part 1, on curiosity") && shown.contains("Part 12, on rest"))
    }

    /**
     * A short article written without paragraphs, inside wrappers whose classes only say it has captions, is kept
     * whole: only the captions themselves go (the Reviewer's low on #118: the wrapper passed for a small caption and
     * took the article with it).
     */
    @Test fun readerViewKeepsAShortArticleInAWrapperNamedForItsCaptions() {
        browse()
        open("$L/browse/captioned-article.html") { it.contains("captioned-article") }
        rule.runOnUiThread { page.readerView(true) }
        runCatching { waitUntil(30) { page.reader != null } }.onFailure { throw AssertionError("no Reader View for a short article", it) }
        val shown = Regex("<[^>]+>").replace(com.dnklhrzmnn.herbsdownloadmanager.ui.readableHtml(page.reader!!.html), " ")
        assertTrue("the article's text is there: ${shown.take(300)}", shown.contains("lighthouse keepers") && shown.contains("harbourmasters"))
        assertFalse("no caption of a dropped picture: ${shown.take(600)}", listOf("Lantern photograph", "Signal tower photograph", "Harbour engraving").any(shown::contains))
    }

    /** Back at a tab's first page shows the tab that opened it and closes this one [100]: a link that opens a new tab. */
    @Test fun aPagesNewWindowOpensATabAndBackReturnsToItsOpener() {
        browse()
        open(featuresUrl)
        val opener = page
        // A tap as a person makes it (a page may open a window only from one); again if the first didn't land (the
        // page still settling its layout).
        val opened = { Browser.shown != null && Browser.shown !== opener }
        for (round in 1..3) {
            val (x, y) = at(0.5f, 0.77f)
            androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation()).click(x, y)
            if (runCatching { waitUntil(10) { opened() } }.isSuccess) break
        }
        waitUntil(10) { opened() }
        waitUntil(60) { Browser.shown?.url == "$L/browse/player.html" }
        assertEquals(3, ui.tabs.size)
        Espresso.pressBack()
        waitUntil { Browser.shown === opener }
        assertEquals("the opened tab closed", 2, ui.tabs.size)
    }

    /**
     * What a page found stays with its tab (layout.md [64]): MDN's page on the video element plays its flower clip in a
     * frame of another site (mdnplay.dev, inside the page's web components), the University of Oregon's Vimeo guide
     * its streams in Vimeo's frames; switching back shows the first tab's list unchanged, and its video downloads whole.
     */
    @Test fun whatAPageFoundStaysWithItsTab() {
        browse()
        open("https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/video")
        val first = page
        val flower = { p: Page -> p.items.firstOrNull { it.optString("url").contains("/flower.") } }
        runCatching { waitUntil(60) { flower(first) != null } }.onFailure { throw AssertionError("played: ${first.items.map { it.optString("url") }}", it) }
        // (Its card's name, as the sheet labels it: the extension's name for it, else the end of its address. The page
        // lists flower.webm and flower.mp4, in either order: the one played is the one with a card.)
        val labels = { first.items.filter { it.optString("url").contains("/flower.") }
            .map { it.optString("name").ifEmpty { it.optString("url").substringBefore('?').substringAfterLast('/') } } }
        tile("New tab")
        waitUntil { Browser.shown != null && Browser.shown !== first }
        open(vimeoGuide)
        val second = page
        runCatching { waitUntil(90) { second.items.any { it.optString("kind") == "stream" } } }
            .onFailure { throw AssertionError("no stream listed: at ${second.url} (loading ${second.loading}, tab ${second.tabId}), items " +
                "${second.items.map { i -> "${i.optString("kind")} ${i.optString("url").take(60)}" }}; on screen ${screenText()}", it) }
        assertTrue("the Vimeo guide's tab lists only its own", flower(second) == null)
        foundSheet()
        runCatching { waitUntil(30) { shown(hasTestTag("played:${second.title}")) } }
            .onFailure { throw AssertionError("no card for ${second.title}; on screen ${screenText()}", it) }
        assertTrue(labels().none { rule.exists(it) })
        Espresso.pressBack()
        tabs()
        rule.onNodeWithTag("tab:${first.title}").performClick()
        waitUntil { Browser.shown === first }
        var label = ""
        val card = { labels().firstOrNull { shown(hasTestTag("played:$it")) }?.also { label = it } != null }
        foundSheetUntil(card)
        runCatching { waitUntil(10) { card() } }
            .onFailure {
                val state = kotlinx.coroutines.runBlocking {
                    Gecko.ask(org.json.JSONObject().put("type", "state").put("tabId", first.tabId ?: -1), 10)
                } as? org.json.JSONObject
                throw AssertionError("no card for ${labels()}: the first tab ${first.tabId} at ${first.url} (loading ${first.loading}, " +
                    "shown ${Browser.shown === first}); its list ${state?.optJSONArray("items")?.length()} items, gone ${state?.optJSONArray("gone")}", it)
            }
        assertTrue(!shown(hasTestTag("played:${second.title}")))
        inCard(label, "Download").performScrollTo().performClick()
        val file = theDownload()
        assertTrue("${file.name}: ${file.length()} bytes", file.name.startsWith("flower.") && file.length() > 100_000)
    }

    /**
     * A tab whose page Android stopped keeps what it found (layout.md [64]): out of sight, a tab's page runs in a
     * content process Android may kill for memory, and GeckoView then closes its session (the extension hears the tab
     * removed and forgets its list). Back in sight the tab shows its page again, its Found list as it was, and its video
     * downloads whole. The test sends the session GeckoView's own kill event (GeckoView:ContentKill); in the BrowseTest
     * class runs Android killed MDN's tab while the Vimeo guide played (bugs.md, 2026-12-03).
     */
    @Test fun aTabWhosePageWasStoppedKeepsWhatItFound() {
        browse()
        open("https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/video")
        val first = page
        val address = first.url
        val flower = { first.items.firstOrNull { it.optString("url").contains("/flower.") } }
        runCatching { waitUntil(60) { flower() != null } }.onFailure { throw AssertionError("played: ${first.items.map { it.optString("url") }}", it) }
        val label = flower()!!.let { it.optString("name").ifEmpty { it.optString("url").substringBefore('?').substringAfterLast('/') } }
        // (MDN's player frame has an address of its own at each load: what the page played before is told apart from
        // what it plays again.)
        val played = flower()!!.optString("url")
        val kept = { first.items.any { it.optString("url") == played } }
        tile("New tab")
        waitUntil { Browser.shown != null && Browser.shown !== first }
        open(kernelOne)
        val tab = first.tabId
        val isOpen = { java.util.concurrent.atomic.AtomicBoolean().also { r -> InstrumentationRegistry.getInstrumentation().runOnMainSync { r.set(first.session.isOpen) } }.get() }
        // What Gecko tells the session when Android kills its content process: GeckoView closes the session, then calls
        // onKill. (A load of about:crashcontent in the tab would read as another page, and one in a session of its own
        // crashed another process.)
        rule.runOnUiThread {
            val events = org.mozilla.geckoview.GeckoSession::class.java.getDeclaredMethod("getEventDispatcher").apply { isAccessible = true }
            (events.invoke(first.session) as org.mozilla.gecko.EventDispatcher).dispatch("GeckoView:ContentKill", null)
        }
        runCatching { waitUntil(30) { !isOpen() } }.onFailure { throw AssertionError("the first tab's page went on running", it) }
        Thread.sleep(3000) // the list read again meanwhile (every 2 s)
        assertTrue("the stopped tab's list lost $played: ${first.items.map { it.optString("url") }} (stopped ${first.stops} times)", kept())
        tabs()
        rule.onNodeWithTag("tab:${first.title}").performClick()
        waitUntil { Browser.shown === first }
        // Its page again, in a new tab of the extension's, whose list has been read.
        runCatching { waitUntil(60) { isOpen() && first.url == address && !first.loading && first.tabId.let { it != null && it != tab } } }
            .onFailure { throw AssertionError("the page didn't come back: open ${isOpen()}, at ${first.url}, loading ${first.loading}, tab ${first.tabId} (was $tab)", it) }
        Thread.sleep(3000)
        // What it found then, or the same video played again (at its frame's new address), listed once.
        val flowers = first.items.filter { it.optString("url").substringBefore('?').endsWith("/$label") }
        assertTrue("the list as the page came back: ${first.items.map { it.optString("url") }} (stopped ${first.stops} times, tab ${first.tabId})", flowers.size == 1)
        foundSheetUntil { shown(hasTestTag("played:$label")) }
        runCatching { waitUntil(10) { shown(hasTestTag("played:$label")) } }
            .onFailure { throw AssertionError("no card for $label (${ui.tabs.size} tabs): the tab ${first.tabId}'s list ${first.items.map { it.optString("url") }}, found ${first.foundItems.size}; " +
                "on screen ${runCatching { rule.onAllNodes(androidx.compose.ui.test.SemanticsMatcher("a card") { n -> n.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.TestTag) { null }.orEmpty().startsWith("played:") })
                    .fetchSemanticsNodes().map { n -> n.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.TestTag) { null } } }.getOrNull()}, " +
                "texts ${rule.onAllNodes(hasClickAction()).fetchSemanticsNodes().mapNotNull { n -> n.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.Text) { null }?.joinToString() ?: n.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.ContentDescription) { null }?.joinToString() }}", it) }
        inCard(label, "Download").performScrollTo().performClick()
        val file = theDownload()
        assertTrue("${file.name}: ${file.length()} bytes", file.name.startsWith("flower.") && file.length() > 100_000)
    }

    /**
     * Tabs come back after a restart (layout.md [61, 107]): every normal tab in its order, the one in sight in front,
     * its page loaded; incognito tabs don't.
     */
    @Test fun tabsComeBackAfterARelaunchButIncognitoOnesDont() {
        browse()
        open(kernelOne)
        waitUntil(30) { page.title.isNotEmpty() }
        val firstTitle = page.title
        tile("New tab")
        waitUntil { Browser.shown != null && Browser.shown?.url != kernelOne }
        open(vimeoGuide)
        waitUntil(30) { page.title.contains("Vimeo") }
        val secondTitle = page.title
        tile("New incognito tab")
        waitUntil { Browser.shown?.incognito == true }
        // From an incognito tab Tabs shows the incognito ones: a hold on the tab button goes to your tabs.
        holdTabs()
        rule.onNodeWithTag("tab:$firstTitle").performClick()
        waitUntil { Browser.shown?.url == kernelOne }
        restartApp()
        waitUntil(90) { Browser.shown != null && Browser.shown?.url == kernelOne }
        assertEquals("Downloads and both pages, no incognito tab", 3, ui.tabs.size)
        assertTrue(ui.tabs.none { (it.root as? com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Web)?.incognito == true })
        assertEquals("in their order", listOf(kernelOne, vimeoGuide), ui.tabs.drop(1).map { t ->
            Browser.pages[(t.root as com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Web).page]?.url ?: t.savedUrl
        })
        tabs()
        rule.onNodeWithTag("tab:$secondTitle").performClick()
        waitUntil(60) { Browser.shown?.url == vimeoGuide }
    }

    /**
     * Turning the phone makes the window anew (reviewer, 2026-12-03): the same tabs with their live pages, the
     * incognito one too, and no page left running without a tab.
     */
    @Test fun tabsAndPagesSurviveTheWindowBeingMadeAnew() {
        browse()
        open(kernelOne)
        val first = page
        waitUntil(30) { first.title.isNotEmpty() }
        tile("New incognito tab")
        waitUntil { Browser.shown?.incognito == true }
        val private = page
        val tabsBefore = ui.tabs.map { it.id }
        val pagesBefore = Browser.pages.keys.toSet()
        recreate()
        waitUntil { Browser.shown === private }
        assertEquals(tabsBefore, ui.tabs.map { it.id })
        assertEquals("no page lost or added", pagesBefore, Browser.pages.keys.toSet())
        // From an incognito tab Tabs shows the incognito ones: a hold on the tab button goes to your tabs.
        holdTabs()
        rule.onNodeWithTag("tab:${first.title}").performClick()
        waitUntil { Browser.shown === first }
        assertEquals("the page wasn't reloaded from scratch", kernelOne, first.url)
    }

    /**
     * Found on this page can be cleared (bugs.md, layout.md [106]): ✕ takes one item off with Undo; Delete All takes
     * every one off, closes the sheet and leaves Found reading (0), with Undo; Reload brings them back.
     */
    @Test fun foundsRemoveAndDeleteAllWithUndo() {
        browse()
        open(kernelOne)
        val listed = { page.foundFiles.size >= 3 && page.foundFiles.any { it.name == "linux-1.0.tar.gz" } }
        runCatching { waitUntil(150) { listed() } }.onFailure { throw AssertionError("scanning ${page.scanning}, files ${page.files.map { it.name }}", it) }
        foundSheet()
        rule.onNodeWithContentDescription("Remove linux-1.0.tar.gz from this list").performScrollTo().performClick()
        waitFor("Removed from the list")
        assertTrue(page.foundFiles.none { it.name == "linux-1.0.tar.gz" })
        undo()
        waitUntil { page.foundFiles.any { it.name == "linux-1.0.tar.gz" } }
        rule.onNodeWithText("Delete all").performClick()
        waitFor("Found list emptied")
        rule.onNodeWithContentDescription("Found on this page (0)").assertExists()
        assertEquals(0, com.dnklhrzmnn.herbsdownloadmanager.ui.foundCount(page))
        undo()
        waitUntil { com.dnklhrzmnn.herbsdownloadmanager.ui.foundCount(page) >= 3 }
        // Taken off again, they come back with Reload; nothing in the download list was touched.
        foundSheet()
        rule.onNodeWithText("Delete all").performClick()
        waitUntil { com.dnklhrzmnn.herbsdownloadmanager.ui.foundCount(page) == 0 }
        rule.runOnUiThread { page.reload() }
        runCatching { waitUntil(150) { listed() } }.onFailure { throw AssertionError("after Reload: ${page.files.map { it.name }}", it) }
        assertEquals(0, model.rows.value.size)
    }

    /**
     * Found on this page is a circle only and moves (enhancements.md 2026-12-18, found-move.svg): a tap opens the sheet;
     * a drag past touch slop carries it; let go far from home it stays there, in a new window and another tab too; let
     * go within 64 dp of home it snaps home; TalkBack's Put back brings it home; a restart puts it home.
     */
    @Test fun foundIsACircleThatMovesAndSnapsBackHome() {
        browse()
        open(commonsFile)
        runCatching { waitUntil(150) { com.dnklhrzmnn.herbsdownloadmanager.ui.foundCount(page) >= 1 } }.onFailure { throw AssertionError("files ${page.files.map { it.name }}", it) }
        val button = rule.onNodeWithTag("found-button")
        val badge = { rule.onAllNodes(hasTestTag("found-badge"), useUnmergedTree = true).fetchSemanticsNodes().size }
        fun tapOpensTheSheet() {
            rule.onNodeWithTag("found-button").performClick()
            waitFor("Delete all")
            Espresso.pressBack()
            waitUntil { !rule.exists("Delete all") }
        }
        fun at() = rule.onNodeWithTag("found-button").fetchSemanticsNode().boundsInRoot.center
        fun putBack() = rule.onNodeWithTag("found-button").fetchSemanticsNode().config.getOrNull(SemanticsActions.CustomActions).orEmpty().filter { it.label == "Put back" }
        val dp = rule.density.density
        // A circle: no name written on it, the count in its badge heard once (in its label), no long-press action.
        assertTrue(rule.onAllNodes(hasText("Found on this page", substring = true) and hasTestTag("found-button")).fetchSemanticsNodes().isEmpty())
        assertEquals(1, badge())
        val badgeNode = rule.onNode(hasTestTag("found-badge"), useUnmergedTree = true).fetchSemanticsNode()
        fun spoken(n: androidx.compose.ui.semantics.SemanticsNode): Boolean = n.config.contains(SemanticsProperties.Text) ||
            n.config.contains(SemanticsProperties.ContentDescription) || n.children.any { spoken(it) }
        assertTrue("the badge's count reaches TalkBack: ${badgeNode.children.map { it.config }}", !spoken(badgeNode))
        rule.onNodeWithContentDescription("Found on this page", substring = true).assertExists()
        assertTrue(!button.fetchSemanticsNode().config.contains(SemanticsActions.OnLongClick))
        assertTrue(putBack().isEmpty())
        tapOpensTheSheet()
        val home = at()
        // Dragged far (up and left): the home ring shows while it's held, and it stays where it was let go.
        button.performTouchInput { down(center); moveBy(Offset(-10f * dp, -10f * dp)); moveBy(Offset(-140f * dp, -200f * dp)) }
        rule.onNodeWithTag("found-home").assertExists()
        button.performTouchInput { up() }
        rule.waitForIdle()
        assertTrue(rule.onAllNodes(hasTestTag("found-home")).fetchSemanticsNodes().isEmpty())
        val away = at()
        assertTrue("didn't move: home $home, now $away", (away - home).getDistance() > 150f * dp)
        tapOpensTheSheet()
        // Kept in a new window (turning the phone) and in another tab.
        recreate()
        waitUntil { (at() - away).getDistance() < 2f * dp }
        rule.runOnUiThread { ui.newTab() }
        rule.runOnUiThread { ui.openPage(commonsFile) }
        runCatching { waitUntil(150) { com.dnklhrzmnn.herbsdownloadmanager.ui.foundCount(Browser.shown!!) >= 1 } }.onFailure { throw AssertionError("files in the new tab", it) }
        waitUntil { (at() - away).getDistance() < 2f * dp }
        // A spot past the page (let go in a taller page, before the phone turned) is drawn inside it.
        val page0 = rule.onNodeWithTag("page").fetchSemanticsNode().boundsInRoot
        rule.runOnUiThread { ui.foundAway = androidx.compose.ui.geometry.Offset(-5000f, -5000f) }
        rule.waitForIdle()
        val far = rule.onNodeWithTag("found-button").fetchSemanticsNode().boundsInRoot
        assertTrue("drawn outside the page: $far in $page0", far.left >= page0.left - 1 && far.top >= page0.top - 1)
        // Turned to landscape, the page shorter than it is wide: still drawn inside it.
        setForTest("settings", "system", "accelerometer_rotation", "0")
        setForTest("settings", "system", "user_rotation", "1")
        val landscape = android.content.res.Configuration.ORIENTATION_LANDSCAPE
        runCatching { waitUntil(30) { ctx.resources.configuration.orientation == landscape } }.onFailure { throw AssertionError("the phone didn't turn", it) }
        rule.waitForIdle()
        waitUntil {
            val p = rule.onNodeWithTag("page").fetchSemanticsNode().boundsInRoot
            val c = rule.onNodeWithTag("found-button").fetchSemanticsNode().boundsInRoot
            p.width > p.height && c.left >= p.left - 1 && c.top >= p.top - 1 && c.bottom <= p.bottom + 1
        }
        setForTest("settings", "system", "user_rotation", "0")
        runCatching { waitUntil(30) { ctx.resources.configuration.orientation != landscape } }.onFailure { throw AssertionError("the phone didn't turn back", it) }
        rule.waitForIdle()
        rule.runOnUiThread { ui.foundAway = androidx.compose.ui.geometry.Offset(away.x - home.x, away.y - home.y) }
        waitUntil { (at() - away).getDistance() < 2f * dp }
        // TalkBack's Put back, offered only while it's away, brings it home.
        val action = putBack().single()
        rule.runOnUiThread { action.action() }
        waitUntil { (at() - home).getDistance() < 2f * dp }
        assertTrue(putBack().isEmpty())
        // Let go within 64 dp of home: it snaps exactly home.
        rule.onNodeWithTag("found-button").performTouchInput { down(center); moveBy(Offset(-20f * dp, -20f * dp)); moveBy(Offset(-25f * dp, -15f * dp)); up() }
        waitUntil { (at() - home).getDistance() < 2f * dp }
        // Riding above a note, a small drag still snaps home (measured from where it rides, not from below the note).
        rule.runOnIdle { model.showNote("TEST note", "Undo") {} }
        waitUntil { (at() - home).getDistance() > 20f * dp }
        val riding = at()
        rule.onNodeWithTag("found-button").performTouchInput { down(center); moveBy(Offset(-20f * dp, -20f * dp)); moveBy(Offset(-10f * dp, -20f * dp)) }
        // Its home ring is drawn where it rides, above the note.
        val ring = rule.onNodeWithTag("found-home").fetchSemanticsNode().boundsInRoot.center
        assertTrue("the home ring at $ring, the circle rides at $riding", (ring - riding).getDistance() < 2f * dp)
        rule.onNodeWithTag("found-button").performTouchInput { up() }
        rule.waitForIdle()
        assertNull("a small drag above a note didn't snap home", ui.foundAway)
        rule.runOnIdle { model.note.value?.let { model.clearNote(it) } }
        waitUntil { (at() - home).getDistance() < 2f * dp }
        // Let go away again, then a restart puts it home.
        rule.onNodeWithTag("found-button").performTouchInput { down(center); moveBy(Offset(-10f * dp, -10f * dp)); moveBy(Offset(-140f * dp, -200f * dp)); up() }
        waitUntil { (at() - home).getDistance() > 150f * dp }
        restartApp()
        assertNull("a restart keeps where it was let go", ui.foundAway)
        browse()
        open(commonsFile)
        runCatching { waitUntil(60) { shown(hasTestTag("found-button")) } }.onFailure { throw AssertionError("no Found after the restart: at ${Browser.shown?.url}", it) }
        waitUntil { (at() - home).getDistance() < 2f * dp }
    }

    private val featuresUrl get() = "$L/browse/features.html"

    /** A point of the page's view, as fractions of its width and height, on the screen. */
    private fun at(x: Float, y: Float): Pair<Int, Int> = geckoOnScreen().let { r -> (r.left + r.width() * x).toInt() to (r.top + r.height() * y).toInt() }

    /** Find in Page [67]: ☰ ▸ Find in Page counts the matches and steps through them; ✕ closes it. */
    @Test fun findInPageCountsAndStepsThroughMatches() {
        browse()
        open(featuresUrl)
        tile("Find in page")
        rule.onNodeWithTag("find").performTextInput("needle")
        waitUntil(15) { page.findResult?.total == 3 }
        waitFor("1 of 3")
        rule.onNodeWithContentDescription("Next result").performClick()
        waitFor("2 of 3")
        rule.onNodeWithContentDescription("Close find").performClick()
        waitUntil { !page.finding }
        rule.onNodeWithTag("address").assertExists()
    }

    /**
     * A page's drop-down list [77] opens as the app's own choice box, titled with the list's own label (prompts.svg's
     * "Version"; features.html's aria-label "Release"); the choice reaches the page.
     */
    @Test fun aDropDownListOpensAsAChoiceAndThePageGetsIt() {
        browse()
        open(featuresUrl)
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val (x, y) = at(0.5f, 0.58f)
        device.click(x, y)
        runCatching { waitUntil(15) { shown(hasText("Plucky Puffin")) } }.onFailure {
            throw AssertionError("no choice box after a tap at $x,$y in ${geckoOnScreen()}: page ${page.url} \"${page.title}\", prompt ${page.prompt}", it)
        }
        runCatching { waitFor("Release", 10, substring = false) }.onFailure { throw AssertionError("the choice box isn't titled with the list's label: ${page.prompt?.label}", it) }
        rule.onNodeWithText("Plucky Puffin").performClick()
        waitUntil(15) { page.title == "Picked plucky" }
    }

    /**
     * Typing in a new tab [84] (new-tab.svg, second): the tiles go, and the suggestions stand over the field nearest
     * first: the search (the text, then "Search with Google"), then a Favorite, then History, each with its site and kind.
     */
    @Test fun typingSuggestsTheSearchNearestTheFieldThenFavoritesThenHistory() {
        model.places.visit("https://ubuntu.com/download/desktop", "Download Ubuntu Desktop")
        model.places.addFavorite("https://releases.ubuntu.com/", "Ubuntu releases")
        browse()
        waitUntil(10) { shown(hasTestTag("new-tab")) }
        rule.onNodeWithTag("address").performClick()
        waitUntil(10) { runCatching { rule.onNodeWithTag("address").assertIsFocused() }.isSuccess }
        rule.onNodeWithTag("address").performTextInput("ubu")
        waitFor("Search with Google", substring = false)
        waitUntil(10) { !shown(hasTestTag("new-tab")) }
        waitFor("releases.ubuntu.com · Favorite", substring = false)
        waitFor("ubuntu.com · History", substring = false)
        fun top(tag: String) = rule.onNodeWithTag(tag).fetchSemanticsNode().positionInRoot.y
        val search = top("suggestion:ubu")
        val favorite = top("suggestion:https://releases.ubuntu.com/")
        val history = top("suggestion:https://ubuntu.com/download/desktop")
        assertTrue("nearest the field first: search $search, favorite $favorite, history $history", search > favorite && favorite > history)
        androidx.test.espresso.Espresso.closeSoftKeyboard()
    }

    /**
     * bugs.md 2026-12-03: the page's accessibility places (TalkBack's focus box, a tap at a reported place) were as if
     * its view began at the screen's top, while it begins under the status bar. The view's node is where the view is, and
     * the link's text (its first line, at the top of the link that fills the page's top 40%) at the view's top.
     */
    @Test fun thePagesAccessibilityPlacesAreWhereItShowsThem() {
        browse()
        open(featuresUrl)
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val view = geckoOnScreen()
        assertTrue("the view begins under the status bar: $view", view.top > 0)
        val reported = { device.findObject(androidx.test.uiautomator.By.clazz("android.webkit.WebView"))?.visibleBounds }
        runCatching { waitUntil(15) { reported()?.top == view.top } }
            .onFailure { throw AssertionError("the page's node at ${reported()}, its view at $view", it) }
        val link = { device.findObject(androidx.test.uiautomator.By.text("Ubuntu's release page"))?.visibleBounds }
        runCatching { waitUntil(15) { link()?.let { it.top in view.top..view.top + 20 && it.bottom < view.top + view.height() * 0.4 } == true } }
            .onFailure { throw AssertionError("the link's node at ${link()}, the view at $view", it) }
    }

    /** A long press on a link [73]: its menu, whose Open in New Tab opens it behind, with Show. */
    @Test fun aLongPressOnALinkShowsItsMenu() {
        browse()
        open(featuresUrl)
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val (x, y) = at(0.5f, 0.2f)
        device.swipe(x, y, x, y, 200) // about a second's press
        waitUntil(15) { shown(hasTestTag("long-press")) }
        waitFor("$L/browse/page.html")
        rule.onNodeWithTag("menu:Download with Herb's DM").assertExists()
        rule.onNodeWithTag("menu:Open in New Tab").performClick()
        waitFor("New tab opened")
        waitUntil { ui.tabs.size == 3 }
        assertEquals("opened behind", featuresUrl, page.url)
        rule.onNode(hasText("Show") and hasClickAction()).performClick()
        waitUntil(60) { Browser.shown?.url == pageUrl }
    }
}
