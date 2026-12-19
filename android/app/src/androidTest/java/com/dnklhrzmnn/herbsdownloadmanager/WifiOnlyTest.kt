package com.dnklhrzmnn.herbsdownloadmanager

import android.app.NotificationManager
import android.provider.Settings
import android.service.notification.StatusBarNotification
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.printToLog
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadStatus
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Only on Wi-Fi in the background, failed downloads and notifications turned off (bugs.d/mdm-fixes.md: Only on Wi-Fi
 * loses downloads in the background; Failures are silent; no wake lock and no Wi-Fi lock).
 */
class WifiOnlyTest : Base() {
    private val nm get() = ctx.getSystemService(NotificationManager::class.java)
    /** The progress notification has no tag: a "Finished" or "Failed" notice (tagged) shares id 1 with the first download. */
    private fun progress(): StatusBarNotification? = nm.activeNotifications.firstOrNull { it.id == Background.PROGRESS_ID && it.tag == null }
    private fun failed(): List<StatusBarNotification> = nm.activeNotifications.filter { it.notification.channelId == Background.FAILED_CHANNEL }
    private val StatusBarNotification.title get() = notification.extras.getCharSequence(android.app.Notification.EXTRA_TITLE)?.toString()
    private val StatusBarNotification.text get() = notification.extras.getCharSequence(android.app.Notification.EXTRA_TEXT)?.toString()

    override fun beforeLaunch() {
        nm.cancelAll()
    }

    @After fun allowNotificationsAgain() {
        Background.notificationsOn = Background.systemNotificationsOn
    }

    // --- Which network counts as Wi-Fi ----------------------------------------------------------------------------

    @Test fun theDefaultWifiCountsWithOrWithoutInternet() {
        val wifi = Net(isDefault = true, wifi = true, vpn = false, validated = true)
        val cell = Net(isDefault = true, wifi = false, vpn = false, validated = true)
        assertTrue(onWifiNow(listOf(wifi)))
        // A Wi-Fi with no internet, only the home network (a NAS): downloads from it go over that Wi-Fi.
        assertTrue(onWifiNow(listOf(wifi.copy(validated = false))))
        assertFalse(onWifiNow(listOf(cell)))
        // A Wi-Fi without internet beside mobile data: Android sends downloads over mobile data.
        assertFalse(onWifiNow(listOf(cell, wifi.copy(isDefault = false, validated = false))))
        // Under a VPN the default network is the VPN: what counts is the network beneath it.
        val vpn = Net(isDefault = true, wifi = false, vpn = true, validated = true)
        assertTrue(onWifiNow(listOf(vpn, wifi.copy(isDefault = false))))
        assertTrue(onWifiNow(listOf(vpn, wifi.copy(isDefault = false, validated = false))))
        assertFalse(onWifiNow(listOf(vpn, cell.copy(isDefault = false))))
        assertFalse(onWifiNow(listOf(vpn, cell.copy(isDefault = false), wifi.copy(isDefault = false, validated = false))))
        assertFalse(onWifiNow(emptyList()))
    }

