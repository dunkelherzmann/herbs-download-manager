package com.herbertcisneros.herbsdownloadmanager

import android.content.Intent
import androidx.compose.ui.test.assertIsDisplayed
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

/** New Download, sharing, Add Links, the Download screen, Settings, the VPN note, Only on Wi-Fi and Sign-ins. */
class ScreensTest : Base() {
    private fun openNewDownload() = rule.onNodeWithContentDescription("New Download").performClick()

    private fun typeLink(url: String) {
        rule.onNodeWithTag("link").performTextClearance()
        rule.onNodeWithTag("link").performTextInput(url)
    }

    @Test fun newDownloadAsksTheServerAndDownloads() {
        openNewDownload()
        typeLink("$L/small.bin")
        waitFor("resumable")
        rule.onNodeWithTag("name").assertTextContains("small.bin")
        rule.onNode(hasText("Download") and hasClickAction() and !hasText("New")).performClick()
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
        rule.onNode(hasText("Download") and hasClickAction() and !hasText("New")).performClick()
        waitFor("is already there")
        rule.onNodeWithText("Keep Both").performClick()
        waitUntil { model.rows.value.size == 2 && model.rows.value.all { it.status.isFinished } }
        assertEquals(2, model.rows.value.map { it.name }.distinct().size)
    }

    @Test fun oneSharedLinkOpensNewDownloadOverTheSharingApp() {
        val intent = Intent(ctx, ShareActivity::class.java).setAction(Intent.ACTION_SEND).setType("text/plain")
            .putExtra(Intent.EXTRA_TEXT, "Look at this: $NR/test.bin")
        ActivityScenario.launch<ShareActivity>(intent).use {
            waitFor("New Download")
            waitFor("can't resume")
            rule.onNodeWithTag("link").assertTextContains("$NR/test.bin")
            rule.onNode(hasText("Add to Queue") and hasClickAction()).performClick()
            waitUntil { model.rows.value.size == 1 }
            assertTrue(model.rows.value.single().status.isWaiting)
        }
    }

    /** android-bugs.md: Add Links named rows by the raw end of the link (Windows). */
    @Test fun severalSharedLinksOpenAddLinksNamedFromTheirAddress() {
        val intent = Intent(ctx, ShareActivity::class.java).setAction(Intent.ACTION_SEND).setType("text/plain")
            .putExtra(Intent.EXTRA_TEXT, "$L/My%20Movie.mkv?token=1\n$L/small.bin\n$L/sum.bin")
        ActivityScenario.launch<ShareActivity>(intent)
        waitFor("Add Links")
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
        val links = { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.tabs.count { it.root is com.herbertcisneros.herbsdownloadmanager.ui.Screen.AddLinks } }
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
        rule.onNodeWithText("Add Mirror…").performClick()
        rule.onNode(hasSetTextAction() and hasAnyAncestor(isDialog())).performTextInput("$M1/slow.bin")
        rule.onNodeWithText("Add").performClick()
        waitFor("$M1/slow.bin")
        rule.onNodeWithText("$M1/slow.bin", substring = true).performClick()
        rule.onNodeWithText("Make Main Link").performClick()
        waitFor("$M1/slow.bin (main link)")
        rule.onNodeWithText("Options").performClick()
        rule.onNodeWithText("Speed limit").assertIsDisplayed()
        rule.onNodeWithContentDescription("Back").performClick()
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

    /** Designer, 2026-12-02: Settings' Network group comes last, after Sign-ins and servers. */
    @Test fun settingsEndWithTheNetworkGroup() {
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("Settings").performClick()
        rule.onNodeWithText("Only on Wi-Fi").performScrollTo()
        val servers = rule.onNodeWithText("Server limits").fetchSemanticsNode().boundsInRoot.top
        val network = rule.onNodeWithText("Network").fetchSemanticsNode().boundsInRoot.top
        assertTrue(network > servers)
    }

    /**
     * In Tabs, Settings' row names the group in sight under its title ("Settings" over "Browser", tabs.png [97]), and
     * the tab keeps its place in the list while out of sight.
     */
    @Test fun settingsRowInTabsNamesTheGroupInSight() {
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("Settings").performClick()
        rule.onNodeWithText("Downloads at once").assertIsDisplayed()
        rule.onNodeWithTag("tabs-button").performClick()
        rule.onNode(hasText("Downloads") and hasAnyAncestor(hasTestTag("tab:Settings")), useUnmergedTree = true).assertExists()
        rule.onNodeWithTag("tab:Settings").performClick()
        // The list's end: the Browser group fills the view's lower half.
        rule.onNodeWithText("Delete Browsing Data…").performScrollTo()
        rule.waitForIdle()
        rule.onNodeWithTag("tabs-button").performClick()
        rule.onNode(hasText("Browser") and hasAnyAncestor(hasTestTag("tab:Settings")), useUnmergedTree = true).assertExists()
        rule.onNodeWithTag("tab:Settings").performClick()
        rule.onNodeWithText("Delete Browsing Data…").assertIsDisplayed()
    }

    @Test fun settingsChangesApplyAtOnceAndStay() {
        rule.onNodeWithContentDescription("Main Menu").performClick()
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
        rule.onNodeWithText("VPN Settings").assertIsDisplayed()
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

    /** android-bugs.md: Linux removed the Administrator Password without asking. */
    @Test fun leavingBothNewPasswordsBlankAsksBeforeRemovingTheAdministratorPassword() {
        model.core.createAdminPassword("correct horse")
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("Settings").performClick()
        rule.onNodeWithText("Sign-ins").performScrollTo().performClick()
        rule.onNodeWithText("Administrator Password").performClick()
        rule.onNode(hasText("Current password") and hasSetTextAction()).performTextInput("correct horse")
        rule.onNodeWithText("Change Password").performClick()
        rule.onNodeWithText("Remove the Administrator Password?").assertIsDisplayed()
        rule.onNodeWithText("Cancel").performClick()
        assertFalse(model.core.signInStore() == com.herbertcisneros.herbsdownloadmanager.core.SignInStore.PLAIN)
    }

    @Test fun aboutsHomeLinkIsTheDesktopRepository() {
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("About Herb's Download Manager").performClick()
        rule.onNodeWithText("github.com/dunkelherzmann/herbs-download-manager").assertIsDisplayed()
        rule.onNodeWithText("By dunkelherzmann").assertIsDisplayed()
    }

    @Test fun trashDeleteForeverAsksAndCancelIsTheDefault() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        model.delete(model.rows.value.map { it.id }, files = true)
        waitUntil { model.rows.value.isEmpty() }
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("Trash").performClick()
        rule.onNode(hasText("Delete Forever") and hasClickAction()).assertIsNotEnabled()
        rule.onNodeWithText("Empty Trash").performClick()
        rule.onNodeWithText("Empty the Trash?").assertIsDisplayed()
        rule.onNodeWithText("deleted for good. This can't be undone.", substring = true).assertIsDisplayed()
        rule.onNodeWithText("Cancel").performClick()
        assertEquals(1, model.core.trashItems().size)
    }
}
