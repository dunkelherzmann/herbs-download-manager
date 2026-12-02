package com.herbertcisneros.herbsdownloadmanager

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
 * test.bin (8 MiB at 512 KiB/s) without ranges, so it can't resume.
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

    /** The name of the test's own downloads folder (the rows show it). */
    open val downloadsName = "files"

    @After fun close() {
        scenario?.close()
    }

    /** Relaunches the app's screen (what a user sees after leaving and coming back). */
    fun relaunch() {
        scenario?.close()
        scenario = ActivityScenario.launch(MainActivity::class.java)
    }

    fun waitFor(text: String, seconds: Long = 30, substring: Boolean = true) =
        rule.waitUntil(seconds * 1000) { rule.onAllNodes(hasText(text, substring = substring)).fetchSemanticsNodes().isNotEmpty() }

    fun waitGone(text: String, seconds: Long = 30) =
        rule.waitUntil(seconds * 1000) { rule.onAllNodes(hasText(text, substring = true)).fetchSemanticsNodes().isEmpty() }

    fun waitUntil(seconds: Long = 30, what: () -> Boolean) = rule.waitUntil(seconds * 1000) { what() }

    /** Adds a download straight through the model (tests of other screens). */
    fun addDirect(url: String, start: Boolean = true): ULong {
        val r = model.core.add(url, emptyList(), dl.path, null, null, 4u, start, null, false, false)
        model.refresh()
        return r.id
    }
}

fun SemanticsNodeInteractionsProvider.exists(text: String) =
    onAllNodes(hasText(text, substring = true)).fetchSemanticsNodes().isNotEmpty()
