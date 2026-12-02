package com.herbertcisneros.herbsdownloadmanager

import android.graphics.Bitmap
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File

/**
 * Pictures of the real screens for the design check, run only by android/scripts/shots.sh (argument shots=light or
 * dark): each is saved in Download/hdm-shots as NAME-light.png or NAME-dark.png.
 */
class ShotsTest : Base() {
    private val mode = InstrumentationRegistry.getArguments().getString("shots")

    private fun shot(name: String) {
        rule.waitForIdle()
        Thread.sleep(700)
        // In Download: the test run uninstalls the app, and its own files with it.
        val dir = File(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS), "hdm-shots").apply { mkdirs() }
        val bitmap = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
        File(dir, "$name-$mode.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    private fun menu() = rule.onNodeWithContentDescription("Main Menu").performClick()

    @Test fun pictures() {
        assumeTrue(mode != null)
        shot("main-empty")
        model.startQueue()
        model.setSettings(model.settings.value.copy(speedLimit = 3_000_000uL))
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.any { it.status.isFinished } }
        addDirect("$L/sum.bin")
        addDirect("$L/slow.bin")
        addDirect("$M1/slow.bin".replace("slow", "small"), start = false)
        addDirect("$NR/test.bin")
        waitUntil { model.rows.value.count { it.status.isRunning } >= 2 }
        Thread.sleep(2500)
        shot("main")
        model.vpnChanged(false)
        waitFor("No VPN is on")
        shot("vpn")
        model.dismissVpnNote()
        rule.onNodeWithContentDescription("Search").performClick()
        rule.onNodeWithTag("search").performTextInput("slow")
        shot("search")
        rule.onNodeWithContentDescription("Back").performClick()
        rule.onNodeWithText("small.bin").performTouchInput { longClick() }
        shot("selection")
        rule.onNodeWithText("More").performClick()
        shot("selection-more")
        androidx.test.espresso.Espresso.pressBack()
        rule.onNode(hasText("Delete") and hasClickAction()).performClick()
        shot("delete")
        rule.onNode(hasText("Cancel") and hasAnyAncestor(isDialog())).performClick()
        rule.onNodeWithContentDescription("Leave selection").performClick()
        menu()
        shot("main-menu")
        rule.onNodeWithText("Tasks").performClick()
        shot("main-menu-tasks")
        androidx.test.espresso.Espresso.pressBack()
        menu()
        rule.onNodeWithText("Quit Herb's DM").performClick()
        shot("quit")
        rule.onNodeWithText("Cancel").performClick()
        rule.onNodeWithContentDescription("New Download").performClick()
        rule.onNodeWithTag("link").performTextInput("$L/small.bin")
        waitFor("resumable")
        shot("add-sheet")
        rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
        waitGone("New Download")
        rule.onNodeWithText("test.bin").performClick()
        Thread.sleep(1500)
        shot("detail")
        rule.onNodeWithText("Connections").performClick()
        shot("detail-connections")
        rule.onNodeWithText("Mirrors").performClick()
        shot("detail-mirrors")
        rule.onNode(hasText("Options") and hasClickAction()).performClick()
        shot("detail-options")
        rule.onNodeWithText("Info").performClick()
        rule.onNodeWithContentDescription("Back").performClick()
        menu()
        rule.onNodeWithText("Settings").performClick()
        shot("settings")
        rule.onNodeWithText("Only on Wi-Fi").performScrollTo()
        shot("settings-2")
        rule.onNodeWithText("Server limits").performScrollTo()
        shot("settings-3")
        rule.onNodeWithContentDescription("Back").performClick()
        model.deleteNow(model.rows.value.filter { it.status.isFinished }.map { it.id }, true)
        menu()
        rule.onNodeWithText("Trash").performClick()
        waitFor("small.bin")
        rule.onNodeWithText("small.bin").performClick()
        shot("trash")
        rule.onNodeWithText("Empty Trash").performClick()
        shot("trash-empty")
        rule.onNodeWithText("Cancel").performClick()
        rule.onNodeWithContentDescription("Back").performClick()
        menu()
        rule.onNodeWithText("About Herb's Download Manager").performClick()
        shot("about")
        rule.onNodeWithText("OK").performClick()
        ui()
    }

