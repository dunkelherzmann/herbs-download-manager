package com.dnklhrzmnn.herbsdownloadmanager

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.provider.Settings
import android.util.Log
import android.widget.RemoteViews
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadRow
import com.dnklhrzmnn.herbsdownloadmanager.core.DownloadStatus
import com.dnklhrzmnn.herbsdownloadmanager.core.SegmentInfo
import com.dnklhrzmnn.herbsdownloadmanager.core.bytesText
import com.dnklhrzmnn.herbsdownloadmanager.core.speedText
import com.dnklhrzmnn.herbsdownloadmanager.ui.fileUri
import com.dnklhrzmnn.herbsdownloadmanager.ui.mimeOf
import java.io.File

/** One line of the folded notification: a file and its own percentage (null while its size isn't known). */
data class ShadeLine(val name: String, val percent: Int?)

/**
 * What the progress notification shows (layout.md, Notifications): one download (`one` is its id) or several folded
 * into one. `header` follows "Herb's DM" at the top; `percent` fills the bar (null: a size isn't known).
 */
data class Shade(
    val one: ULong?, val header: String?, val title: String, val text: String, val percent: Int?,
    val lines: List<ShadeLine>, val buttons: List<String>,
)

private fun percentOf(done: ULong, all: ULong): Int? =
    if (all == 0uL) null else (done.toDouble() * 100 / all.toDouble()).toInt().coerceIn(0, 100)

/**
 * The notification's figures from the running rows. Several fold into one: the percentage is bytes done over bytes in
 * all (rows of unknown size left out), the speed is the sum, the time left that of the download that finishes last.
 * With nothing running, "Waiting for Wi-Fi" while Only on Wi-Fi holds downloads back (`held`); null when nothing runs
 * and the queue isn't running.
 */
fun shadeOf(rows: List<DownloadRow>, queueText: String?, held: Boolean = false): Shade? {
    val running = rows.filter { it.status.isRunning }
    val known = running.filter { it.size != null }
    val percent = if (known.isEmpty()) null else percentOf(known.sumOf { it.downloaded }, known.sumOf { it.size!! })
    val left = running.filter { it.timeLeft != null }.maxByOrNull { it.timeLeft!! }
        ?.timeLeftText?.takeIf { it.isNotEmpty() }?.let { t("notification.timeLeft", "time" to it) }
    // Only unpacking (the rows are finished): the archive and "Unpacking 45%", so the service has something to say.
    val unpacking = rows.filter { it.unpackPercent != null }
    if (running.isEmpty() && unpacking.isNotEmpty()) {
        val p = unpacking.sumOf { it.unpackPercent!!.toInt() } / unpacking.size
        return if (unpacking.size == 1) Shade(null, null, unpacking[0].name, unpacking[0].statusText, p, emptyList(), emptyList())
        else Shade(null, null, t("unpack.progress", "percent" to p), "", p, unpacking.map { ShadeLine(it.name, it.unpackPercent!!.toInt()) }, emptyList())
    }
    return when (running.size) {
        0 -> queueText?.let { Shade(null, null, it, "", null, emptyList(), listOf(t("notification.stopQueue"))) }
            ?: if (held) Shade(null, null, t("model.waitingForWifi"), "", null, emptyList(), emptyList()) else null
        1 -> running[0].let { r ->
            Shade(r.id, speedText(r.speed).ifEmpty { null }, r.name, listOfNotNull(r.sizeText, left).joinToString(" · "),
                percent, emptyList(), listOf(t("notification.pause"), t("notification.stopAll")))
        }
        else -> Shade(
            null, queueText,
            if (percent != null) t("notification.downloadingPercent", "n" to running.size, "percent" to percent) else t("notification.downloading", "n" to running.size),
            listOfNotNull(speedText(running.sumOf { it.speed }).ifEmpty { null }, left).joinToString(" · "), percent,
            running.map { r -> ShadeLine(r.name, r.size?.let { percentOf(r.downloaded, it) }) }, listOf(t("notification.pauseAll"), t("notification.stopQueue")),
        )
    }
}

