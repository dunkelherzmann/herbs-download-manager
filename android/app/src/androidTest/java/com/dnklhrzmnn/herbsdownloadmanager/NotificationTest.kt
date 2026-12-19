package com.dnklhrzmnn.herbsdownloadmanager

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.content.Intent
import android.service.notification.StatusBarNotification
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.assertIsDisplayed
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadRow
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadStatus
import com.dnklhrzmnn.herbsdownloadmanager.core.FileKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Background downloads (layout.md, Notifications): the foreground service runs while anything downloads or the queue
 * waits, with one progress notification (one download, or several folded into one), and "Finished: name" with Open.
 */
class NotificationTest : Base() {
    private val nm get() = ctx.getSystemService(NotificationManager::class.java)
    /** The progress notification has no tag: a "Finished" or "Failed" notice (tagged) shares id 1 with the first download. */
    private fun progress(): StatusBarNotification? = nm.activeNotifications.firstOrNull { it.id == Background.PROGRESS_ID && it.tag == null }
    /** The "Finished" notices, without their group's summary. */
    private fun finished(): List<StatusBarNotification> = nm.activeNotifications.filter {
        it.notification.channelId == Background.FINISHED_CHANNEL && (it.notification.flags and Notification.FLAG_GROUP_SUMMARY) == 0
    }
    private val Notification.title get() = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString()
    private val Notification.text get() = extras.getCharSequence(Notification.EXTRA_TEXT)?.toString()
    private val Notification.buttons get() = actions.orEmpty().map { it.title.toString() }

    override fun beforeLaunch() {
        nm.cancelAll()
    }

    /** A row as the core gives it, with the figures the shade reads. */
    private fun row(id: Int, name: String, done: Long, size: Long?, speed: Long, left: Long?, leftText: String, status: DownloadStatus = DownloadStatus.Downloading) =
        DownloadRow(
            id = id.toULong(), name = name, kind = FileKind.OTHER, status = status, statusText = "", downloaded = done.toULong(),
            size = size?.toULong(), sizeText = "${com.dnklhrzmnn.herbsdownloadmanager.core.bytesText(done.toULong())} / " +
                (size?.let { com.dnklhrzmnn.herbsdownloadmanager.core.bytesText(it.toULong()) } ?: "Unknown"),
            fraction = size?.let { done.toDouble() / it }, speed = speed.toULong(), speedText = "", timeLeft = left?.toULong(),
            timeLeftText = leftText, activeConnections = 4u, allowedConnections = 4u, sourcesInUse = 1u, sourcesKnown = 1u,
            connectionsText = "", mirrorsText = "", connectionsSort = 0u, mirrorsSort = 0u, added = 0u, finished = null,
            folder = "/sdcard/Download", url = "http://x/$name", path = null, live = emptyList(), resumable = true,
            needsLogin = null, note = "",
        )

    private val ubuntu = row(1, "ubuntu-24.04.2-desktop-amd64.iso", 1_900_000_000, 4_000_000_000, 6_200_000, 339, "6 min")
    private val bunny = row(2, "Big Buck Bunny 1080p.mp4", 84_000_000, 690_000_000, 3_100_000, 196, "4 min")

    // --- The figures (layout.md: How the combined figures are computed) -------------------------------------------

    @Test fun oneDownloadShowsItsSpeedNameSizesAndTimeLeft() {
        val s = shadeOf(listOf(ubuntu), null)!!
        assertEquals(1uL, s.one)
        assertEquals("6.2 MB/s", s.header)
        assertEquals("ubuntu-24.04.2-desktop-amd64.iso", s.title)
        assertEquals("1.9 GB / 4.0 GB · 6 min left", s.text)
        assertEquals(47, s.percent)
        assertEquals(listOf("Pause", "Stop all"), s.buttons)
    }