    /** Browse (layout.md [41–45]): the page, the ad blocker's panel, Found on this page, and a page's download. */
    @Test fun browsePictures() {
        assumeTrue(mode != null)
        // www.example.net answers on the phone (hd-mock), over plain http: Gecko preferences for tests (Gecko.kt).
        java.io.File(ctx.filesDir, "geckoview-config.yaml").writeText(
            "prefs:\n  network.dns.localDomains: \"www.example.net\"\n  dom.security.https_first: false\n" +
                "  dom.security.https_first_schemeless: false\n"
        )
        InstrumentationRegistry.getInstrumentation().runOnMainSync { com.herbertcisneros.herbsdownloadmanager.browser.Browser.reset() }
        rule.onNodeWithText("Browse").performClick()
        waitUntil(90) { com.herbertcisneros.herbsdownloadmanager.browser.Gecko.ubo.value != null }
        val page = com.herbertcisneros.herbsdownloadmanager.browser.Browser.page!!
        rule.runOnUiThread { page.go("$L/browse/page.html") }
        waitUntil(60) { page.items.any { it.optString("url").endsWith("/framed.mp4") } && page.items.size >= 3 && page.files.isNotEmpty() }
        Thread.sleep(1500)
        rule.onNodeWithTag("shield").performClick()
        waitFor("blocked on this page")
        shot("browser-shield")
        androidx.test.espresso.Espresso.pressBack()
        rule.onNode(hasText("Found on this page", substring = true) and hasClickAction()).performClick()
        waitFor("Played on this page")
        Thread.sleep(3000)
        shot("browser-found")
        rule.onNodeWithTag("file:small.bin").performScrollTo().performClick()
        rule.onNodeWithTag("file:sum.bin").performScrollTo().performClick()
        shot("browser-found-selected")
        androidx.test.espresso.Espresso.pressBack()
        rule.runOnUiThread { page.session.loadUri("$L/browse/page.html#download") }
        waitFor("resumable", 60)
        shot("browser-download")
        androidx.test.espresso.Espresso.pressBack()
        // The page on a named site (the phone itself, as BrowseTest maps it): uBlock Origin hides its ADVERT box there,
        // as it doesn't on a bare address.
        rule.runOnUiThread { page.go("http://www.example.net:8480/browse/page.html") }
        waitUntil(60) { page.url.contains("example.net") && page.blocked > 0 }
        Thread.sleep(3000)
        shot("browser")
        rule.onNodeWithContentDescription("Reload").performTouchInput { longClick() }
        waitFor("load this page again")
        shot("browser-tooltip")
        // (A long press's tooltip goes by itself; Back would leave Browse.)
        waitGone("load this page again", 10)
    }

    /** The notification shade: one download running beside a finished one, then two folded into one (layout.md). */
    @Test fun shade() {
        assumeTrue(mode != null)
        val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        fun open(text: String) {
            device.openNotification()
            device.wait(Until.hasObject(By.textContains(text)), 10_000)
            // Expanded, as the mockup draws it: its own expand button, when the shade shows it folded.
            // The notification is redrawn twice a second, which makes a found view stale: tried again.
            for (attempt in 1..10) {
                try {
                    device.findObjects(By.hasDescendant(By.textContains(text)).hasDescendant(By.res("android", "expand_button")))
                        .minByOrNull { it.visibleBounds.height() }?.findObject(By.res("android", "expand_button"))
                        ?.takeIf { it.contentDescription == "Expand" }?.click()
                    break
                } catch (_: androidx.test.uiautomator.StaleObjectException) {
                    Thread.sleep(200)
                }
            }
            Thread.sleep(1500)
        }
        val nm = ctx.getSystemService(android.app.NotificationManager::class.java)
        nm.cancelAll()
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.any { it.status.isFinished } }
        // Slow enough to still run while the pictures are taken.
        model.setSettings(model.settings.value.copy(speedLimit = 40_000uL))
        addDirect("$L/slow.bin")
        waitUntil { model.rows.value.any { it.status.isRunning && it.size != null && it.downloaded > 0u } }
        Thread.sleep(2500)
        open("slow.bin")
        open("Finished: small.bin")
        shot("shade-one")
        device.pressBack()
        addDirect("$NR/test.bin")
        // The queue running with one waiting, as in the mockup's header.
        model.core.setDownloadsAtOnce(2u)
        addDirect("$L/sum.bin", start = false)
        model.startQueue()
        waitUntil(90) { model.rows.value.count { it.status.isRunning && it.size != null } >= 2 }
        // As the mockup's right side: the folded notification alone.
        nm.activeNotifications.filter { it.notification.channelId == Background.FINISHED_CHANNEL }.forEach { nm.cancel(it.tag, it.id) }
        Thread.sleep(2500)
        open(" downloading · ")
        shot("shade-two")
        device.pressBack()
        // The bar of segments with fetched parts in green: slow.bin alone, past 60%.
        model.pause(model.rows.value.filter { it.name != "slow.bin" && !it.status.isFinished }.map { it.id })
        model.setSettings(model.settings.value.copy(speedLimit = 400_000uL))
        waitUntil(180) { model.rows.value.single { it.name == "slow.bin" }.let { it.downloaded.toDouble() > 0.6 * it.size!!.toDouble() } }
        model.setSettings(model.settings.value.copy(speedLimit = 20_000uL))
        Thread.sleep(2000)
        open("slow.bin")
        shot("shade-segments")
        device.pressBack()
    }

    /** Add Links from several shared links. */
    private fun ui() {
        val intent = android.content.Intent(ctx, ShareActivity::class.java).setAction(android.content.Intent.ACTION_SEND).setType("text/plain")
            .putExtra(android.content.Intent.EXTRA_TEXT, "$L/My%20Movie.mkv\n$L/small.bin\n$L/sum.bin\n$M1/slow.bin")
        androidx.test.core.app.ActivityScenario.launch<ShareActivity>(intent)
        waitFor("Add Links")
        Thread.sleep(2500)
        shot("add-links")
    }
}
