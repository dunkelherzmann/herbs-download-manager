package com.herbertcisneros.herbsdownloadmanager

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.Settings as AndroidSettings
import android.util.Log
import com.herbertcisneros.herbsdownloadmanager.core.Settings
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime

/**
 * The scheduler's start and stop times (§11.1 Q1, Q2) as one AlarmManager alarm at a time, so the queue starts and stops
 * at its minute while the app is closed or the phone dozes (spec Part III §11.1). The core fires the events itself
 * while the app runs; the alarm wakes the phone and the app for them. With Alarms & reminders allowed the alarm is exact
 * (`setExactAndAllowWhileIdle`); without, inexact, and Android may deliver it up to an hour late.
 *
 * The schedule is kept here as well (`schedule-alarm` preferences), so a restart sets the alarm again without opening the
 * list: opening it would start the downloads marked to go on at the next launch.
 */
object ScheduleAlarms {
    const val FIRE = "com.herbertcisneros.herbsdownloadmanager.SCHEDULE_ALARM"
    const val EXTRA_START = "start"
    private const val PREFS = "schedule-alarm"

    /** When the alarm last went off (ms since 1970; 0: not since the app started), for the tests. */
    @Volatile var firedAt = 0L

    /** The scheduler's times: minutes after midnight (null: off) and the chosen days, Monday first. */
    data class Times(val start: Int?, val stop: Int?, val days: List<Boolean>)

    /** One alarm: when (ms since 1970) and whether it starts (else stops) the queue. */
    data class Alarm(val at: Long, val start: Boolean)

    fun timesOf(s: Settings) = Times(s.scheduleStart?.toInt(), s.scheduleStop?.toInt(), s.scheduleDays.ifEmpty { List(7) { true } })

    /**
     * The starts and stops from the day before `now` to a week after, as the core reckons them (`Schedule::events_of`):
     * a chosen day's start, and its stop the same day, or the next day when it isn't after the start. A time the clock
     * skips is an hour later.
     */
    private fun events(t: Times, now: Long, zone: ZoneId): List<Alarm> {
        if ((t.start == null && t.stop == null) || t.days.none { it }) return emptyList()
        fun at(day: LocalDate, minutes: Int) = ZonedDateTime.of(day, LocalTime.of(minutes / 60, minutes % 60), zone).toInstant().toEpochMilli()
        val today = Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
        return (-8L..8L).flatMap { i ->
            val day = today.plusDays(i)
            if (!t.days.getOrElse(day.dayOfWeek.value - 1) { true }) return@flatMap emptyList()
            val overnight = t.start != null && t.stop != null && t.stop <= t.start
            listOfNotNull(
                t.start?.let { Alarm(at(day, it), true) },
                t.stop?.let { Alarm(at(if (overnight) day.plusDays(1) else day, it), false) },
            )
        }
    }

    /** The first start or stop after `now` (`Schedule::next_event`). */
    fun next(t: Times, now: Long, zone: ZoneId = ZoneId.systemDefault()): Alarm? =
        events(t, now, zone).filter { it.at > now }.minByOrNull { it.at }

    /** The latest start or stop no later than `now`: what the queue should be doing (`Schedule::last_event`). */
    fun last(t: Times, now: Long, zone: ZoneId = ZoneId.systemDefault()): Alarm? =
        events(t, now, zone).filter { it.at <= now }.maxByOrNull { it.at }

    /** Whether Android lets the app set exact alarms (Alarms & reminders; always before Android 12). */
    fun exactAllowed(ctx: Context): Boolean =
        Build.VERSION.SDK_INT < 31 || ctx.getSystemService(AlarmManager::class.java).canScheduleExactAlarms()

    /** Android's Alarms & reminders page for this app (Settings ▸ Scheduler's Allow…). */
    fun allowIntent(ctx: Context): Intent =
        if (Build.VERSION.SDK_INT >= 31) Intent(AndroidSettings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, android.net.Uri.parse("package:${ctx.packageName}"))
        else Intent(AndroidSettings.ACTION_APPLICATION_DETAILS_SETTINGS, android.net.Uri.parse("package:${ctx.packageName}"))

