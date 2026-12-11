package com.herbertcisneros.herbsdownloadmanager

import android.content.Intent
import android.os.ParcelFileDescriptor
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.FixMethodOrder
import org.junit.Test
import org.junit.runners.MethodSorters
import java.text.SimpleDateFormat
import java.time.LocalDateTime
import java.time.ZoneId
import java.util.Date
import java.util.Locale

/**
 * The scheduler's exact alarm (spec Part III §11.1, enhancements.d/mb15-android-exact-scheduler.md): when it is set,
 * read back from Android's own alarm list (`dumpsys alarm`), and the queue starting at its minute while the phone dozes.
 * The first test runs while Alarms & reminders may still be refused (a fresh install); the rest allow it.
 */
@FixMethodOrder(MethodSorters.NAME_ASCENDING)
class ScheduleAlarmTest : Base() {
    private val zone = ZoneId.of("Europe/Berlin")
    private fun ms(text: String) = LocalDateTime.parse(text).atZone(zone).toInstant().toEpochMilli()
    private val every = List(7) { true }

    private fun shell(command: String): String = InstrumentationRegistry.getInstrumentation().uiAutomation
        .executeShellCommand(command).use { ParcelFileDescriptor.AutoCloseInputStream(it).readBytes().decodeToString() }

    /**
     * The line of our alarm's tag among the alarms waiting ("tag=*walarm*:…" on a line of its own, its type on the next):
     * the list also keeps a history ("Snapshot: type=RTC_WAKEUP tag=…") of alarms already gone.
     */
    private fun liveTag(lines: List<String>) = lines.indices.firstOrNull { i ->
        lines[i].trim() == "tag=*walarm*:${ScheduleAlarms.FIRE}" && lines.getOrNull(i + 1)?.trim()?.startsWith("type=") == true
    } ?: -1

    /** Our alarm in Android's list: the line after its tag ("type=RTC_WAKEUP origWhen=… window=0 …"), or null. */
    private fun alarmLine(): String? {
        val lines = shell("dumpsys alarm").lines()
        val i = liveTag(lines)
        return if (i < 0) null else lines.getOrNull(i + 1)
    }

    /** When our alarm goes off (ms since 1970), from the line before its tag ("Alarm{… type 0 origWhen 1765… …}"). */
    private fun alarmAt(): Long? {
        val lines = shell("dumpsys alarm").lines()
        val i = liveTag(lines)
        return if (i < 1) null else Regex("""origWhen (\d+)""").find(lines[i - 1])?.groupValues?.get(1)?.toLong()
    }

    private fun exact(line: String) = Regex("""window=(-?\d+)""").find(line)?.groupValues?.get(1) == "0"

    private fun minutesOf(at: Long) = Date(at).let { SimpleDateFormat("HH:mm", Locale.ROOT).format(it) }
        .split(":").let { (h, m) -> h.toInt() * 60 + m.toInt() }

    private fun allowExact() {
        shell("appops set ${ctx.packageName} SCHEDULE_EXACT_ALARM allow")
        waitUntil(10) { ScheduleAlarms.exactAllowed(ctx) }
    }

    @Test fun aWithoutAlarmsAndRemindersTheAlarmIsInexactUntilItIsAllowed() {
        ScheduleAlarms.follow(model)
        model.setSettings(model.settings.value.copy(scheduleStart = 60u, scheduleStop = null))
        waitUntil(10) { alarmLine() != null }
        if (!ScheduleAlarms.exactAllowed(ctx)) {
            assertFalse("inexact without Alarms & reminders: ${alarmLine()}", exact(alarmLine()!!))
            // Allowing it sends SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED, and the alarm is set again, exact.
            allowExact()
        } else {
            println("ScheduleAlarmTest: Alarms & reminders was already allowed (an earlier run); its inexact half is skipped")
        }
        waitUntil(15) { alarmLine()?.let(::exact) == true }
    }