    @Test fun thePhonesOwnNetworkIsFollowed() {
        // Android's own readings, not a test's: the emulator's Wi-Fi off (mobile data is then the default) and on again.
        model.watchNetwork()
        waitUntil(60) { model.onWifi.value == true }
        try {
            shell("svc wifi disable")
            // With no mobile data to fall back to (my Pixel, trial T22: its LTE carries only calls) there is no
            // default network, and the app keeps its last answer by design: nothing to follow there.
            val cm = ctx.getSystemService(android.net.ConnectivityManager::class.java)
            fun within(tenths: Int, what: () -> Boolean) = (1..tenths).any { what() || run { Thread.sleep(100); false } }
            val wifi = { cm.allNetworks.any { cm.getNetworkCapabilities(it)?.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI) == true } }
            within(300) { !wifi() }
            org.junit.Assume.assumeTrue("no network takes over from Wi-Fi on this device", within(200) { cm.activeNetwork != null })
            waitUntil(60) { model.onWifi.value == false }
        } finally {
            shell("svc wifi enable")
        }
        waitUntil(60) { model.onWifi.value == true }
    }

    private fun shell(command: String) = androidx.test.platform.app.InstrumentationRegistry.getInstrumentation()
        .uiAutomation.executeShellCommand(command).use { android.os.ParcelFileDescriptor.AutoCloseInputStream(it).readBytes() }

    // --- Held for Wi-Fi --------------------------------------------------------------------------------------------

    @Test fun theServiceStaysWhileDownloadsWaitForWifiSoTheyGoOnProtected() {
        model.networkChanged(true)
        model.setOnlyWifi(true)
        addDirect("$L/slow.bin")
        waitUntil { model.rows.value.single().status.isRunning && Background.serviceRunning }
        model.networkChanged(false)
        waitUntil { model.rows.value.single().status.isPaused }
        // Android 12 and later refuse to start the service from the background, so it never stops while it waits.
        Thread.sleep(1500)
        assertTrue(Background.serviceRunning)
        assertEquals("Waiting for Wi-Fi (Settings ▸ Only on Wi-Fi)", progress()?.title)
        model.networkChanged(true)
        // Going on, the downloads are still paused for a moment: the service mustn't stop in between (it couldn't come
        // back from the background).
        assertTrue(Background.serviceRunning)
        waitUntil { model.rows.value.single().status.isRunning }
        assertTrue(Background.serviceRunning)
        // Turning Only on Wi-Fi off lets the held ones go: nothing waits, the service goes once they're paused.
        model.networkChanged(false)
        waitUntil { model.rows.value.single().status.isPaused }
        model.setOnlyWifi(false)
        assertTrue(Background.serviceRunning)
        waitUntil { model.rows.value.single().status.isRunning }
        model.pause(model.rows.value.map { it.id })
        waitUntil { !Background.serviceRunning }
    }

    @Test fun downloadsHeldForWifiGoOnAfterTheAppWasEnded() {
        model.networkChanged(true)
        model.setOnlyWifi(true)
        addDirect("$L/slow.bin")
        waitUntil { model.rows.value.single().status.isRunning }
        model.networkChanged(false)
        waitUntil { model.rows.value.single().status.isPaused }
        // As when Android ends the process while it waits: a new model over the same list.
        model = AppModel.reset(ctx, model.dataDir, model.downloadsDir)
        model.setOnlyWifi(true)
        // Until Android says which network it is, and off Wi-Fi, it keeps waiting.
        Thread.sleep(1000)
        assertTrue(model.rows.value.single().status.isPaused)
        model.networkChanged(false)
        Thread.sleep(1000)
        assertTrue(model.rows.value.single().status.isPaused)
        model.networkChanged(true)
        waitUntil { model.rows.value.single().status.isRunning }
    }

    @Test fun deletingWhatWaitsForWifiEndsTheWait() {
        model.networkChanged(true)
        model.setOnlyWifi(true)
        val id = addDirect("$L/slow.bin")
        waitUntil { model.rows.value.single().status.isRunning }
        model.networkChanged(false)
        waitUntil { model.rows.value.single().status.isPaused && Background.serviceRunning }
        model.deleteNow(listOf(id), files = true)
        waitUntil { model.rows.value.isEmpty() && !Background.serviceRunning && progress() == null }
    }

    @Test fun neededServiceCountsWhatWaitsForWifi() {
        assertFalse(needsService(emptyList(), queueRunning = false, held = false))
        assertTrue(needsService(emptyList(), queueRunning = false, held = true))
    }

    // --- Locks ------------------------------------------------------------------------------------------------------

    @Test fun theWakeAndWifiLocksAreHeldOnlyWhileSomethingDownloads() {
        assertFalse(Background.locksHeld)
        val id = addDirect("$L/slow.bin")
        waitUntil { Background.locksHeld }
        // Android's Wi-Fi service took it (Android 14 and later log it as the low-latency one, type 4). Its log keeps
        // the line after the release, so the release is checked on the lock itself.
        // Android 17 on the Pixel (trial T22) keeps no such log; it lists the locks held instead.
        val locks = wifiLocks()
        assertTrue(locks, locks.contains("addLock: WifiLock{hdm:downloads") || locks.substringAfter("Dump of WifiLockManager", "").substringBefore("Dump of").contains("hdm:downloads"))
        model.pause(listOf(id))
        waitUntil { !Background.locksHeld }
    }

    private fun wifiLocks(): String {
        val fd = androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand("dumpsys wifi")
        val text = android.os.ParcelFileDescriptor.AutoCloseInputStream(fd).bufferedReader().readText()
        return text
    }

    // --- Failures ---------------------------------------------------------------------------------------------------

    @Test fun aDownloadThatFailsOrFinishesBeforeAnyReadingStillSaysSo() {
        addDirect("$L/missing.bin")
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.size == 2 && model.rows.value.all { it.status is DownloadStatus.Failed || it.status.isFinished } }
        val failedRow = model.rows.value.single { it.status is DownloadStatus.Failed }
        val finishedRow = model.rows.value.single { it.status.isFinished }
        nm.cancelAll()
        // As when a download is added and fails (or finishes) between two readings: the first reading has it done.
        val now = (System.currentTimeMillis() / 1000).toULong()
        val fast = failedRow.copy(id = 900u, name = "fast.bin", added = now)
        val quick = finishedRow.copy(id = 901u, name = "quick.bin", added = now)
        // A restored one (from the Trash, added long ago), never seen in this list, says nothing.
        val old = failedRow.copy(id = 902u, name = "old.bin", added = 1u)
        val rows = model.rows.value + listOf(fast, quick, old)
        Background.update(ctx, model, rows, false, null)
        waitUntil { failed().any { it.title == "Failed: fast.bin" } }
        assertTrue(nm.activeNotifications.any { it.notification.channelId == Background.FINISHED_CHANNEL && it.title?.contains("quick.bin") == true })
        assertFalse(failed().any { it.title == "Failed: old.bin" })
        // Seen once, it isn't announced again.
        nm.cancelAll()
        Background.update(ctx, model, rows, false, null)
        Thread.sleep(500)
        assertTrue(failed().isEmpty())
    }

    @Test fun aFailedDownloadSaysSoWithItsReason() {
        val id = addDirect("$L/missing.bin")
        waitUntil { model.rows.value.single().status is DownloadStatus.Failed }
        waitUntil { failed().isNotEmpty() }
        val n = failed().single()
        assertEquals("Failed: missing.bin", n.title)
        assertEquals("404 Not Found", n.text)
        // Tapping it opens its Download screen.
        val tap = n.notification.contentIntent
        assertEquals(id.toInt(), n.id)
        assertTrue(tap != null)
        // Finished and failed notices are one group with a summary, so Android doesn't mute some of them.
        addDirect("$L/small.bin")
        waitUntil { nm.activeNotifications.any { it.notification.channelId == Background.FINISHED_CHANNEL && !it.isGroupSummary } }
        val group = nm.activeNotifications.filter { it.notification.group == Background.DONE_GROUP }
        assertEquals(1, group.count { it.isGroupSummary })
        assertEquals(3, group.size)
    }

    private val StatusBarNotification.isGroupSummary get() = (notification.flags and android.app.Notification.FLAG_GROUP_SUMMARY) != 0

    // --- Notifications turned off -----------------------------------------------------------------------------------

    @Test fun notificationsTurnedOffShowAWayBackInSettings() {
        Background.notificationsOn = { false }
        openSettings()
        rule.onNodeWithText("Notifications are off").performScrollTo()
        rule.onNodeWithText("Turn them on in Android's settings").performScrollTo()
        val i = notificationSettingsIntent(ctx)
        assertEquals(Settings.ACTION_APP_NOTIFICATION_SETTINGS, i.action)
        assertEquals(ctx.packageName, i.getStringExtra(Settings.EXTRA_APP_PACKAGE))
        // On again (back from Android's settings): the app comes back on Settings, and the row has gone.
        Background.notificationsOn = { true }
        relaunch()
        waitFor("Only on Wi-Fi")
        waitUntil { !rule.exists("Notifications are off") }
    }

    private fun openSettings() {
        try {
            waitUntil(10) { rule.onAllNodes(androidx.compose.ui.test.hasContentDescription("Main menu")).fetchSemanticsNodes().isNotEmpty() }
        } catch (e: Throwable) {
            rule.onRoot(useUnmergedTree = false).printToLog("hdm-tree")
            throw e
        }
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Settings").performClick()
    }

    @Test fun notAllowingNotificationsAtTheFirstAddSaysHowToTurnThemOn() {
        Background.notificationsOn = { false }
        Background.askedPermissions(ctx)
        waitFor("Notifications are off: downloads can't say when they finish or fail")
        waitFor("Turn on")
    }
}