    @Test fun severalFoldIntoOneWithBytesDoneOverBytesInAll() {
        val s = shadeOf(listOf(ubuntu, bunny, row(3, "waiting.zip", 0, 10, 0, null, "", DownloadStatus.Waiting)), "Queue running, 2 waiting")!!
        assertNull(s.one)
        assertEquals("Queue running, 2 waiting", s.header)
        // (1.9 GB + 84 MB) / (4.0 GB + 690 MB) = 42%, not the average of 47% and 12%.
        assertEquals("2 downloading · 42%", s.title)
        // The speeds summed; the time left of the one that finishes last.
        assertEquals("9.3 MB/s · 6 min left", s.text)
        assertEquals(42, s.percent)
        assertEquals(listOf(ShadeLine("ubuntu-24.04.2-desktop-amd64.iso", 47), ShadeLine("Big Buck Bunny 1080p.mp4", 12)), s.lines)
        assertEquals(listOf("Pause all", "Stop queue"), s.buttons)
    }

    @Test fun aSizeNotKnownLeavesTheSumsAndTheBarWithoutIt() {
        val s = shadeOf(listOf(ubuntu, row(2, "live.ts", 5_000_000, null, 1_000_000, null, "")), null)!!
        assertEquals("2 downloading · 47%", s.title)
        assertEquals("7.2 MB/s · 6 min left", s.text)
        assertEquals(listOf(ShadeLine("ubuntu-24.04.2-desktop-amd64.iso", 47), ShadeLine("live.ts", null)), s.lines)
        val alone = shadeOf(listOf(row(2, "live.ts", 5_000_000, null, 1_000_000, null, "")), null)!!
        assertNull(alone.percent)
        assertEquals("5.0 MB / Unknown", alone.text)
    }

    @Test fun nothingRunningAndNoQueueNeedsNoService() {
        val paused = row(1, "a.bin", 5, 10, 0, null, "", DownloadStatus.Paused)
        assertNull(shadeOf(listOf(paused), null))
        assertFalse(needsService(listOf(paused), queueRunning = false))
        assertTrue(needsService(listOf(ubuntu), queueRunning = false))
        // The queue waits between two downloads: the service stays.
        val waiting = row(3, "w.bin", 0, 10, 0, null, "", DownloadStatus.Waiting)
        assertTrue(needsService(listOf(waiting), queueRunning = true))
        assertEquals("Queue running, 1 waiting", shadeOf(listOf(waiting), "Queue running, 1 waiting")!!.title)
    }