    /** Sets the alarm again each time the scheduler's times change in the model's settings (the first reading too). */
    fun follow(model: AppModel) {
        model.scope.launch(Dispatchers.Default) {
            model.settings.map { timesOf(it) }.distinctUntilChanged().collect { set(model.ctx, it) }
        }
    }

    /** Keeps `t` and sets the alarm for its next event, or cancels it when the scheduler is off. Returns the alarm set. */
    fun set(ctx: Context, t: Times, now: Long = System.currentTimeMillis()): Alarm? {
        keep(ctx, t)
        val am = ctx.getSystemService(AlarmManager::class.java)
        val alarm = next(t, now)
        if (alarm == null) {
            am.cancel(pending(ctx, true))
            return null
        }
        val pi = pending(ctx, alarm.start)
        try {
            if (exactAllowed(ctx)) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alarm.at, pi)
            else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alarm.at, pi)
        } catch (e: SecurityException) {
            // Alarms & reminders taken back between the check and the call.
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alarm.at, pi)
        }
        return alarm
    }

    /** Sets the alarm from the kept schedule, without opening the list (after a restart, an update, a clock change). */
    fun setAgain(ctx: Context) = set(ctx, kept(ctx))

    /** The alarm's intent; one at a time, so a new one replaces the last. */
    fun pending(ctx: Context, start: Boolean): PendingIntent = PendingIntent.getBroadcast(
        ctx, 0, Intent(ctx, ScheduleAlarmReceiver::class.java).setAction(FIRE).putExtra(EXTRA_START, start),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )

    private fun keep(ctx: Context, t: Times) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putInt("start", t.start ?: -1).putInt("stop", t.stop ?: -1)
            .putString("days", t.days.joinToString("") { if (it) "1" else "0" }).apply()
    }

    fun kept(ctx: Context): Times {
        val p = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val days = p.getString("days", null)?.map { it == '1' }?.takeIf { it.size == 7 } ?: List(7) { true }
        return Times(p.getInt("start", -1).takeIf { it >= 0 }, p.getInt("stop", -1).takeIf { it >= 0 }, days)
    }

    /**
     * The alarm went off: the list is opened (in a new process its first look at the schedule fires the event) and the
     * core's next looks given a moment. A start the core didn't make (a list that had never saved when it last looked)
     * is made here, unless a stop has come since (an inexact alarm delivered late). Its downloads go through the
     * download service, and under Only on Wi-Fi off Wi-Fi they wait.
     */
    fun fired(ctx: Context, start: Boolean, now: Long = System.currentTimeMillis()) {
        firedAt = now
        val model = AppModel.get(ctx)
        if (start) {
            val until = System.currentTimeMillis() + 3_000
            while (!model.core.queueRunning() && System.currentTimeMillis() < until) Thread.sleep(200)
            if (!model.core.queueRunning() && last(timesOf(model.settings.value), now)?.start == true) model.core.startQueue()
            // Only on Wi-Fi: off Wi-Fi the rule stops the queue again and remembers it, so its downloads wait. In a new
            // process Android says which network it is a moment after the list opens.
            val known = System.currentTimeMillis() + 2_000
            while (model.onWifi.value == null && System.currentTimeMillis() < known) Thread.sleep(100)
            model.onWifi.value?.let { model.networkChanged(it) }
        }
        model.refresh()
        set(ctx, timesOf(model.settings.value))
    }
}

/**
 * The alarm, and what makes Android forget alarms: a restart, an update of the app, a change of the clock or time zone,
 * and Alarms & reminders being allowed (the inexact alarm becomes exact).
 */
class ScheduleAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        // Null when called outside a broadcast (a test's direct call).
        val done: PendingResult? = goAsync()
        Thread {
            try {
                when (intent.action) {
                    ScheduleAlarms.FIRE -> ScheduleAlarms.fired(ctx, intent.getBooleanExtra(ScheduleAlarms.EXTRA_START, true))
                    else -> ScheduleAlarms.setAgain(ctx)
                }
            } catch (e: Exception) {
                Log.w("hdm", "the scheduler's alarm: $e")
            } finally {
                done?.finish()
            }
        }.start()
    }
}
