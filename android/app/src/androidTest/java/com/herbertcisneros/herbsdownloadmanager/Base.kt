package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.SemanticsNodeInteractionsProvider
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Before
import org.junit.Rule
import java.io.File

/**
 * Each test gets a fresh list in its own folders (the app's files and a downloads folder of its own), and the main
 * screen. The test servers run on the Mac (hd-mock, started by android/scripts/test-app.sh) and are reached through
 * `adb reverse`: $L, $M1, $M2 serve small.bin (4 MiB), slow.bin (16 MiB at 512 KiB/s) and sum.bin; $NR serves
 * test.bin (8 MiB at 512 KiB/s) without ranges, so it can't resume; $F is the feature tests' FTP server.
 */
open class Base {
    @get:Rule val rule: ComposeTestRule = createEmptyComposeRule()
    lateinit var model: AppModel
    lateinit var dl: File
    private var scenario: ActivityScenario<MainActivity>? = null
    val ctx get() = InstrumentationRegistry.getInstrumentation().targetContext
    fun arg(name: String): String = InstrumentationRegistry.getArguments().getString(name) ?: error("no $name")
    val L get() = arg("L")
    val M1 get() = arg("M1")
    val NR get() = arg("NR")

    @Before fun fresh() {
        // As on a phone: the list and the Trash in the app's internal storage, the downloads on shared storage (another
        // mount, so files can't simply be renamed into the Trash).
        val name = "test-${javaClass.simpleName}-${System.nanoTime()}"
        dl = File(ctx.getExternalFilesDir(null), "$name/$downloadsName")
        model = AppModel.reset(ctx, File(ctx.cacheDir, "$name/data"), dl)
        model.vpnChanged(true) // no VPN note unless a test asks for it
        // Notifications allowed, as after the first add's question (Android 13 and later ask for it).
        if (android.os.Build.VERSION.SDK_INT >= 33) InstrumentationRegistry.getInstrumentation().uiAutomation
            .grantRuntimePermission(ctx.packageName, android.Manifest.permission.POST_NOTIFICATIONS)
        beforeLaunch()
        scenario = ActivityScenario.launch(MainActivity::class.java)
    }

    open fun beforeLaunch() {}

    /**
     * A finished file in its category's folder (`Videos`, `Archives`, `Music`), waited for: Auto-categorize (S31, on by
     * default) moves it there once it reads Finished, so the move may still be going.
     */
    fun sorted(category: String, name: String, seconds: Long = 30): File =
        File(dl, "$category/$name").also { f -> runCatching { waitUntil(seconds) { f.exists() } }.onFailure { throw AssertionError("$f never came", it) } }

    /**
     * A finished download's file, whole. The row reads Finished before Auto-categorize moves the file into its
     * category's folder, and the list hears of the new path only after the move. On a phone the move is a copy (its
     * shared storage refuses hard links), so the path a row read at Finished gives is gone a moment later. That made
     * main's YouTube tests on the Pixel fail as "not whole" (bugs.d/fix-android-youtube-whole.md). So the row is read
     * again until its path has left the downloads folder (when the file is one Auto-categorize moves) with the row's
     * size: the list hears the new path only once the move is done.
     */
    fun savedFile(row: com.herbertcisneros.herbsdownloadmanager.core.DownloadRow, seconds: Long = 30): File {
        val moves = model.categories.value.moveFinished && row.kind != com.herbertcisneros.herbsdownloadmanager.core.FileKind.OTHER
        fun now() = File(model.rows.value.firstOrNull { it.id == row.id }?.path ?: row.path!!)
        fun moved(f: File) = !moves || f.parentFile?.absolutePath != dl.absolutePath
        runCatching { waitUntil(seconds) { now().let { moved(it) && it.length().toULong() == row.size } } }
        val file = now()
        org.junit.Assert.assertTrue("${row.name} (${row.url}) never left $dl", moved(file))
        org.junit.Assert.assertEquals("${row.name} (${row.url}) is whole", row.size, file.length().toULong())
        return file
    }