/** One run of the notification's bar of segments: its length in thousandths of the file, and its colour. */
data class BarRun(val length: Int, val color: Int)

/** Finished green, the accent blue where a connection works, and the track (the app's bar of segments). */
const val BAR_DONE = 0xFF2E9E4F.toInt()
const val BAR_HEAD = 0xFF2F6FDE.toInt()
const val BAR_TRACK = 0x60808080 // translucent: a light track on a light card, a dark one on a dark card

/**
 * Android 16's bar of segments, as the mockup draws it: the file in 10 equal parts, as many coloured as tenths are done
 * (rounded), the most-fetched ones: blue where a connection works now, green otherwise; the rest the track. So the
 * coloured length is what's done, to a tenth. Android 16 draws at most 10 segments (11 or more and it draws one full
 * bar, as if done: seen on the emulator, 2026-12-02). Empty without segments (not started, size unknown).
 */
fun barRuns(segments: List<SegmentInfo>, size: ULong): List<BarRun> {
    val total = size.toDouble()
    if (segments.isEmpty() || total <= 0) return emptyList()
    val parts = 10
    val done = DoubleArray(parts)
    val working = BooleanArray(parts)
    for (b in 0 until parts) {
        val from = total * b / parts
        val to = total * (b + 1) / parts
        done[b] = segments.sumOf { s -> maxOf(0.0, minOf(minOf(s.pos.toDouble(), s.end.toDouble()), to) - maxOf(s.start.toDouble(), from)) }
        working[b] = segments.any { it.active && it.pos < it.end && it.pos.toDouble() >= from && it.pos.toDouble() < to }
    }
    val coloured = Math.round(done.sum() / total * parts).toInt().coerceIn(0, parts)
    val chosen = (0 until parts).sortedByDescending { done[it] }.take(coloured).toSet()
    return (0 until parts).map { b ->
        val length = (b + 1) * 1000 / parts - b * 1000 / parts
        BarRun(length, if (b !in chosen) BAR_TRACK else if (working[b]) BAR_HEAD else BAR_DONE)
    }
}

/**
 * The service runs while anything downloads, while the queue runs with downloads waiting, and while Only on Wi-Fi holds
 * downloads back (`held`): Android 12 and later refuse to start it from the background when Wi-Fi comes back.
 */
fun needsService(rows: List<DownloadRow>, queueRunning: Boolean, held: Boolean = false): Boolean =
    held || rows.any { it.status.isRunning || it.unpackPercent != null } || (queueRunning && rows.any { it.status.isWaiting })

/** One network Android knows of: whether it's the default (what downloads use), Wi-Fi or Ethernet, a VPN, validated. */
data class Net(val isDefault: Boolean, val wifi: Boolean, val vpn: Boolean, val validated: Boolean)

/**
 * Whether downloads would go over Wi-Fi: the default network is a Wi-Fi (or Ethernet), with or without internet (a
 * home network with only a NAS: dunkelherzmann, "Allow LAN-only Wi-Fi"). A Wi-Fi without internet beside mobile data isn't:
 * Android makes mobile data the default and sends the traffic over it. Under a VPN the default is the VPN, so the
 * network beneath it counts: a Wi-Fi that reaches the internet (Android prefers it to mobile data), or a Wi-Fi with no
 * mobile data beside it.
 */
fun onWifiNow(nets: List<Net>): Boolean {
    val default = nets.firstOrNull { it.isDefault } ?: return false
    if (!default.vpn) return default.wifi
    val beneath = nets.filter { !it.vpn }
    return beneath.any { it.wifi && it.validated } || (beneath.isNotEmpty() && beneath.all { it.wifi })
}

/** Android's notification settings for this app: the way back after "Don't allow". */
fun notificationSettingsIntent(ctx: Context): Intent =
    Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

/**
 * What the first add asks for: showing notifications (Android 13 and later), and saving into Download (Android 10 and
 * earlier; later versions let an app write its own files there without asking).
 */
