package com.herbertcisneros.herbsdownloadmanager

import android.content.Intent
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ActivityScenario
import com.herbertcisneros.herbsdownloadmanager.core.bytesText
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** New Download, sharing, Add Links, the Download screen, Settings, the VPN note, Only on Wi-Fi and Site Logins. */
class ScreensTest : Base() {
    private fun openNewDownload() = rule.onNodeWithContentDescription("New download").performClick()

    private fun typeLink(url: String) {
        rule.onNodeWithTag("link").performTextClearance()
        rule.onNodeWithTag("link").performTextInput(url)
    }

    @Test fun newDownloadAsksTheServerAndDownloads() {
        openNewDownload()
        typeLink("$L/small.bin")
        waitFor("resumable")
        rule.onNodeWithTag("name").assertTextContains("small.bin")
        rule.onNode(hasText("Download") and hasClickAction() and !hasText("New")).performScrollTo().performClick()
        waitUntil { model.rows.value.singleOrNull()?.status?.isFinished == true }
        assertEquals(4L shl 20, File(dl, "small.bin").length())
    }

    /** android-bugs.md: New Download kept the previous link's name when the link changed (Windows, Linux). */
    @Test fun aNewLinksNameReplacesTheNameUnlessTyped() {
        openNewDownload()
        typeLink("$L/small.bin")
        waitFor("resumable")
        rule.onNodeWithTag("name").assertTextContains("small.bin")
        typeLink("$L/sum.bin")
        waitUntil { rule.onNodeWithTag("name").fetchSemanticsNode().config.toString().contains("sum.bin") }
        rule.onNodeWithTag("name").performTextClearance()
        rule.onNodeWithTag("name").performTextInput("mine.bin")
        typeLink("$L/small.bin")
        waitFor("resumable")
        Thread.sleep(800)
        rule.onNodeWithTag("name").assertTextContains("mine.bin")
    }