    @Test fun bTheNextEventIsTheCoresStartOrStop() {
        val t = ScheduleAlarms.Times(start = 60, stop = 7 * 60, days = every)
        // 2026-12-08 is a Tuesday.
        assertEquals(ScheduleAlarms.Alarm(ms("2026-12-09T01:00"), true), ScheduleAlarms.next(t, ms("2026-12-08T12:00"), zone))
        assertEquals(ScheduleAlarms.Alarm(ms("2026-12-08T07:00"), false), ScheduleAlarms.next(t, ms("2026-12-08T03:00"), zone))
        // Overnight, Monday only: Monday's start at 23:00, and its stop on Tuesday at 07:00.
        val monday = ScheduleAlarms.Times(23 * 60, 7 * 60, listOf(true) + List(6) { false })
        assertEquals(ScheduleAlarms.Alarm(ms("2026-12-14T23:00"), true), ScheduleAlarms.next(monday, ms("2026-12-08T12:00"), zone))
        assertEquals(ScheduleAlarms.Alarm(ms("2026-12-15T07:00"), false), ScheduleAlarms.next(monday, ms("2026-12-15T00:30"), zone))
        // A stop alone falls on its own day.
        assertEquals(ScheduleAlarms.Alarm(ms("2026-12-08T22:00"), false),
            ScheduleAlarms.next(ScheduleAlarms.Times(null, 22 * 60, every), ms("2026-12-08T12:00"), zone))
        // The clock skips 02:00 to 03:00 on 2026-03-29: 02:30 is an hour later.
        assertEquals(ms("2026-03-29T03:30"), ScheduleAlarms.next(ScheduleAlarms.Times(150, null, every), ms("2026-03-29T00:00"), zone)!!.at)
        // What the queue should be doing: the latest start or stop.
        assertEquals(ScheduleAlarms.Alarm(ms("2026-12-08T07:00"), false), ScheduleAlarms.last(t, ms("2026-12-08T12:00"), zone))
        assertEquals(ScheduleAlarms.Alarm(ms("2026-12-14T23:00"), true), ScheduleAlarms.last(monday, ms("2026-12-15T06:59"), zone))
        assertNull(ScheduleAlarms.next(ScheduleAlarms.Times(null, null, every), ms("2026-12-08T12:00"), zone))
        assertNull(ScheduleAlarms.next(ScheduleAlarms.Times(60, null, List(7) { false }), ms("2026-12-08T12:00"), zone))
    }

    @Test fun cTheAlarmFollowsTheScheduleAndGoesWhenItIsOff() {
        allowExact()
        ScheduleAlarms.follow(model)
        val start = (minutesOf(System.currentTimeMillis()) + 120) % (24 * 60)
        model.setSettings(model.settings.value.copy(scheduleStart = start.toUInt(), scheduleStop = null))
        val expected = ScheduleAlarms.next(ScheduleAlarms.timesOf(model.settings.value), System.currentTimeMillis())!!.at
        waitUntil(10) { alarmAt() == expected }
        assertTrue("exact once allowed: ${alarmLine()}", exact(alarmLine()!!))
        model.setSettings(model.settings.value.copy(scheduleStart = null))
        waitUntil(10) { alarmLine() == null }
    }

    @Test fun dAfterARestartOrAnUpdateTheAlarmIsSetAgain() {
        allowExact()
        // Android hands both to the receiver (as it does after the phone restarts and the app is updated).
        for (action in listOf(Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED)) {
            val found = ctx.packageManager.queryBroadcastReceivers(Intent(action).setPackage(ctx.packageName), 0)
            assertTrue("$action reaches ScheduleAlarmReceiver", found.any { it.activityInfo.name.endsWith(".ScheduleAlarmReceiver") })
        }
        val at = ScheduleAlarms.set(ctx, ScheduleAlarms.Times(3 * 60, null, every))!!.at
        waitUntil(10) { alarmAt() == at }
        // A restart: Android has forgotten every alarm, and the app isn't running.
        ctx.getSystemService(android.app.AlarmManager::class.java).cancel(ScheduleAlarms.pending(ctx, true))
        waitUntil(10) { alarmLine() == null }
        ScheduleAlarmReceiver().onReceive(ctx, Intent(Intent.ACTION_BOOT_COMPLETED))
        waitUntil(10) { alarmAt() == at }
        ScheduleAlarms.set(ctx, ScheduleAlarms.Times(null, null, every))
        waitUntil(10) { alarmLine() == null }
    }