fun permissionsFor(sdk: Int): List<String> = when {
    sdk >= 33 -> listOf(Manifest.permission.POST_NOTIFICATIONS)
    sdk <= 29 -> listOf(Manifest.permission.WRITE_EXTERNAL_STORAGE)
    else -> emptyList()
}

/** Open: the file in the app the phone uses for its kind, or Android's chooser (which says when no app opens it). */
fun openIntent(ctx: Context, path: String): Intent {
    val view = Intent(Intent.ACTION_VIEW).setDataAndType(fileUri(ctx, path), mimeOf(path))
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    return if (view.resolveActivity(ctx.packageManager) != null) view else Intent.createChooser(view, null)
}

/**
 * The foreground service that keeps the process (and so the downloads) going while the app is out of sight. Its type
 * is specialUse: dataSync is stopped after 6 hours. [Background] starts and stops it and keeps its notification.
 */
class DownloadService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Android stops an app whose foreground service doesn't call startForeground soon after it's started.
        val type = if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE else 0
        if (Build.VERSION.SDK_INT >= 29) startForeground(Background.PROGRESS_ID, Background.progress(this), type)
        else startForeground(Background.PROGRESS_ID, Background.progress(this))
        Background.started(this)
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        Background.destroyed(this)
        super.onDestroy()
    }

    fun end() {
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }
}

/** The notification's buttons (Pause, Stop All, Pause All, Stop Queue). */
class ShadeActions : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        val model = AppModel.get(ctx)
        when (intent.action) {
            Background.PAUSE -> model.pause(listOf(intent.getLongExtra(MainActivity.EXTRA_ID, -1).toULong()))
            Background.STOP_ALL -> model.stopAll()
            Background.STOP_QUEUE -> model.stopQueue()
        }
    }
}

/**
 * The downloads outside the app: starts [DownloadService] while it's needed, keeps its progress notification, and
 * says "Finished: name" with Open (unless Settings ▸ When a download finishes is off). [AppModel] calls [update]
 * after each reading of the list.
 */
object Background {
    const val PROGRESS_ID = 1
    /** Default importance, without sound: a quiet (low) channel puts it folded under "Silent", below Finished. */
    const val PROGRESS_CHANNEL = "downloads"
    const val FINISHED_CHANNEL = "finished"
    /** A Finished notice's extra: the file its Open opens (the row's path when it read Finished, its last place, §21). */
    const val EXTRA_OPEN_PATH = "com.dnklhrzmnn.herbsdownloadmanager.OPEN_PATH"
    const val FAILED_CHANNEL = "failed"
    /** Finished and failed notices: one group with a summary (without one Android mutes some of them). */
    const val DONE_GROUP = "finished"
    const val PAUSE = "com.dnklhrzmnn.herbsdownloadmanager.PAUSE"
    const val STOP_ALL = "com.dnklhrzmnn.herbsdownloadmanager.STOP_ALL"
    const val STOP_QUEUE = "com.dnklhrzmnn.herbsdownloadmanager.STOP_QUEUE"
    private const val FINISHED_TAG = "finished"
    private const val FAILED_TAG = "failed"
    private const val SUMMARY_TAG = "summary"

    /** Whether the app may show notifications (Android's switch, or the answer to the first add's question). */
    val systemNotificationsOn: (Context) -> Boolean = { it.getSystemService(NotificationManager::class.java).areNotificationsEnabled() }
    /** Tests say notifications are off with this (revoking the permission would end the test's process). */
    @Volatile var notificationsOn: (Context) -> Boolean = systemNotificationsOn