    @Test fun aTakenNameAsksKeepBothSkipOrReplace() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        openNewDownload()
        typeLink("$L/small.bin")
        waitFor("resumable")
        rule.onNode(hasText("Download") and hasClickAction() and !hasText("New")).performScrollTo().performClick()
        waitFor("is already there")
        rule.onNodeWithText("Keep both").performClick()
        waitUntil { model.rows.value.size == 2 && model.rows.value.all { it.status.isFinished } }
        assertEquals(2, model.rows.value.map { it.name }.distinct().size)
    }

    /**
     * bugs.d/fix-format-name-check.md: a stream's sound is saved as .aac, so New Download asks about TEST clip.aac,
     * the file it would meet, not the TEST clip.mp4 it was named.
     */
    @Test fun aStreamsSoundIsAskedAboutTheNameItIsSavedUnder() {
        File(dl, "TEST clip.aac").writeText("TEST sound already there")
        openNewDownload()
        rule.onNodeWithTag("name").performTextInput("TEST clip.mp4")
        typeLink("$L/clip/index.m3u8")
        waitUntil { rule.onNodeWithTag("size").fetchSemanticsNode().config.toString().let { "Checking" !in it && "Text = []" !in it } }
        rule.onNode(isToggleable()).performScrollTo().performClick()
        // On the Pixel (trial T22) the stream's row left Download below the sheet's visible part, and a tap there reached
        // nothing: the sheet stayed open, with no question and no row.
        rule.onNode(hasText("Download") and hasClickAction() and !hasText("New")).performScrollTo().performClick()
        waitFor("“TEST clip.aac” is already there")
        rule.onNodeWithText("Skip").performClick()
        Thread.sleep(500)
        assertTrue(model.rows.value.isEmpty())
        assertEquals("TEST sound already there", File(dl, "TEST clip.aac").readText())
    }

    /** android-bugs.md: Add Links named rows by the raw end of the link (Windows). */
    @Test fun severalSharedLinksOpenAddLinksNamedFromTheirAddress() {
        val intent = Intent(ctx, ShareActivity::class.java).setAction(Intent.ACTION_SEND).setType("text/plain")
            .putExtra(Intent.EXTRA_TEXT, "$L/My%20Movie.mkv?token=1\n$L/small.bin\n$L/sum.bin")
        ActivityScenario.launch<ShareActivity>(intent)
        waitFor("Add links")
        waitFor("My Movie.mkv")
        waitFor("Not Found", substring = true)
        waitFor(bytesText(4uL shl 20), substring = true)
        rule.onNodeWithText("3 found · 2 checked").assertIsDisplayed()
        rule.onNode(hasText("Download") and hasClickAction()).performClick()
        waitUntil { model.rows.value.size == 2 && model.rows.value.all { it.status.isFinished } }
    }

    /** Reviewer, 2026-12-03: a window made anew (turning the phone) didn't open its shared links a second time. */
    @Test fun aWindowMadeAnewDoesntOpenItsLinksAgain() {
        close()
        val intent = Intent(ctx, MainActivity::class.java).setAction(MainActivity.ACTION_LINKS)
            .putStringArrayListExtra(MainActivity.EXTRA_LINKS, arrayListOf("$L/small.bin", "$L/sum.bin")).putExtra(MainActivity.EXTRA_FROM, "a test")
        val links = { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.tabs.sumOf { tab -> tab.stack.count { it is com.herbertcisneros.herbsdownloadmanager.ui.Screen.AddLinks } } }
        ActivityScenario.launch<MainActivity>(intent).use { scenario ->
            waitUntil { links() == 1 }
            scenario.recreate()
            rule.waitForIdle()
            Thread.sleep(1000)
            assertEquals(1, links())
        }
    }

    @Test fun theDownloadScreenShowsItsTabs() {
        addDirect("$L/slow.bin")
        waitUntil { model.rows.value.single().status.isRunning }
        rule.onNodeWithText("slow.bin").performClick()
        rule.onNodeWithText("Info").assertIsDisplayed()
        rule.onNodeWithText("$L/slow.bin").assertIsDisplayed()
        rule.onNodeWithText("Connections").performClick()
        waitFor("connections working")
        rule.onNodeWithText("Mirrors").performClick()
        rule.onNodeWithText("Add mirror…").performClick()
        rule.onNode(hasSetTextAction() and hasAnyAncestor(isDialog())).performTextInput("$M1/slow.bin")
        rule.onNodeWithText("Add").performClick()
        waitFor("$M1/slow.bin")
        rule.onNodeWithText("$M1/slow.bin", substring = true).performClick()
        rule.onNodeWithText("Make main link").performClick()
        waitFor("$M1/slow.bin (main link)")
        rule.onNodeWithText("Options").performClick()
        rule.onNodeWithText("Speed limit").assertIsDisplayed()
        rule.onNodeWithContentDescription("Navigate up").performClick()
        rule.onNodeWithText("Downloads").assertIsDisplayed()
        // The last tab is remembered.
        assertEquals(3, model.detailTab)
    }

    /** Designer, 2026-12-02: one connection reads singular, and a stream without ranges shows its range. */
    @Test fun oneConnectionReadsSingularAndShowsItsRange() {
        addDirect("$NR/test.bin")
        waitUntil { model.rows.value.single().status.isRunning }
        rule.onNodeWithText("test.bin").performClick()
        rule.onNodeWithText("Connections").performClick()
        waitFor("1 of 1 connection working", substring = false)
        waitFor("whole file")
    }

    /** Designer, 2026-12-02: Settings' Network group comes last, after Site Logins and servers. */
    @Test fun settingsEndWithTheNetworkGroup() {
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Settings").performClick()
        rule.onNodeWithText("Only on Wi-Fi").performScrollTo()
        val servers = rule.onNodeWithText("Server limits").fetchSemanticsNode().boundsInRoot.top
        val network = rule.onNodeWithText("Network").fetchSemanticsNode().boundsInRoot.top
        assertTrue(network > servers)
    }

    /**
     * Settings opens over Downloads as a pushed screen (layout.md, "Ways back"): ← in its top app bar ("Navigate up",
     * "back to Downloads"), no bottom row; ← returns to Downloads, and so does Android's Back. Pushed screens aren't tabs.
     */
    @Test fun aPushedScreenHasNavigateUpAndReturnsWithItOrBack() {
        val ui = com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Settings").performClick()
        rule.onNodeWithText("Simultaneous downloads").assertIsDisplayed()
        rule.onNodeWithContentDescription("Navigate up").assertIsDisplayed()
        rule.onNodeWithTag("button-row").assertDoesNotExist()
        assertEquals(1, ui.tabs.size)
        assertEquals(listOf(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Main, com.herbertcisneros.herbsdownloadmanager.ui.Screen.Settings), ui.current.stack.toList())
        rule.onNodeWithTag("navigate-up").performTouchInput { longClick() }
        waitFor("back to Downloads")
        rule.onNodeWithTag("navigate-up").performClick()
        rule.onNodeWithTag("button-row").assertIsDisplayed()
        rule.onNodeWithContentDescription("Navigate up").assertDoesNotExist()
        assertEquals(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Main, ui.screen)
        // Android's Back returns the same way (Trash this time).
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Trash").performClick()
        rule.onNodeWithContentDescription("Navigate up").assertIsDisplayed()
        androidx.test.espresso.Espresso.pressBack()
        rule.waitForIdle()
        assertEquals(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Main, ui.screen)
        rule.onNodeWithTag("button-row").assertIsDisplayed()
    }

    /**
     * Downloads' bottom row has five equal slots, in order: + New download, Start or Stop queue, Browser (the globe), the
     * tab button and ☰ (Herbert, 2026-12-10; downloads-bar.png); the queue's slot shows a play or a stop by its state.
     */
    @Test fun downloadsRowHasNewDownloadQueueBrowserTabsAndMenu() {
        val row = rule.onNodeWithTag("button-row").fetchSemanticsNode().boundsInRoot
        val slots = listOf(
            rule.onNodeWithContentDescription("New download"),
            rule.onNodeWithTag("queue-button"),
            rule.onNodeWithTag("browser-button"),
            rule.onNodeWithTag("tabs-button"),
            rule.onNodeWithContentDescription("Main menu"),
        ).map { it.assertIsDisplayed().fetchSemanticsNode().boundsInRoot }
        // Left to right, each a fifth of the row and as tall as it: one size, aligned.
        for ((i, b) in slots.withIndex()) {
            assertEquals("slot $i's width", row.width / 5, b.width, 2f)
            assertEquals("slot $i's top", row.top, b.top, 1f)
            assertEquals("slot $i's height", row.height, b.height, 1f)
            if (i > 0) assertTrue("slot $i after slot ${i - 1}", b.left >= slots[i - 1].right - 1f)
        }
        rule.onNodeWithContentDescription("Browser").assertIsDisplayed()
        rule.onNodeWithContentDescription("Back").assertDoesNotExist()
        rule.onNodeWithContentDescription("Tabs, 0 open").assertExists()
        // The queue's slot: Start queue while stopped, Stop queue while it runs, and a tap switches it.
        assertFalse(model.queueRunning.value)
        rule.onNodeWithTag("queue-button").assertContentDescriptionEquals("Start queue").performClick()
        waitUntil { model.queueRunning.value }
        rule.onNodeWithTag("queue-button").assertContentDescriptionEquals("Stop queue").performClick()
        waitUntil { !model.queueRunning.value }
        rule.onNodeWithTag("queue-button").assertContentDescriptionEquals("Start queue")
    }

    /** A tabs.json from an older build, with Settings, Trash, History, Favorites and a download's tabs: only pages come back. */
    @Test fun anOlderBuildsNonPageTabsAreDroppedAtRestore() {
        val ui0 = com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!
        rule.runOnUiThread { ui0.go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Main) }
        val kinds = listOf("downloads", "settings", "trash", "history", "favorites", "download")
        val list = org.json.JSONArray()
        for (k in kinds) list.put(org.json.JSONObject().put("kind", k).put("id", 1))
        list.put(org.json.JSONObject().put("kind", "web").put("url", "").put("title", ""))
        File(model.dataDir, "tabs.json").writeText(org.json.JSONObject().put("tabs", list).put("shown", 0).toString())
        restartApp()
        val ui = com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!
        waitUntil { ui !== ui0 }
        assertEquals("Downloads and the one page", 2, ui.tabs.size)
        assertTrue(ui.tabs[1].root is com.herbertcisneros.herbsdownloadmanager.ui.Screen.Web)
        assertEquals(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Main, ui.screen)
    }

    /**
     * Tabs lists pages only (no Downloads row) and shows one mode at a time [111–115]: a tap on the tab button shows your
     * tabs ("No open tabs" when none); a hold, from Tabs or from any tab, switches to the incognito tabs (none open: "No
     * incognito tabs", Close incognito tabs dimmed, the button counting 0) and back again, each time with its note;
     * TalkBack's action on the button does the same.
     */
    @Test fun holdingTheTabButtonSwitchesBetweenYourTabsAndIncognitoBothWays() {
        val ui = com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!
        val button = rule.onNodeWithTag("tabs-button")
        fun hold() { button.performTouchInput { longClick() }; rule.waitForIdle() }
        button.performClick()
        rule.onNodeWithTag("tab:Downloads").assertDoesNotExist()
        rule.onNodeWithTag("no-open-tabs").assertExists()
        rule.onNodeWithText("No open tabs").assertExists()
        rule.onNodeWithTag("incognito-strip").assertDoesNotExist()
        rule.onNodeWithTag("tabs-close-all").assertIsNotEnabled()
        // Incognito, none open.
        hold()
        waitFor("Incognito tabs · hold again to go back")
        rule.onNodeWithTag("incognito-strip").assertExists()
        rule.onNodeWithText("No incognito tabs").assertExists()
        rule.onNodeWithTag("no-open-tabs").assertDoesNotExist()
        rule.onNodeWithTag("tabs-leave").assertIsNotEnabled()
        rule.onNodeWithContentDescription("Tabs, 0 incognito open").assertExists()
        // Back: your tabs.
        hold()
        waitFor("Your tabs")
        rule.onNodeWithTag("no-open-tabs").assertExists()
        rule.onNodeWithTag("incognito-strip").assertDoesNotExist()
        // One page of each mode (not shown: no page loads): each mode lists only its own.
        val B = com.herbertcisneros.herbsdownloadmanager.browser.Browser
        rule.runOnUiThread {
            ui.openTab(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Web(B.newId()))
            ui.openTab(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Web(B.newId(), incognito = true))
        }
        rule.onNodeWithTag("tab:New tab").assertExists()
        rule.onNodeWithTag("no-open-tabs").assertDoesNotExist()
        rule.onNodeWithTag("tabs-close-all").assertIsEnabled()
        rule.onNodeWithContentDescription("Tabs, 1 open").assertExists()
        hold()
        rule.onNodeWithTag("tab:New tab").assertExists()
        rule.onNodeWithTag("tabs-leave").assertIsEnabled()
        rule.onNodeWithText("Hold the tab button to go back to your tabs.", substring = true).assertExists()
        rule.onNodeWithContentDescription("Tabs, 1 incognito open").assertExists()
        // From Downloads out of Tabs: a tap goes back to it, a hold opens Tabs in the other mode.
        button.performClick()
        rule.onNodeWithTag("tabs").assertDoesNotExist()
        rule.onNodeWithTag("incognito-strip").assertDoesNotExist()
        hold()
        rule.onNodeWithTag("incognito-strip").assertExists()
        // TalkBack: the button's own action switches back.
        val action = button.fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsActions.CustomActions]
            .single { it.label == "Switch to your tabs" }
        rule.runOnUiThread { action.action() }
        rule.onNodeWithTag("incognito-strip").assertDoesNotExist()
        rule.onNodeWithTag("tab:New tab").assertExists()
        assertEquals(false, ui.tabsIncognito)
    }

    @Test fun settingsChangesApplyAtOnceAndStay() {
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Settings").performClick()
        rule.onNodeWithText("Connections per download").performClick()
        rule.onNodeWithText("8").performClick()
        assertEquals(8u, model.core.settings().connections)
        rule.onNodeWithText("Only on Wi-Fi").performScrollTo()
        rule.onNode(isToggleable() and hasAnyAncestor(hasText("Only on Wi-Fi"))).assertIsOff()
        rule.onNodeWithText("Check for a VPN").performScrollTo()
        rule.onNodeWithText("Shows a note when no VPN is on").assertIsDisplayed()
        rule.onNode(isToggleable() and hasAnyAncestor(hasText("Check for a VPN"))).assertIsOn()
    }

    @Test fun theVpnNoteShowsWithoutAVpnAndDismissStaysUntilTheVpnChanges() {
        model.vpnChanged(false)
        waitFor("No VPN is on. Downloads use your own connection.")
        rule.onNodeWithText("VPN settings").assertIsDisplayed()
        rule.onNodeWithContentDescription("Dismiss").performClick()
        waitGone("No VPN is on")
        relaunch()
        rule.onNodeWithText("No VPN is on", substring = true).assertDoesNotExist()
        // A VPN comes on and goes off again: the note shows once more.
        model.vpnChanged(true)
        model.vpnChanged(false)
        waitFor("No VPN is on")
        // Turning the check off removes it; off and on again brings a dismissed note back.
        model.setCheckVpn(false)
        waitGone("No VPN is on")
        model.dismissVpnNote()
        model.setCheckVpn(true)
        waitFor("No VPN is on")
    }

    @Test fun onlyOnWifiHoldsDownloadsOnMobileDataAndGoesOnOverWifi() {
        model.networkChanged(true)
        model.setOnlyWifi(true)
        addDirect("$L/slow.bin")
        waitUntil { model.rows.value.single().status.isRunning }
        model.networkChanged(false)
        waitUntil { model.rows.value.single().status.isPaused }
        waitFor("Waiting for Wi-Fi")
        model.networkChanged(true)
        waitUntil { model.rows.value.single().status.isRunning }
        // Off by default, and off it never holds anything back.
        model.setOnlyWifi(false)
        model.networkChanged(false)
        Thread.sleep(600)
        assertTrue(model.rows.value.single().status.isRunning)
    }

    @Test fun aboutsHomeLinkIsTheDesktopRepository() {
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("About Herb's Download Manager").performClick()
        rule.onNodeWithText("github.com/dunkelherzmann/herbs-download-manager").assertIsDisplayed()
        rule.onNodeWithText("By dunkelherzmann").assertIsDisplayed()
    }

    @Test fun trashDeleteForeverAsksAndCancelIsTheDefault() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        model.delete(model.rows.value.map { it.id }, files = true)
        waitUntil { model.rows.value.isEmpty() }
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Trash").performClick()
        rule.onNode(hasText("Delete permanently") and hasClickAction()).assertIsNotEnabled()
        rule.onNodeWithText("Empty trash").performClick()
        rule.onNodeWithText("Empty the trash?").assertIsDisplayed()
        rule.onNodeWithText("deleted for good. This can't be undone.", substring = true).assertIsDisplayed()
        rule.onNodeWithText("Cancel").performClick()
        assertEquals(1, model.core.trashItems().size)
    }
}