    @Test fun permissionsAskedAtTheFirstAdd() {
        assertEquals(listOf(Manifest.permission.POST_NOTIFICATIONS), permissionsFor(36))
        assertEquals(listOf(Manifest.permission.POST_NOTIFICATIONS), permissionsFor(33))
        assertEquals(emptyList<String>(), permissionsFor(30))
        assertEquals(listOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), permissionsFor(29))
        assertEquals(listOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), permissionsFor(26))
    }

    // --- The service and the shade on the phone -------------------------------------------------------------------

    @Test fun theServiceRunsWhileADownloadRunsAndStopsWhenItPauses() {
        assertFalse(Background.serviceRunning)
        val id = addDirect("$L/slow.bin")
        waitUntil { Background.serviceRunning && progress()?.notification?.text?.contains("16.8 MB") == true }
        val n = progress()!!.notification
        assertEquals("slow.bin", n.title)
        assertTrue(n.text!!, n.text!!.matches(Regex("""([\d.]+ (KB|MB)|0 B) / 16\.8 MB( · .+ left)?""")))
        assertTrue((n.flags and Notification.FLAG_FOREGROUND_SERVICE) != 0)
        assertEquals(R.drawable.ic_notification, n.smallIcon.resId)
        model.pause(listOf(id))
        waitUntil { !Background.serviceRunning && progress() == null }
    }

    @Test fun barRunsAsTheMockupDrawsThem() {
        val seg = { start: Long, pos: Long, end: Long, active: Boolean -> com.dnklhrzmnn.herbsdownloadmanager.core.SegmentInfo(start.toULong(), end.toULong(), pos.toULong(), active) }
        // Four connections, the first done, the others working, 550 of 1000 done: the file in tenths, 6 coloured (the
        // most-fetched), blue where a connection works, green otherwise, the rest the track.
        val runs = barRuns(listOf(seg(0, 300, 300, false), seg(300, 500, 600, true), seg(600, 650, 900, true), seg(900, 900, 1000, true)), 1000u)
        val (d, h, t) = Triple(BarRun(100, BAR_DONE), BarRun(100, BAR_HEAD), BarRun(100, BAR_TRACK))
        assertEquals(listOf(d, d, d, d, d, t, h, t, t, t), runs)
        // Several connections each partly through their tenth: the coloured count still matches what's done.
        val spread = barRuns((0 until 10).map { seg(it * 100L, it * 100L + 55, it * 100L + 100, true) }, 1000u)
        assertEquals(6, spread.count { it.color != BAR_TRACK }) // 550 of 1000, rounded
        // Many connections: never more than the 10 segments Android 16 draws (11 and it draws a full bar).
        val many = barRuns((0 until 30).map { seg(it * 100L, it * 100L + 40, it * 100L + 100, it % 2 == 0) }, 3000u)
        assertTrue("$many", many.size == 10 && many.sumOf { it.length } == 1000)
    }

    /** Android 16's bar of segments on the phone: at most 10, green where fetched. */
    @Test fun oneDownloadsBarShowsItsSegments() {
        org.junit.Assume.assumeTrue(android.os.Build.VERSION.SDK_INT >= 36)
        model.setSettings(model.settings.value.copy(speedLimit = 200_000uL))
        addDirect("$L/slow.bin")
        waitUntil(120) { model.rows.value.single().downloaded > 6_000_000u && progress() != null }
        Thread.sleep(1200)
        fun segments(): List<Notification.ProgressStyle.Segment> {
            val style = Notification.Builder.recoverBuilder(ctx, progress()!!.notification).style
            assertTrue("style: $style", style is Notification.ProgressStyle)
            return (style as Notification.ProgressStyle).progressSegments
        }
        fun text(s: List<Notification.ProgressStyle.Segment>) = s.joinToString { "${it.length}:${Integer.toHexString(it.color)}" }
        val first = segments()
        assertTrue(text(first), first.size in 2..10 && first.any { it.color != BAR_TRACK })
        // A tenth turns green once fetched with no connection working in it. While every connection still works in
        // a tenth of its own, all the coloured ones are blue (flaky at a fixed point, 2026-12-02), so wait for one.
        var last = first
        waitUntil(70) { progress() != null && segments().also { last = it }.any { it.color == BAR_DONE } }
        assertTrue(text(last), last.size in 2..10)
    }

    @Test fun pauseAndStopAllInTheNotification() {
        val id = addDirect("$L/slow.bin")
        waitUntil { progress()?.notification?.title == "slow.bin" }
        assertEquals(listOf("Pause", "Stop all"), progress()!!.notification.buttons)
        progress()!!.notification.actions[0].actionIntent.send()
        waitUntil { model.rows.value.single { it.id == id }.status.isPaused }
        waitUntil { !Background.serviceRunning }

        model.resume(listOf(id))
        waitUntil { progress()?.notification?.title == "slow.bin" }
        model.startQueue()
        progress()!!.notification.actions[1].actionIntent.send()
        waitUntil { model.rows.value.single().status.isPaused && !model.core.queueRunning() }
        waitUntil { !Background.serviceRunning && progress() == null }
    }

    @Test fun tappingOneDownloadOpensItsDownloadScreen() {
        addDirect("$L/slow.bin")
        waitUntil { progress()?.notification?.title == "slow.bin" }
        progress()!!.notification.contentIntent.send()
        waitFor("Connections")
        rule.onNodeWithText("Info").assertIsDisplayed()
    }

    @Test fun twoFoldIntoOneWithPauseAllStopQueueAndTheList() {
        addDirect("$L/slow.bin")
        addDirect("$NR/test.bin")
        // The speed and time left once both have started.
        waitUntil(60) { progress()?.notification?.let { it.title?.startsWith("2 downloading · ") == true && it.text?.contains("left") == true } == true }
        val n = progress()!!.notification
        assertEquals(listOf("Pause all", "Stop queue"), n.buttons)
        assertTrue(n.text!!, n.text!!.matches(Regex("""[\d.]+ (KB|MB)/s · .+ left""")))
        // Its one bar (Android's own) is the phone's accent, blue as notification.png draws it: I approved the
        // system accent (design/reviews.md, 2026-12-02), so the notification sets no colour of its own.
        assertEquals("folded bar colour", Notification.COLOR_DEFAULT, n.color)
        // Tapping it opens the list, from wherever the app was.
        ctx.startActivity(Intent(ctx, MainActivity::class.java).setAction(MainActivity.ACTION_DOWNLOAD)
            .putExtra(MainActivity.EXTRA_ID, model.rows.value.first().id.toLong()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        waitFor("Connections")
        sendAndWaitResumed(n.contentIntent)
        waitUntil { shown(androidx.compose.ui.test.hasContentDescription("New download")) }
        rule.onNodeWithContentDescription("New download").assertIsDisplayed()
        // Stop Queue: the queue starts nothing more, running ones carry on.
        model.startQueue()
        waitUntil { model.core.queueRunning() }
        progress()!!.notification.actions[1].actionIntent.send()
        waitUntil { !model.core.queueRunning() }
        assertTrue(model.rows.value.all { it.status.isRunning })
        // Pause All pauses both, and the service goes.
        progress()!!.notification.actions[0].actionIntent.send()
        waitUntil { model.rows.value.all { it.status.isPaused } }
        waitUntil { !Background.serviceRunning && progress() == null }
    }

    @Test fun theQueueWaitingKeepsTheService() {
        model.core.setDownloadsAtOnce(1u)
        addDirect("$L/small.bin", start = false)
        addDirect("$L/slow.bin", start = false)
        model.startQueue()
        waitUntil { Background.serviceRunning }
        // small.bin finishes; slow.bin follows without the service stopping in between.
        waitUntil { model.rows.value.any { it.name == "slow.bin" && it.status.isRunning } }
        assertTrue(Background.serviceRunning)
        model.stopAll()
        waitUntil { !Background.serviceRunning }
    }

    /** Reviewer: a finished download deleted and put back with Undo isn't a new finish. */
    @Test fun undoAfterDeleteSaysNoFinished() {
        val id = addDirect("$L/small.bin")
        waitUntil { finished().isNotEmpty() }
        nm.cancelAll()
        model.deleteNow(listOf(id), files = false)
        Thread.sleep(1200)
        model.undoDelete()
        waitUntil { model.rows.value.any { it.id == id || it.name == "small.bin" } }
        Thread.sleep(1500)
        assertEquals(emptyList<StatusBarNotification>(), finished())
    }

    @Test fun quitStopsTheService() {
        addDirect("$L/slow.bin")
        waitUntil { Background.serviceRunning && progress() != null }
        model.quit()
        waitUntil { !Background.serviceRunning && progress() == null }
    }

    @Test fun finishedWithOpenUnlessTurnedOff() {
        val id = addDirect("$L/small.bin")
        waitUntil { finished().isNotEmpty() }
        val n = finished().single().notification
        assertEquals("Finished: small.bin", n.title)
        assertEquals("4.2 MB · in files", n.text)
        assertEquals(listOf("Open"), n.buttons)
        assertEquals(R.drawable.ic_notification, n.smallIcon.resId)
        assertTrue(n.actions[0].actionIntent.isActivity)
        // Open shows the file in the app the phone uses for its kind.
        val open = openIntent(ctx, model.rows.value.single { it.id == id }.path!!)
        assertEquals(Intent.ACTION_VIEW, (open.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java) ?: open).action)
        // Tapping it opens its Download screen.
        n.contentIntent.send()
        waitFor("Connections")
        waitUntil { !Background.serviceRunning }

        model.setSettings(model.settings.value.copy(notifyWhenFinished = false))
        nm.cancelAll()
        addDirect("$L/sum.bin")
        waitUntil { model.rows.value.all { it.status.isFinished } }
        Thread.sleep(1500)
        assertEquals(emptyList<StatusBarNotification>(), finished())
    }
}
