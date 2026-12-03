package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.test.espresso.Espresso
import androidx.test.platform.app.InstrumentationRegistry
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.browser.Gecko
import com.herbertcisneros.herbsdownloadmanager.browser.Hidden
import com.herbertcisneros.herbsdownloadmanager.browser.Page
import com.herbertcisneros.herbsdownloadmanager.browser.Places
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * The browser's History, Favorites and Incognito (layout.md [47–53]) on real pages (Wikipedia, MDN's CC0 video page):
 * visits land in History by day, Search, ✕ with Undo, each range of Clear History; favorites are added, renamed and
 * removed with Undo and survive a restart; Incognito keeps nothing in History, its cookies go at Leave, and a video
 * found in it still downloads. Needs the emulator's internet.
 */
class BrowserHistoryTest : Base() {
    companion object {
        /**
         * BrowseTest's Gecko preferences, written before this class can start Gecko: Gecko reads them once per test
         * process, so whichever browser test runs first must write them (run first, this class left yelp.com
         * unmapped and BrowseTest's ad-blocker test failed). Real https sites don't use them.
         */
        @org.junit.BeforeClass @JvmStatic fun geckoPrefs() = BrowseTest.geckoPrefs()
    }

    override fun beforeLaunch() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            Browser.reset()
            Hidden.pages.toList().forEach(Hidden::close)
        }
    }

    private val places get() = model.places
    private val page: Page get() = Browser.shown!!

    private val bunny = "https://en.wikipedia.org/wiki/Big_Buck_Bunny"
    private val blender = "https://en.wikipedia.org/wiki/Blender_(software)"
    private val sintel = "https://en.wikipedia.org/wiki/Sintel"
    private val mdn = "https://interactive-examples.mdn.mozilla.net/pages/tabbed/video.html"

    private fun browse() {
        // (After a relaunch the web tab is in sight already.)
        val screen = com.herbertcisneros.herbsdownloadmanager.ui.Ui.last?.screen
        if (screen !is com.herbertcisneros.herbsdownloadmanager.ui.Screen.Web) {
            // (A restored tab may be in sight: Browse is on Downloads.)
            if (screen != com.herbertcisneros.herbsdownloadmanager.ui.Screen.Main) rule.onNodeWithContentDescription("Downloads").performClick()
            rule.onNode(hasText("Browse") and hasClickAction()).performClick()
        }
        runCatching { waitUntil(90) { Gecko.ready.value && Gecko.ubo.value != null && Browser.shown != null } }.onFailure {
            throw AssertionError("Browse didn't open: ready ${Gecko.ready.value}, uBlock Origin ${Gecko.ubo.value}", it)
        }
    }

    /** Opens an address in the page in sight and waits until it has loaded and named itself. */
    private fun open(url: String) {
        rule.runOnUiThread { page.go(url) }
        waitUntil(90) { Browser.shown?.url == url && !(Browser.shown?.loading ?: true) }
        runCatching { waitUntil(15) { page.title.isNotEmpty() } }
    }

    private fun menu(item: String) {
        rule.onNodeWithContentDescription("Main Menu").performClick()
        // A tile of ☰'s grid, or a row under it.
        if (shown(hasTestTag("tile:$item"))) rule.onNodeWithTag("tile:$item").performClick() else rule.onNodeWithText(item).performClick()
    }

    private fun undo() = rule.onNode(hasText("Undo") and hasClickAction()).performClick()

    /** The private store's cookies, as the extension reads them (-1 when it can't). */
    private fun privateCookies(): Int =
        (kotlinx.coroutines.runBlocking { Gecko.ask(JSONObject().put("type", "hdm-private-cookies"), 20) } as JSONObject).optInt("count", -1)

    @Test fun visitsLandInHistoryByDayAndSearchAndRemoveWithUndo() {
        // A page visited yesterday at noon (its time set, as nothing else can make one). Not "26 hours ago": between
        // midnight and 2 a.m. that is the day before yesterday, and the test failed at 00:13 (2026-12-03).
        val yesterdayNoon = java.util.Calendar.getInstance().apply {
            add(java.util.Calendar.DAY_OF_YEAR, -1)
            set(java.util.Calendar.HOUR_OF_DAY, 12); set(java.util.Calendar.MINUTE, 0); set(java.util.Calendar.SECOND, 0)
        }.timeInMillis
        places.visit(sintel, "Sintel - Wikipedia", yesterdayNoon)
        browse()
        open(bunny)
        open(blender)
        waitUntil(30) { places.history.value.map { it.url }.containsAll(listOf(bunny, blender)) && places.history.value.all { it.title.isNotEmpty() } }
        assertEquals("newest first", listOf(blender, bunny, sintel), places.history.value.map { it.url })
        val bunnyTitle = places.history.value.first { it.url == bunny }.title
        assertTrue(bunnyTitle, bunnyTitle.contains("Big Buck Bunny"))

        menu("History")
        waitFor("3 pages")
        rule.onNodeWithText("Today").assertExists()
        rule.onNodeWithText("Yesterday").assertExists()
        rule.onNode(hasTestTag("place:$bunny") and hasText(bunnyTitle)).assertExists()
        rule.onNode(hasTestTag("place:$bunny") and hasText("en.wikipedia.org · ", substring = true)).assertExists()

        // Search: only the pages whose title or address hold the text, and how many.
        rule.searchField().performTextInput("bunny")
        waitFor("1 of 3 pages hold “bunny”")
        assertFalse(rule.exists("Blender"))
        rule.onNodeWithContentDescription("Clear search").performClick()
        waitFor("Clear History…")
        androidx.test.espresso.Espresso.closeSoftKeyboard()

        // ✕ takes one out at once, with Undo.
        rule.onNodeWithContentDescription("Remove $bunnyTitle from History").performClick()
        waitFor("“$bunnyTitle” removed")
        waitUntil { places.history.value.none { it.url == bunny } }
        rule.onNodeWithText("2 pages").assertExists()
        undo()
        waitUntil { places.history.value.map { it.url } == listOf(blender, bunny, sintel) }
        waitFor("3 pages")

        // A tap opens the page in the browser.
        rule.onNodeWithTag("place:$sintel").performClick()
        waitUntil(90) { Browser.shown?.url == sintel && !(Browser.shown?.loading ?: true) }
        waitFor("Found on this page")
        // Survives a restart: read again from the app's storage.
        waitUntil { Places(model.dataDir).history.value.map { it.url } == listOf(sintel, blender, bunny) }
    }

    @Test fun clearHistoryTakesTheLastHourTodayOrEverything() {
        val now = System.currentTimeMillis()
        val midnight = java.util.Calendar.getInstance().apply {
            set(java.util.Calendar.HOUR_OF_DAY, 0); set(java.util.Calendar.MINUTE, 0); set(java.util.Calendar.SECOND, 0); set(java.util.Calendar.MILLISECOND, 0)
        }.timeInMillis
        // Earlier today but before the last hour (when the day is old enough to have one), and two days ago.
        val earlier = if (now - midnight > 2 * 3_600_000L) midnight + 60_000L else null
        if (earlier != null) places.visit(sintel, "Sintel - Wikipedia", earlier)
        places.visit("https://en.wikipedia.org/wiki/Elephants_Dream", "Elephants Dream - Wikipedia", now - 50 * 3_600_000L)
        browse()
        open(bunny)
        open(blender)
        waitUntil(30) { places.history.value.size == (if (earlier != null) 4 else 3) }
        val total = places.history.value.size

        menu("History")
        rule.onNodeWithText("Clear History…").performClick()
        waitFor("Takes visited pages out of History. Favorites, downloads and sign-ins stay.")
        rule.onNode(hasText("Last hour") and hasText("2 pages") and hasClickAction()).assertExists()
        rule.onNode(hasText("Everything") and hasText("$total pages") and hasClickAction()).assertExists()
        // Cancel is the default and changes nothing.
        rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
        assertEquals(total, places.history.value.size)

        rule.onNodeWithText("Clear History…").performClick()
        rule.onNode(hasText("Clear") and hasClickAction()).performClick()
        waitUntil { places.history.value.none { it.url == bunny || it.url == blender } && places.history.value.size == total - 2 }

        if (earlier != null) {
            rule.onNodeWithText("Clear History…").performClick()
            rule.onNode(hasText("Today") and hasClickAction()).performClick()
            rule.onNode(hasText("Clear") and hasClickAction()).performClick()
            waitUntil { places.history.value.map { it.url } == listOf("https://en.wikipedia.org/wiki/Elephants_Dream") }
        }

        rule.onNodeWithText("Clear History…").performClick()
        rule.onNode(hasText("Everything") and hasClickAction()).performClick()
        rule.onNode(hasText("Clear") and hasClickAction()).performClick()
        waitFor("No pages yet")
        assertNull("a cleared last page isn't reopened", Browser.lastPage(ctx))
        rule.onNodeWithText("Pages you visit show here, newest first. Incognito pages don't.").assertExists()
        // Nothing to search: the field is dimmed.
        assertTrue(rule.onAllNodes(hasAnyAncestor(hasTestTag("search")) and androidx.compose.ui.test.isNotEnabled()).fetchSemanticsNodes().isNotEmpty())
        waitUntil { Places(model.dataDir).history.value.isEmpty() }
    }

    @Test fun favoritesAreAddedRenamedAndRemovedWithUndoAndSurviveARestart() {
        browse()
        open(bunny)
        menu("Add to Favorites")
        waitFor("Added to Favorites")
        waitUntil { places.isFavorite(bunny) }
        // Undo takes it off again; added once more it stays.
        undo()
        waitUntil { !places.isFavorite(bunny) }
        menu("Add to Favorites")
        waitUntil { places.isFavorite(bunny) }
        // On a saved page the item reads Remove from Favorites.
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("Remove from Favorites").assertExists()
        Espresso.pressBack()
        open(blender)
        menu("Add to Favorites")
        waitUntil { places.favorites.value.map { it.url } == listOf(bunny, blender) }

        menu("Favorites")
        waitFor("2 pages")
        val name = places.favorites.value.first().name
        rule.onNodeWithContentDescription("Edit $name").performClick()
        waitFor("Edit Favorite")
        rule.onNodeWithTag("favorite-name").performTextClearance()
        rule.onNodeWithTag("favorite-name").performTextInput("Peach")
        rule.onNode(hasText("Save") and hasClickAction()).performClick()
        waitUntil { places.favorites.value.first().name == "Peach" }
        rule.onNodeWithText("Peach").assertExists()

        // A restart: the app's storage has them, and Favorites shows them again.
        waitUntil { Places(model.dataDir).favorites.value.map { it.name to it.url } == listOf("Peach" to bunny, places.favorites.value[1].name to blender) }
        InstrumentationRegistry.getInstrumentation().runOnMainSync { Browser.reset() }
        relaunch()
        browse()
        menu("Favorites")
        waitFor("Peach")

        // Remove in Edit Favorite, with Undo putting it back in its place.
        rule.onNodeWithContentDescription("Edit Peach").performClick()
        rule.onNode(hasText("Remove") and hasClickAction()).performClick()
        waitFor("“Peach” removed")
        waitUntil { places.favorites.value.map { it.url } == listOf(blender) }
        undo()
        waitUntil { places.favorites.value.map { it.url } == listOf(bunny, blender) }

        // A tap opens it.
        rule.onNodeWithTag("place:$blender").performClick()
        waitUntil(90) { Browser.shown?.url == blender }
    }

    @Test fun incognitoKeepsNoHistoryLeavesNoCookiesAndItsVideosStillDownload() {
        browse()
        open(bunny)
        waitUntil { places.history.value.any { it.url == bunny } }
        menu("New Incognito Tab")
        waitUntil(30) { Browser.shown?.incognito == true }
        waitFor("You're browsing incognito")
        rule.onNodeWithText("Incognito · not kept in History").assertExists()
        // While incognito ☰ has the same items (incognito.png, right).
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithTag("tile:History").assertExists()
        rule.onNodeWithTag("tile:Favorites").assertExists()
        Espresso.pressBack()

        // A site that sets cookies, then a real video: neither goes to History or becomes the last page.
        open(sintel)
        waitUntil(30) { privateCookies() > 0 }
        open(mdn)
        waitUntil(60) { page.items.any { it.optString("url").contains("/media/cc0-videos/flower.") } }
        assertTrue(page.incognito)
        assertTrue("incognito pages stay out of History", places.history.value.none { it.url == sintel || it.url == mdn })
        assertEquals(bunny, Browser.lastPage(ctx))

        // Found on this page works as usual: the extension runs in the incognito page, and the download goes to the list.
        val label = page.items.first { it.optString("url").contains("/media/cc0-videos/flower.") }.optString("url").substringAfterLast('/')
        rule.onNode(hasText("Found on this page", substring = true) and hasClickAction()).performClick()
        rule.onNode(hasText("Download") and hasClickAction() and hasAnyAncestor(hasTestTag("played:$label"))).performScrollTo().performClick()
        waitUntil(120) { model.rows.value.size == 1 && model.rows.value.all { it.status.isFinished } }
        val row = model.rows.value.single()
        assertTrue("$label is whole", row.size != null && row.size!! > 100_000uL && File(row.path!!).length().toULong() == row.size)

        // Downloads keeps incognito: Browse comes back to it.
        rule.onNodeWithContentDescription("Downloads").performClick()
        browse()
        waitFor("Incognito · not kept in History")
        assertEquals(mdn, page.url)

        // Leave: back to the page before, the cookies deleted, nothing in History.
        rule.onNode(hasText("Leave") and hasClickAction()).performClick()
        waitFor("Incognito ended; its cookies are deleted")
        assertTrue(Browser.incognitoPages.isEmpty())
        waitUntil { Browser.shown != null }
        assertEquals(bunny, page.url)
        assertFalse(rule.exists("not kept in History"))
        waitUntil(30) { privateCookies() == 0 }
        assertTrue(places.history.value.none { it.url == sintel || it.url == mdn })
        assertEquals(1, model.rows.value.size)
    }

    @Test fun leaveForgetsTheIncognitoSitesCookiesForTheNextIncognito() {
        browse()
        open(bunny)
        menu("New Incognito Tab")
        waitUntil(30) { Browser.shown?.incognito == true }
        open(sintel)
        waitUntil(30) { privateCookies() > 0 }
        rule.onNode(hasText("Leave") and hasClickAction()).performClick()
        waitUntil(30) { Browser.incognitoPages.isEmpty() && privateCookies() == 0 }
        // A new incognito page starts without them.
        menu("New Incognito Tab")
        waitUntil(30) { Browser.shown?.incognito == true }
        waitFor("You're browsing incognito")
        assertEquals(0, privateCookies())
        rule.onNodeWithTag("incognito-strip").assertExists()
    }
}