    private var service: DownloadService? = null
    private var wanted = false
    /** When the last start was refused (Android refuses one while the app is out of sight): tried again 10 s later. */
    private var refusedAt = 0L
    private var shade: Shade? = null
    /** False when pausing the one download means starting over: Pause then asks first, in the app. */
    private var resumable = true
    /** What the notification shows now: the figures and the bar's parts (either changing re-posts it). */
    private var shown: Pair<Shade?, List<BarRun>>? = null
    /** The one download's ranges and size, for its bar of segments. */
    private var segments: List<SegmentInfo> = emptyList()
    private var size: ULong? = null
    /** Downloads seen not finished: only these say "Finished" when they finish (Undo or a restore brings back old ones). */
    private val unfinished = mutableSetOf<ULong>()
    /** Downloads seen not failed: only these say "Failed" when they fail. */
    private val unfailed = mutableSetOf<ULong>()
    /**
     * Every download seen in this list, and when it was first read (seconds): one never seen, added since, is new, so
     * it says "Failed" or "Finished" even when it got there before any reading (a 404 at once). A restored one was
     * seen, or was added before.
     */
    private val seen = mutableSetOf<ULong>()
    private var since = 0uL
    private fun isNew(r: DownloadRow) = r.id !in seen && r.added >= since
    /** While anything downloads: the CPU kept awake and Wi-Fi out of power saving (a screen-off download slows without). */
    private var wake: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null
    private var forModel: AppModel? = null

    val serviceRunning: Boolean get() = synchronized(this) { service != null }
    val locksHeld: Boolean get() = synchronized(this) { wake?.isHeld == true }

    private fun nm(ctx: Context) = ctx.getSystemService(NotificationManager::class.java)

    private fun channels(ctx: Context) {
        val nm = nm(ctx)
        // Made again when the language changed since: creating an existing channel only updates its name and description.
        if (nm.getNotificationChannel(PROGRESS_CHANNEL)?.name != t("notification.channel.progress")) nm.createNotificationChannel(
            NotificationChannel(PROGRESS_CHANNEL, t("notification.channel.progress"), NotificationManager.IMPORTANCE_DEFAULT).apply {
                description = t("notification.channel.progressDescription")
                setShowBadge(false)
                setSound(null, null)
                enableVibration(false)
            },
        )
        if (nm.getNotificationChannel(FINISHED_CHANNEL)?.name != t("notification.channel.finished")) nm.createNotificationChannel(
            NotificationChannel(FINISHED_CHANNEL, t("notification.channel.finished"), NotificationManager.IMPORTANCE_DEFAULT)
                .apply { description = t("notification.channel.finishedDescription") },
        )
        if (nm.getNotificationChannel(FAILED_CHANNEL)?.name != t("notification.channel.failed")) nm.createNotificationChannel(
            NotificationChannel(FAILED_CHANNEL, t("notification.channel.failed"), NotificationManager.IMPORTANCE_DEFAULT)
                .apply { description = t("notification.channel.failedDescription") },
        )
    }

    /**
     * After each reading of the list: the service on or off, its notification, a "Finished" per new finish and a
     * "Failed" per new failure, and the locks. `held`: Only on Wi-Fi holds downloads back.
     */
    fun update(ctx: Context, model: AppModel, rows: List<DownloadRow>, queueRunning: Boolean, queueText: String?, held: Boolean = false) {
        synchronized(this) {
            if (forModel !== model) {
                forModel = model; unfinished.clear(); unfailed.clear()
                seen.clear(); seen += rows.map { it.id }; since = (System.currentTimeMillis() / 1000).toULong()
            }
            announceFinished(ctx, model, rows)
            announceFailed(ctx, rows)
            announceUnpackFailed(ctx, model, rows)
            seen += rows.map { it.id }
            locks(ctx, rows.any { it.status.isRunning })
            shade = shadeOf(rows, queueText, held)
            val one = shade?.one?.let { id -> rows.firstOrNull { it.id == id } }
            resumable = one?.resumable ?: true
            segments = one?.let { model.segments.value[it.id] }.orEmpty()
            size = one?.size
            wanted = needsService(rows, queueRunning, held)
            val s = service
            when {
                wanted && s != null -> (shade to barRuns(segments, size ?: 0uL)).let { now ->
                    if (now != shown) { shown = now; nm(ctx).notify(PROGRESS_ID, progress(ctx)) }
                }
                wanted -> start(ctx)
                s != null -> stop(s)
            }
        }
    }