    /** Whether no file of this name is left in the downloads folder or any folder in it. */
    fun noneLeft(name: (File) -> Boolean) = (listOf(dl) + dl.listFiles { f -> f.isDirectory }.orEmpty()).none { d -> d.listFiles().orEmpty().any(name) }

    /** The name of the test's own downloads folder (the rows show it). */
    open val downloadsName = "files"

    @After fun close() {
        try {
            scenario?.close()
        } finally {
            putBack.values.reversed().forEach { deviceShell(it) }
            putBack.clear()
        }
    }

    /** Whether the keyboard is on screen (the resumed window's insets, as Android reports them). */
    fun keyboardShown(): Boolean {
        var up = false
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val activity = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
                .getActivitiesInStage(androidx.test.runner.lifecycle.Stage.RESUMED).firstOrNull()
            val insets = activity?.window?.decorView?.let { androidx.core.view.ViewCompat.getRootWindowInsets(it) }
            up = insets?.isVisible(androidx.core.view.WindowInsetsCompat.Type.ime()) == true
        }
        return up
    }

    /** Waits for the keyboard of a focused field, tapping the field once if none came up (a picture with the keyboard). */
    fun keyboardFor(field: androidx.compose.ui.test.SemanticsNodeInteraction) {
        fun wait(seconds: Int) = (1..seconds * 10).any { keyboardShown() || run { Thread.sleep(100); false } }
        if (!wait(3)) { field.performClick(); org.junit.Assert.assertTrue("no keyboard came up", wait(10)) }
        rule.waitForIdle()
    }

    /** Relaunches the app's screen (what a user sees after leaving and coming back). */
    fun relaunch() {
        scenario?.close()
        scenario = ActivityScenario.launch(MainActivity::class.java)
    }

    /** As after the app's process ended: no pages, no tabs in memory (they come back from tabs.json), a new window. */
    fun restartApp() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            com.herbertcisneros.herbsdownloadmanager.browser.Browser.reset()
            com.herbertcisneros.herbsdownloadmanager.ui.Ui.forget()
        }
        relaunch()
    }

    /** Android makes the window anew (turning the phone, a theme change). */
    fun recreate() { scenario!!.recreate() }

    /** Waits for a text; given up, it says what was on screen instead (a bare timeout hid a phone-only failure). */
    fun waitFor(text: String, seconds: Long = 30, substring: Boolean = true) = try {
        rule.waitUntil(seconds * 1000) { shown(hasText(text, substring = substring)) }
    } catch (e: androidx.compose.ui.test.ComposeTimeoutException) {
        throw AssertionError("“$text” not shown in $seconds s; on screen: ${onScreen()}", e)
    }

    /** The texts and labels of every window's Compose nodes. */
    fun onScreen(): String = runCatching {
        fun walk(n: androidx.compose.ui.semantics.SemanticsNode): List<String> =
            n.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.Text) { null }.orEmpty().map { it.text } +
                n.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.ContentDescription) { null }.orEmpty() +
                n.children.flatMap { walk(it) }
        rule.onAllNodes(androidx.compose.ui.test.isRoot(), useUnmergedTree = true).fetchSemanticsNodes().flatMap { walk(it) }.toString()
    }.getOrElse { "(none: $it)" }

    /**
     * Sends a notification's tap and waits until the activity it brings has resumed again. MainActivity is
     * singleTask, so the tap pauses and resumes it (onNewIntent); a Compose query while it's paused throws "No
     * compose hierarchies found" or crashes the app in measureAndLayout (2026-12-02), so don't query before.
     */
    fun sendAndWaitResumed(tap: android.app.PendingIntent, seconds: Long = 30) {
        val resumed = java.util.concurrent.CountDownLatch(1)
        val monitor = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
        val callback = androidx.test.runner.lifecycle.ActivityLifecycleCallback { _, stage ->
            if (stage == androidx.test.runner.lifecycle.Stage.RESUMED) resumed.countDown()
        }
        InstrumentationRegistry.getInstrumentation().runOnMainSync { monitor.addLifecycleCallback(callback) }
        try {
            tap.send()
            check(resumed.await(seconds, java.util.concurrent.TimeUnit.SECONDS)) { "no activity resumed after the tap" }
        } finally {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { monitor.removeLifecycleCallback(callback) }
        }
        rule.waitForIdle()
    }

    /** Whether a node matches; false while an activity swap leaves no Compose hierarchy (that throws, 2026-12-02). */
    fun shown(matcher: androidx.compose.ui.test.SemanticsMatcher) = try {
        rule.onAllNodes(matcher).fetchSemanticsNodes().isNotEmpty()
    } catch (e: IllegalStateException) {
        if (e.message?.contains("No compose hierarchies") != true) throw e
        false
    }

    fun waitGone(text: String, seconds: Long = 30) =
        rule.waitUntil(seconds * 1000) { rule.onAllNodes(hasText(text, substring = true)).fetchSemanticsNodes().isEmpty() }

    /**
     * Waits until `what` holds; given up, it says what was on screen and in the page in sight instead (a bare timeout
     * said nothing when YouTube Music left a song's page for its home on the phone, 2026-12-12).
     */
    fun waitUntil(seconds: Long = 30, what: () -> Boolean) = try {
        rule.waitUntil(seconds * 1000) { what() }
    } catch (e: androidx.compose.ui.test.ComposeTimeoutException) {
        throw AssertionError("not so in $seconds s; on screen: ${onScreen()}; ${pageInSight()}", e)
    }

    /** The in-app browser's page in sight: its address and what it found (kind, title, size, qualities). */
    fun pageInSight(): String = runCatching {
        val page = com.herbertcisneros.herbsdownloadmanager.browser.Browser.shown ?: return "no page in sight"
        "page ${page.url}, found " + page.items.map {
            "${it.optString("kind")} “${it.optString("title")}” ${it.optLong("size")} bytes, ${it.optJSONArray("qualities")?.length() ?: 0} qualities"
        }
    }.getOrElse { "(page: $it)" }

    /**
     * Keeps away Android's "Viewing full screen" notice (SystemUI's immersive-mode confirmation). While it shows it has
     * the window focus, so Espresso's next key waits 10 s for a focused window and fails (the main guard at 1fca394,
     * 2026-12-11). Android asks again after a full screen left within a few seconds, so call this before each entry.
     */
    fun noFullScreenNotice() = setForTest("settings", "secure", "immersive_mode_confirmations", "confirmed")

    /** A shell command on the phone, as the shell user, and what it printed. */
    fun deviceShell(command: String): String = InstrumentationRegistry.getInstrumentation().uiAutomation
        .executeShellCommand(command).use { android.os.ParcelFileDescriptor.AutoCloseInputStream(it).readBytes().decodeToString() }

    /** What [setForTest] puts back after the test: the command for each setting, by "tool namespace key". */
    private val putBack = LinkedHashMap<String, String>()

    /**
     * Sets one of the phone's settings for this test only (`tool` is `settings` with secure, system or global, or
     * `device_config` with its namespace). Its value is saved first and put back in @After, a failed test too; the
     * phone is Herbert's own. test-app.sh also puts back what a killed run left (its `kept` list names each one).
     */
    fun setForTest(tool: String, namespace: String, key: String, value: String) {
        val id = "$tool $namespace $key"
        if (id !in putBack) {
            // An unset one reads "null"; no answer at all is a failed read: then nothing is changed or put back, where
            // a "delete" would lose Herbert's own value (Reviewer, #432).
            val was = deviceShell("$tool get $namespace $key").trim()
            // executeShellCommand runs no shell (it splits at spaces, and quotes would be kept as part of the value), so a
            // value with a space can't be put back here: such a setting is left alone too. Said in the log, as the test
            // then runs without it.
            if (was.isEmpty() || was.any { it.isWhitespace() }) {
                android.util.Log.w("HdmTest", "setForTest: $id left alone (read as \"$was\"): it couldn't be put back")
                return
            }
            putBack[id] = if (was == "null") "$tool delete $namespace $key" else "$tool put $namespace $key $was"
        }
        deviceShell("$tool put $namespace $key $value")
    }

    /** Runs `what` with the phone's text at `scale` (Settings ▸ Display ▸ Font size), put back to 1.0 after. */
    fun fontScale(scale: Float, what: () -> Unit) {
        fun set(s: Float) {
            InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand("settings put system font_scale $s").close()
            waitUntil { kotlin.math.abs(ctx.resources.configuration.fontScale - s) < 0.05f }
            Thread.sleep(2000)
            rule.waitForIdle()
        }
        try { set(scale); what() } finally { set(1f) }
    }

    /** Runs `what` on a narrower phone (`dp` across, as a larger Display size gives), put back after. */
    fun narrowPhone(dp: Int = 320, what: () -> Unit) {
        fun set(args: String, dp: (Int) -> Boolean) {
            InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand("wm density $args").close()
            waitUntil { dp(ctx.resources.configuration.screenWidthDp) }
            Thread.sleep(2000)
            rule.waitForIdle()
        }
        try { set("${1080 * 160 / dp}") { it <= dp + 2 }; what() } finally { set("reset") { it > 400 } }
    }

    /** Starts a selection with this download: a long press selects it and opens its menu, which Back closes. */
    fun selectRow(name: String) {
        rule.onNodeWithText(name).performTouchInput { longClick() }
        rule.onNodeWithText("Share link").assertExists()
        androidx.test.uiautomator.UiDevice.getInstance(androidx.test.platform.app.InstrumentationRegistry.getInstrumentation()).pressBack()
        rule.waitUntil(5_000) { rule.onAllNodes(androidx.compose.ui.test.hasText("Share link")).fetchSemanticsNodes().isEmpty() }
    }

    /** Adds a download straight through the model (tests of other screens). */
    fun addDirect(url: String, start: Boolean = true): ULong {
        val r = model.core.add(url, emptyList(), dl.path, null, null, 4u, start, null, false, false)
        model.refresh()
        return r.id
    }
}

