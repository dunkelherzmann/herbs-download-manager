package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.browser.Gecko
import com.herbertcisneros.herbsdownloadmanager.browser.Hidden
import com.herbertcisneros.herbsdownloadmanager.browser.Page
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Words a reader sees whole: Reader View [70] without the captions of the pictures it drops (the cases #139's
 * Reviewer found left), and a saved sign-in's row at the largest text on a narrow phone, broken only where a reader
 * expects (the Designer on #147). BrowseTest keeps Reader View's other cases.
 */
class ReaderTest : Base() {
    companion object {
        /** The same Gecko preferences as BrowseTest's (Gecko reads the file once per test process). */
        @org.junit.BeforeClass @JvmStatic fun geckoPrefs() {
            val ctx = InstrumentationRegistry.getInstrumentation().targetContext
            File(ctx.filesDir, "geckoview-config.yaml").writeText(
                "prefs:\n  network.dns.localDomains: \"www.example.net\"\n  dom.security.https_first: false\n  dom.security.https_first_schemeless: false\n"
            )
        }
    }

    override fun beforeLaunch() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            Browser.reset()
            Hidden.pages.toList().forEach(Hidden::close)
        }
    }

    private val page: Page get() = Browser.shown!!
    private val ui get() = com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!

    private fun onMain(what: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(what)

    /** Browse, with the new tab's keyboard come and gone before a page opens (as BrowseTest's). */
    private fun browse() {
        if (ui.screen !is com.herbertcisneros.herbsdownloadmanager.ui.Screen.Web) {
            if (ui.screen != com.herbertcisneros.herbsdownloadmanager.ui.Screen.Main) rule.runOnUiThread { ui.home() }
            rule.onNodeWithTag("browser-button").performClick()
        }
        runCatching { waitUntil(90) { Gecko.ready.value && Gecko.ubo.value != null && Browser.shown != null } }.onFailure {
            throw AssertionError("Browser didn't open: ready ${Gecko.ready.value}, uBlock Origin ${Gecko.ubo.value}, page ${Browser.shown}", it)
        }
        runCatching { waitUntil(5) { keyboardShown() } }
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        waitUntil(10) { !keyboardShown() }
        Thread.sleep(700)
    }

    /** Reader View's words for an hd-mock page (tags left out). */
    private fun readerWords(url: String): String {
        browse()
        rule.runOnUiThread { page.go(url) }
        runCatching { waitUntil(60) { Browser.shown?.url == url && !(Browser.shown?.loading ?: true) } }
            .onFailure { throw AssertionError("$url didn't load: at ${Browser.shown?.url}", it) }
        // Reader View asks the page's tab, which the extension names only once it has looked the page through: the
        // Reader View button's own sign (asked too early, it did nothing once in four runs).
        runCatching { waitUntil(30) { page.readable } }.onFailure { throw AssertionError("$url isn't readable", it) }
        rule.runOnUiThread { page.readerView(true) }
        runCatching { waitUntil(30) { page.reader != null } }.onFailure { throw AssertionError("no Reader View for $url", it) }
        return Regex("<[^>]+>").replace(com.herbertcisneros.herbsdownloadmanager.ui.readableHtml(page.reader!!.html), " ")
    }

    /**
     * The words of an image-with-caption block that have no caption class of their own, and a carousel-caption holding
     * only a heading, go with their pictures (both stayed as loose lines: bugs.md, #139's Reviewer); the article stays, a
     * hero's heading and a paragraph in a wrapper that only says it has captions too (#285's Reviewer).
     */
    @Test fun readerViewLeavesOutAPicturesBlockCaptionAndASlidesHeadingCaption() {
        val shown = readerWords("$L/browse/caption-leftovers.html")
        assertTrue("the article's text is there: ${shown.take(400)}", shown.contains("foghorn blast") && shown.contains("winter evening"))
        assertFalse("an image-with-caption's words stayed: ${shown.take(600)}", shown.contains("Keeper's cottage at dawn"))
        assertFalse("a carousel-caption's heading stayed: ${shown.take(800)}", shown.contains("Foghorn station slide"))
        assertTrue("a hero-caption's heading went: ${shown.take(400)}", shown.contains("Ledgers of the North Light"))
        assertTrue("an image-has-captions wrapper's paragraph went: ${shown.take(800)}", shown.contains("walked to the village across the ice"))
    }
}