    /**
     * The next alarm clock (any app's: `dumpsys alarm`'s "Next wake from idle") when it is within min_time_to_alarm
     * (an hour on the Pixel), as "com.google.android.deskclock in 42 min"; null otherwise. Android won't doze deeply
     * that close to one, and on Android 16 the shell can't lower the constant (device_config's allowlist).
     */
    private fun alarmClockTooSoon(): String? {
        val next = Regex("""Next wake from idle: Alarm\{\S+ type \d+ origWhen -?\d+ whenElapsed (\d+) ([^}\s]+)\}""")
            .find(shell("dumpsys alarm")) ?: return null
        val min = Regex("""min_time_to_alarm=\+?(\S+)""").find(shell("dumpsys deviceidle"))?.groupValues?.get(1) ?: return null
        val unit = mapOf("d" to 86_400_000L, "h" to 3_600_000L, "m" to 60_000L, "s" to 1_000L, "ms" to 1L)
        val minMs = Regex("""(\d+)(ms|d|h|m|s)""").findAll(min).sumOf { it.groupValues[1].toLong() * unit.getValue(it.groupValues[2]) }
        val left = next.groupValues[1].toLong() - android.os.SystemClock.elapsedRealtime()
        return if (left < minMs) "${next.groupValues[2]} in ${left / 60_000} min" else null
    }

    @Test fun eTheQueueStartsAtItsMinuteWhileThePhoneDozes() {
        // The phone's own Clock alarm, due within the hour, kept it from dozing (the main guard at 4b0976b, 2026-12-11):
        // no test can doze then, so it is skipped and says why.
        alarmClockTooSoon()?.let { org.junit.Assume.assumeTrue("Android won't doze deeply this close to an alarm clock: $it", false) }
        allowExact()
        ScheduleAlarms.follow(model)
        val now = System.currentTimeMillis()
        // The next minute, or the one after when it's under 25 seconds away.
        val target = (now / 60_000 + if (60_000 - now % 60_000 < 25_000) 2 else 1) * 60_000
        val start = minutesOf(target)
        ScheduleAlarms.firedAt = 0
        model.setSettings(model.settings.value.copy(scheduleStart = start.toUInt(), scheduleStop = null))
        waitUntil(10) { alarmLine()?.let(::exact) == true }
        assertFalse(model.core.queueRunning())
        try {
            shell("dumpsys battery unplug")
            assertTrue(shell("dumpsys deviceidle force-idle"), shell("dumpsys deviceidle get deep").trim() == "IDLE")
            waitUntil(150) { ScheduleAlarms.firedAt >= target }
        } finally {
            shell("dumpsys deviceidle unforce")
            shell("dumpsys battery reset")
        }
        assertTrue("on its minute: ${ScheduleAlarms.firedAt - target} ms late", ScheduleAlarms.firedAt - target < 15_000)
        waitUntil(10) { model.core.queueRunning() }
        // The next alarm, tomorrow at the same minute.
        waitUntil(10) { alarmAt() == ScheduleAlarms.next(ScheduleAlarms.timesOf(model.settings.value), target)!!.at }
        model.setSettings(model.settings.value.copy(scheduleStart = null))
    }

    @Test fun fOffWifiUnderOnlyOnWifiTheQueueStartsAndItsDownloadsWait() {
        model.setOnlyWifi(true)
        model.networkChanged(false)
        addDirect("$L/slow.bin", start = false)
        // A start that has just come (the core counts a new schedule from now, so the receiver makes it).
        model.setSettings(model.settings.value.copy(scheduleStart = minutesOf(System.currentTimeMillis()).toUInt(), scheduleStop = null))
        ScheduleAlarms.fired(ctx, start = true)
        Thread.sleep(2_000)
        assertFalse("waits off Wi-Fi: ${model.rows.value.single().status}", model.rows.value.single().status.isRunning)
        // Back on Wi-Fi the queue the alarm started goes on, and so does its download.
        model.networkChanged(true)
        waitUntil { model.core.queueRunning() && model.rows.value.single().status.isRunning }
        assertNotNull(model.queueText.value)
        model.stopAll()
        model.stopQueue()
    }

    @Test fun gAStartAlarmDeliveredAfterItsStopLeavesTheQueueOff() {
        // An inexact alarm, late: its start and then its stop have both passed (each a minute or two ago).
        val now = System.currentTimeMillis()
        val minute = minutesOf(now)
        model.setSettings(model.settings.value.copy(scheduleStart = ((minute + 24 * 60 - 2) % (24 * 60)).toUInt(),
            scheduleStop = ((minute + 24 * 60 - 1) % (24 * 60)).toUInt()))
        ScheduleAlarms.fired(ctx, start = true)
        assertFalse("the queue stays off after its stop", model.core.queueRunning())
        model.setSettings(model.settings.value.copy(scheduleStart = null, scheduleStop = null))
    }
}