/** The text field of a search field (`FieldPill`, tagged "search"): Downloads' opens from its 🔍 first, History's sits
 *  over the bars. */
fun SemanticsNodeInteractionsProvider.searchField(): SemanticsNodeInteraction {
    val button = androidx.compose.ui.test.hasTestTag("search-button")
    if (onAllNodes(button).fetchSemanticsNodes().isNotEmpty()) {
        // 🔍 is dimmed while the list is empty: a list still loading (a new window) gets 10 s to come back.
        val enabled = androidx.compose.ui.test.isEnabled()
        val until = System.currentTimeMillis() + 10_000
        while (onAllNodes(button and enabled).fetchSemanticsNodes().isEmpty() && System.currentTimeMillis() < until) Thread.sleep(100)
        onNode(button).assertIsEnabled().performClick()
    }
    return onNode(androidx.compose.ui.test.hasSetTextAction() and androidx.compose.ui.test.hasAnyAncestor(androidx.compose.ui.test.hasTestTag("search")))
}

/** Scrolls the node into view when its dialog scrolls; a dialog that fits has nothing to scroll (no scroll action). */
fun SemanticsNodeInteraction.inSight(): SemanticsNodeInteraction = apply { runCatching { performScrollTo() } }

fun SemanticsNodeInteractionsProvider.exists(text: String) =
    onAllNodes(hasText(text, substring = true)).fetchSemanticsNodes().isNotEmpty()