    private fun start(ctx: Context) {
        if (System.currentTimeMillis() - refusedAt < 10_000) return
        try {
            channels(ctx)
            ctx.startForegroundService(Intent(ctx, DownloadService::class.java))
        } catch (e: IllegalStateException) {
            refusedAt = System.currentTimeMillis()
            Log.w("hdm", "the download service couldn't start: $e")
        }
    }

    private fun stop(s: DownloadService) {
        service = null
        shown = null
        s.end()
    }

    /** ☰ ▸ Quit, and tests' fresh lists: the service stops and its notification goes. */
    fun stopAll(ctx: Context) {
        synchronized(this) {
            wanted = false
            service?.let { stop(it) }
            nm(ctx).cancel(PROGRESS_ID)
            locks(ctx, false)
            forModel = null
            unfinished.clear()
            unfailed.clear()
            seen.clear()
        }
    }

    internal fun started(s: DownloadService) {
        synchronized(this) {
            service = s
            shown = null
            // It was started, then nothing needed it any more before it ran.
            if (!wanted) stop(s)
        }
    }

    internal fun destroyed(s: DownloadService) {
        synchronized(this) { if (service === s) { service = null; shown = null } }
    }

    private fun tap(ctx: Context, id: ULong?): PendingIntent {
        val i = Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (id == null) i.action = MainActivity.ACTION_LIST
        else i.setAction(MainActivity.ACTION_DOWNLOAD).putExtra(MainActivity.EXTRA_ID, id.toLong())
        // Each finished download its own tap (request code), the progress notification one of its own (-1).
        val code = id?.toInt() ?: -1
        return PendingIntent.getActivity(ctx, code, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }

    private fun button(ctx: Context, title: String, action: String, id: ULong? = null): Notification.Action {
        val i = Intent(ctx, ShadeActions::class.java).setAction(action)
        id?.let { i.putExtra(MainActivity.EXTRA_ID, it.toLong()) }
        val pi = PendingIntent.getBroadcast(ctx, 0, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        return Notification.Action.Builder(null, title, pi).build()
    }

    /** Pause on a download that can't resume: the app opens on it and asks first (it would start over). */
    private fun askToPause(ctx: Context, id: ULong): Notification.Action {
        val i = Intent(ctx, MainActivity::class.java).setAction(MainActivity.ACTION_PAUSE).putExtra(MainActivity.EXTRA_ID, id.toLong())
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val pi = PendingIntent.getActivity(ctx, 0, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        return Notification.Action.Builder(null, t("notification.pause"), pi).build()
    }

    /** The progress notification as things stand. */
    internal fun progress(ctx: Context): Notification = synchronized(this) {
        channels(ctx)
        val s = shade ?: Shade(null, null, "Herb's DM", "", null, emptyList(), emptyList())
        val b = Notification.Builder(ctx, PROGRESS_CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(s.title)
            .setContentText(s.text.ifEmpty { null })
            .setSubText(s.header)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .setCategory(Notification.CATEGORY_PROGRESS)
            // A group of its own: Android bundles an app's ungrouped notifications, which folds this one under Finished.
            .setGroup(PROGRESS_CHANNEL)
            .setContentIntent(tap(ctx, s.one))
        if (Build.VERSION.SDK_INT >= 31) b.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
        for (title in s.buttons) b.addAction(
            when (title) {
                t("notification.pause") -> if (resumable) button(ctx, title, PAUSE, s.one) else askToPause(ctx, s.one!!)
                t("notification.stopQueue") -> button(ctx, title, STOP_QUEUE)
                else -> button(ctx, title, STOP_ALL) // Stop All, Pause All
            },
        )
        val runs = if (s.one != null && s.percent != null && Build.VERSION.SDK_INT >= 36) barRuns(segments, size ?: 0uL) else emptyList()
        when {
            runs.isNotEmpty() && Build.VERSION.SDK_INT >= 36 -> b.setStyle(
                Notification.ProgressStyle().setStyledByProgress(false)
                    .setProgressSegments(runs.map { r -> Notification.ProgressStyle.Segment(r.length).setColor(r.color) })
                    .setProgress(10 * s.percent!!),
            )
            s.lines.isNotEmpty() -> {
                b.setProgress(100, s.percent ?: 0, s.percent == null)
                b.setStyle(Notification.DecoratedCustomViewStyle()).setCustomBigContentView(folded(ctx, s))
            }
            s.one != null -> b.setProgress(100, s.percent ?: 0, s.percent == null)
        }
        return b.build()
    }

    /** Several folded into one: the title, the speed and time left, a line per file with its percentage (the bar is Android's). */
    private fun folded(ctx: Context, s: Shade): RemoteViews {
        val v = RemoteViews(ctx.packageName, R.layout.notification_folded)
        v.setTextViewText(R.id.title, s.title)
        v.setTextViewText(R.id.text, s.text)
        v.removeAllViews(R.id.lines)
        for (line in s.lines) {
            val l = RemoteViews(ctx.packageName, R.layout.notification_line)
            l.setTextViewText(R.id.name, line.name)
            l.setTextViewText(R.id.percent, line.percent?.let { "$it%" } ?: "")
            v.addView(R.id.lines, l)
        }
        return v
    }

    private fun announceFinished(ctx: Context, model: AppModel, rows: List<DownloadRow>) {
        val done = rows.filter { it.status.isFinished && (it.id in unfinished || isNew(it)) }
        unfinished.retainAll(rows.map { it.id }.toSet())
        unfinished.removeAll(done.map { it.id }.toSet())
        unfinished += rows.filter { !it.status.isFinished }.map { it.id }
        if (!model.settings.value.notifyWhenFinished) return
        for (r in done) finishedNotice(ctx, r, t("notification.finishedText", "size" to bytesText(r.size ?: r.downloaded), "folder" to File(r.folder).name))
        if (done.isNotEmpty()) summary(ctx)
    }

    /** Downloads whose unpack had failed at the last reading (the core doesn't count a password being asked for). */
    private val unpackFailed = mutableSetOf<ULong>()

    /**
     * An archive whose unpack failed since the last reading (§20, gd3-features P6): its notice again, "Couldn't
     * unpack: name", its line §20's message without the name the title gives ("The archive is damaged. Restart to
     * download it again"), and the step it names: Restart for a damaged archive, else Open (another app may read it).
     * The archive stays, so nothing to undo.
     */
    private fun announceUnpackFailed(ctx: Context, model: AppModel, rows: List<DownloadRow>) {
        val now = rows.filter { it.unpackFailed }
        // Not at the first reading (seen is empty then): a failure from before the app started was said then.
        val fresh = now.filter { it.id !in unpackFailed && it.id in seen }
        unpackFailed.clear()
        unpackFailed += now.map { it.id }
        if (!model.settings.value.notifyWhenFinished) return
        for (r in fresh) finishedNotice(ctx, r, com.dnklhrzmnn.herbsdownloadmanager.ui.unpackFailure(r), t("unpackUi.failedNotice", "name" to r.name),
            restart = r.statusText == t("unpack.damaged", "name" to r.name))
        if (fresh.isNotEmpty()) summary(ctx)
    }

    /** "Finished: name" (or [title]) with [text] as its line and Open, or [restart]; a tap opens the download's screen. */
    private fun finishedNotice(ctx: Context, r: DownloadRow, text: String, title: String = t("notification.finished", "name" to r.name), restart: Boolean = false) {
        channels(ctx)
        val b = Notification.Builder(ctx, FINISHED_CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(title)
            .setContentText(text)
            // Expanded, the whole line: a failed unpack's next step comes last (§20).
            .setStyle(Notification.BigTextStyle().bigText(text))
            .setAutoCancel(true)
            .setGroup(DONE_GROUP)
            .setContentIntent(tap(ctx, r.id))
        if (restart) {
            // Restart throws the data away: the app opens on the download and asks first, as its Restart does.
            val i = Intent(ctx, MainActivity::class.java).setAction(MainActivity.ACTION_RESTART).putExtra(MainActivity.EXTRA_ID, r.id.toLong())
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            val pi = PendingIntent.getActivity(ctx, r.id.toInt(), i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            b.addAction(Notification.Action.Builder(null, t("detail.restart"), pi).build())
        } else r.path?.let { path ->
            val open = PendingIntent.getActivity(ctx, r.id.toInt(), openIntent(ctx, path).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            b.addAction(Notification.Action.Builder(null, t("common.open"), open).build())
            b.addExtras(android.os.Bundle().apply { putString(EXTRA_OPEN_PATH, path) })
        }
        nm(ctx).notify(FINISHED_TAG, r.id.toInt(), b.build())
    }

    /** "Failed: name" with the reason, for each download that failed since the last reading; a tap opens it. */
    private fun announceFailed(ctx: Context, rows: List<DownloadRow>) {
        val failed = rows.filter { it.status is DownloadStatus.Failed && (it.id in unfailed || isNew(it)) }
        unfailed.retainAll(rows.map { it.id }.toSet())
        unfailed.removeAll(failed.map { it.id }.toSet())
        unfailed += rows.filter { it.status !is DownloadStatus.Failed }.map { it.id }
        for (r in failed) {
            channels(ctx)
            val b = Notification.Builder(ctx, FAILED_CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(t("notification.failed", "name" to r.name))
                .setContentText((r.status as DownloadStatus.Failed).reason)
                .setAutoCancel(true)
                .setGroup(DONE_GROUP)
                .setContentIntent(tap(ctx, r.id))
            nm(ctx).notify(FAILED_TAG, r.id.toInt(), b.build())
        }
        if (failed.isNotEmpty()) summary(ctx)
    }

    /** The group's summary: Android shows the notices under it (it's what a folded group shows). */
    private fun summary(ctx: Context) {
        val b = Notification.Builder(ctx, FINISHED_CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(t("notification.channel.finished"))
            .setAutoCancel(true)
            .setGroup(DONE_GROUP)
            .setGroupSummary(true)
            .setGroupAlertBehavior(Notification.GROUP_ALERT_CHILDREN)
            .setContentIntent(tap(ctx, null))
        nm(ctx).notify(SUMMARY_TAG, 0, b.build())
    }

    /**
     * A partial wake lock and a Wi-Fi lock from the first running download to the last. The Wi-Fi lock is the full
     * high-performance one: up to Android 13 it keeps Wi-Fi out of power saving with the screen off; Android 14 and later
     * make it the low-latency one, active only with the screen on.
     */
    @Suppress("DEPRECATION")
    private fun locks(ctx: Context, on: Boolean) {
        if (on && wake?.isHeld != true) {
            wake = ctx.getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "hdm:downloads")
                .apply { setReferenceCounted(false); acquire() }
            wifiLock = (ctx.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager)
                ?.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "hdm:downloads")
                ?.apply { setReferenceCounted(false); acquire() }
        } else if (!on && wake != null) {
            wake?.release(); wake = null
            wifiLock?.release(); wifiLock = null
        }
    }

    /**
     * What the first add asks Android for (once, whatever the answer): the permissions of [permissionsFor] not yet
     * given. Later adds ask nothing.
     */
    fun permissionsToAsk(ctx: Context): List<String> {
        val prefs = ctx.getSharedPreferences("hdm", Context.MODE_PRIVATE)
        if (prefs.getBoolean("askedPermissions", false)) return emptyList()
        return permissionsFor(Build.VERSION.SDK_INT).filter { ctx.checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED }
    }

    /** Android answered the first add's question: a "Don't allow" says so, with the way back. */
    fun askedPermissions(ctx: Context) {
        ctx.getSharedPreferences("hdm", Context.MODE_PRIVATE).edit().putBoolean("askedPermissions", true).apply()
        if (!notificationsOn(ctx)) AppModel.get(ctx).showNote(t("model.notificationsOff"), t("settings.turnOn")) {
            ctx.startActivity(notificationSettingsIntent(ctx))
        }
    }
}
