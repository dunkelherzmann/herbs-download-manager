package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import com.herbertcisneros.herbsdownloadmanager.ui.Screen
import com.herbertcisneros.herbsdownloadmanager.ui.Ui
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * The Android halves of three Ghost-Downloader-3 features (mockups design/android/gd3-features): Categories (the
 * Category chip and its sheet, Settings ▸ Files ▸ Categories, P7–P13), files from inside a zip online (New download's
 * Files inside, P14–P17) and a proxy per download (Options ▸ Proxy, P18–P21), and auto speed-up's line (P22).
 * The files are hd-mock's: album.zip (two files, with ranges) and album-whole.zip (no ranges).
 */
class Gd3Test : Base() {
    private fun finished(id: ULong) = waitUntil(60) { model.rows.value.any { it.id == id && it.status.isFinished } }
    private fun button(text: String) = rule.onNode(hasText(text) and hasClickAction())

    /**
     * With `shots` (light or dark) and `shotsDir` (shots.sh with SHOTS_CLASS=Gd3Test), the tests picture each
     * screen of these features for the design check into Download/shotsDir, once more at font scale 1.3; without them, nothing.
     */
    private val shotsMode = androidx.test.platform.app.InstrumentationRegistry.getArguments().getString("shots")
    private fun shell(command: String) = androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command).close()
    @org.junit.Before fun shotsMode() {
        if (shotsMode == null) return
        shell("cmd uimode night ${if (shotsMode == "dark") "yes" else "no"}")
        Thread.sleep(1500)
    }
    @org.junit.After fun lightAgain() {
        if (shotsMode != null) shell("cmd uimode night no")
    }
    private fun save(name: String) {
        rule.waitForIdle()
        Thread.sleep(700)
        val dir = File(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS),
            androidx.test.platform.app.InstrumentationRegistry.getArguments().getString("shotsDir") ?: "hdm-shots").apply { mkdirs() }
        File(dir, "gd3-$name-$shotsMode.png").outputStream().use {
            androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot().compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it)
        }
        // Beside it each control's role, label, place and size, for the design check's spacing and targets.
        val list = (1..10).firstNotNullOfOrNull { runCatching { controlsOnScreen(rule, ctx.resources.displayMetrics.density) }.getOrElse { Thread.sleep(300); null } }
        list?.let { File(dir, "gd3-$name-$shotsMode.controls.json").writeText(it) }
    }
    /**
     * A picture as the screen is, and with `large` one more at font scale 1.3. `ready` runs before each (bringing the
     * pictured part into sight, or opening again a menu the font change closed).
     */
    private fun picture(name: String, large: Boolean = false, ready: () -> Unit = {}) {
        if (shotsMode == null) return
        ready()
        save(name)
        if (large) fontScale(1.3f) { ready(); save("$name-large") }
        ready()
    }

    @Test fun theCategoryChipCountsAndFiltersTheList() {
        val zip = addDirect("$L/album.zip")
        val bin = addDirect("$L/sum.bin")
        finished(zip); finished(bin)
        waitFor("album.zip"); waitFor("sum.bin")
        rule.onNodeWithTag("category-chip").performClick()
        waitFor("All categories")
        rule.onNodeWithTag("category:all").assertExists()
        picture("category-sheet")
        // Each choice says how many downloads it holds; Archives holds the zip, Other the .bin.
        rule.onNode(hasText("1") and hasAnyAncestor(androidx.compose.ui.test.hasTestTag("category:archives")), useUnmergedTree = true).assertExists()
        rule.onNode(hasText("1") and hasAnyAncestor(androidx.compose.ui.test.hasTestTag("category:other")), useUnmergedTree = true).assertExists()
        rule.onNodeWithTag("category:archives").performClick()
        waitGone("sum.bin")
        rule.onNodeWithText("album.zip").assertExists()
        assertEquals("archives", model.category.value)
        picture("category-filtered")
        // The chip reads the category picked; All categories brings the list back.
        rule.onNodeWithContentDescription("Category: Archives").performClick()
        rule.onNodeWithTag("category:all").performClick()
        waitFor("sum.bin")
        assertEquals(null, model.category.value)
    }

    /**
     * bugs.md "Android: typing a new category's name can leave a stray category": nothing is saved letter by letter.
     * A name in use says so in red as it's typed and is never kept; a free one is saved once it's done (Done).
     */
    @Test fun aNewCategorysNameIsSavedOnceItIsDone() {
        rule.runOnUiThread { Ui.last!!.go(Screen.Categories) }
        waitFor("Auto-categorize downloads")
        rule.onNodeWithText("New category").performClick()
        for (letter in "Music") {
            rule.onNodeWithTag("cat-name").performTextInput(letter.toString())
            rule.waitForIdle()
            assertTrue("a category was saved while typing", model.categories.value.list.none { !it.builtin })
        }
        waitFor("There's a category named Music already")
        rule.runOnUiThread { Ui.last!!.back() }
        rule.waitForIdle()
        assertTrue("a stray category was left", model.categories.value.list.none { !it.builtin })
        rule.onNodeWithText("New category").performClick()
        rule.onNodeWithTag("cat-name").performTextInput("TEST Talks")
        rule.waitForIdle()
        assertTrue("saved before the name was done", model.categories.value.list.none { !it.builtin })
        rule.onNodeWithTag("cat-name").performImeAction()
        waitUntil { model.categories.value.list.any { !it.builtin } }
        assertEquals("TEST Talks", model.categories.value.list.single { !it.builtin }.name)
        // A name changed and not yet done doesn't bring the category back once it's deleted.
        rule.onNodeWithTag("cat-name").performTextInput(" 2")
        rule.onNodeWithText("Delete category").performClick()
        button("Delete").performClick()
        waitUntil { model.categories.value.list.none { !it.builtin } }
        rule.waitForIdle()
        assertTrue("the deleted category came back", model.categories.value.list.none { !it.builtin })
    }

    @Test fun categoriesInSettingsAddCheckAndDeleteOnesOwn() {
        rule.runOnUiThread { Ui.last!!.go(Screen.Categories) }
        waitFor("Auto-categorize downloads")
        // On by default on Android too: finished files go into their category's folder.
        assertTrue(model.categories.value.moveFinished)
        picture("categories")
        rule.onNodeWithText("Auto-categorize downloads").performClick()
        waitUntil { !model.categories.value.moveFinished }
        rule.onNodeWithText("Auto-categorize downloads").performClick()
        waitUntil { model.categories.value.moveFinished }
        rule.onNodeWithText("New category").performClick()
        // Until it has a name nothing else can be filled in.
        rule.onNodeWithTag("cat-types").assertIsNotEnabled()
        rule.onNodeWithTag("cat-name").performTextInput("TEST Lectures")
        rule.onNodeWithTag("cat-types").assertIsEnabled()
        rule.onNodeWithTag("cat-types").performTextInput("pdf mp4x")
        // pdf belongs to Documents: said in red and left out; mp4x is kept.
        waitFor("pdf is already in Documents")
        picture("category-type-taken")
        val own = model.categories.value.list.single { !it.builtin }
        assertEquals("TEST Lectures", own.name)
        assertEquals(listOf("mp4x"), own.types)
        rule.onNodeWithText("Delete category").performClick()
        button("Delete").performClick()
        waitUntil { model.categories.value.list.none { !it.builtin } }
    }

    private fun newDownload(url: String) {
        rule.onNodeWithContentDescription("New download").performClick()
        rule.onNodeWithTag("link").performTextInput(url)
    }

    /**
     * Puts the keyboard away so a picture shows the sheet: Back, only while it shows (Back then closes the keyboard,
     * not the sheet). The sheet's keyboard belongs to the sheet's own window, which the activity's controller misses.
     */
    private fun hideKeyboard() {
        if (!keyboardShown()) return
        androidx.test.uiautomator.UiDevice.getInstance(androidx.test.platform.app.InstrumentationRegistry.getInstrumentation()).pressBack()
        waitUntil(10) { !keyboardShown() }
        Thread.sleep(700)
    }

    /** The node shows whole, ending above the navigation bar, without scrolling to it. */
    private fun aboveTheNavigationBar(node: androidx.compose.ui.test.SemanticsNodeInteraction, what: String) {
        val n = node.fetchSemanticsNode()
        val m = ctx.getSystemService(android.view.WindowManager::class.java).maximumWindowMetrics
        val limit = m.bounds.bottom - m.windowInsets.getInsets(android.view.WindowInsets.Type.navigationBars()).bottom
        val bottom = n.positionOnScreen.y + n.size.height
        assertTrue("“$what” ends at $bottom px, the navigation bar starts at $limit px", bottom <= limit + 1)
        assertTrue("“$what” is whole: ${n.boundsInRoot} of ${n.size}", n.boundsInRoot.height >= n.size.height - 1)
    }

    @Test fun aZipWithPartsGivesTheFilesPickedUnpacked() {
        newDownload("$L/album.zip")
        waitFor("files, as one zip")
        if (shotsMode != null) hideKeyboard()
        picture("zip-row") { rule.onNodeWithTag("zip-row").inSight() }
        rule.onNodeWithTag("zip-choose").inSight().assertIsEnabled().performClick()
        waitFor("hello.txt")
        // Every file starts ticked; untick run.sh and download only hello.txt.
        rule.onNodeWithContentDescription("Download run.sh").performClick()
        waitFor("1 of 2 files")
        picture("zip-picker")
        rule.onNodeWithTag("zip-download").performClick()
        waitUntil(60) { model.rows.value.isNotEmpty() && model.rows.value.all { it.status.isFinished } }
        val files = dl.walkTopDown().filter { it.isFile }.map { it.name }.toList()
        assertTrue("hello.txt was saved: $files", "hello.txt" in files)
        assertFalse("run.sh was left out: $files", "run.sh" in files)
        assertFalse("the zip itself wasn't saved: $files", files.any { it.endsWith(".zip") })
    }

    @Test fun aZipFromAServerWithoutPartsIsWholeOnly() {
        newDownload("$L/album-whole.zip")
        waitFor("Only the whole zip: this server can't send parts of it")
        rule.onNodeWithTag("zip-choose").assertIsNotEnabled()
        if (shotsMode != null) hideKeyboard()
        picture("zip-whole-only") { rule.onNodeWithTag("zip-row").inSight() }
    }

    /** At font scale 1.3 the zip's row and the proxy's choices are whole (set first: the change recreates the screen). */
    @Test fun atLargerTextTheZipRowAndProxyChoicesAreWhole() {
        val id = addDirect("$L/slow.bin", start = false)
        fontScale(1.3f) {
            newDownload("$L/album-whole.zip")
            waitFor("Only the whole zip")
            hideKeyboard()
            rule.onNodeWithTag("zip-row").inSight()
            rule.onNodeWithTag("zip-line", useUnmergedTree = true).assertExists()
            picture("zip-whole-only-large")
            // The sheet's foot stays in reach over the navigation bar (Designer, A3 round 2: Download sat under it).
            listOf("Cancel", "Add to queue", "Download").forEach { aboveTheNavigationBar(button(it), it) }
            button("Cancel").performClick()
            rule.runOnUiThread { Ui.last!!.go(Screen.Detail(id)) }
            rule.onNodeWithText("Options").performClick()
            rule.onNodeWithTag("proxy").performClick()
            waitFor("Proxy for this download")
            rule.onNodeWithTag("proxy:manual", useUnmergedTree = true).assertExists()
            picture("proxy-choices-large")
        }
    }

    @Test fun aDownloadsProxyIsChosenAndAChangeWhileItRunsCanBeUndone() {
        // Up to 32 connections: auto speed-up starts with 4 and adds more while each helps, and its line says so.
        val id = model.core.add("$L/slow.bin", emptyList(), dl.path, null, null, 32u, true, null, false, false).id
        model.refresh()
        waitUntil { model.rows.value.single().status.isRunning }
        rule.onNodeWithText("slow.bin").performClick()
        rule.onNodeWithText("Connections").performClick()
        waitUntil { model.core.detail(id)?.speedUp != null }
        val line = model.core.detail(id)!!.speedUp!!
        waitFor("of 32 connections in use")  // the count before it changes as connections are added
        rule.onNodeWithTag("connections-line").assertExists()
        picture("connections-line")
        rule.onNodeWithText("Options").performClick()
        rule.onNodeWithTag("proxy").assertExists()
        waitFor("Phone's proxy")
        rule.onNodeWithTag("proxy").performClick()
        waitFor("Proxy for this download")
        picture("proxy-choices")
        rule.onNodeWithTag("proxy:none", useUnmergedTree = true).performClick()
        waitFor("Reconnecting without a proxy…")
        assertEquals("none", model.core.detail(id)?.proxy)
        button("Undo").performClick()
        waitUntil { model.core.detail(id)?.proxy == "" }
        // Manual…: a port out of range is refused in red, nothing is tried.
        rule.onNodeWithTag("proxy").performClick()
        rule.onNodeWithTag("proxy:manual", useUnmergedTree = true).performClick()
        waitFor("Manual proxy")
        rule.onNodeWithTag("proxy-host", useUnmergedTree = true).performTextInput("proxy.example.net")
        rule.onNodeWithTag("proxy-port", useUnmergedTree = true).performTextInput("70000")
        rule.onNodeWithTag("proxy-ok", useUnmergedTree = true).performClick()
        waitFor("A port is a number from 1 to 65535")
        picture("proxy-manual-bad-port")
        assertEquals("", model.core.detail(id)?.proxy)
        rule.onNodeWithTag("proxy-port", useUnmergedTree = true).performTextClearance()
        rule.onNodeWithTag("proxy-port", useUnmergedTree = true).performTextInput("3128")
        rule.onNodeWithTag("proxy-ok", useUnmergedTree = true).performClick()
        waitFor("Reconnecting through proxy.example.net:3128…")
        waitFor("HTTP · proxy.example.net:3128")
        picture("proxy-reconnecting")
        assertTrue(model.core.detail(id)?.proxy.orEmpty().contains("proxy.example.net:3128"))
        rule.onNode(hasText("Manual proxy") and hasAnyAncestor(isDialog())).assertDoesNotExist()
    }

    /**
     * Waits until the tab lists as many rows as its line says are in use: auto speed-up may try again, and the
     * connection it closed stays listed while it finishes its write (slowly, under a speed limit).
     */
    private fun rowsMatchTheLine() = waitUntil(60) {
        val line = runCatching { rule.onNodeWithTag("connections-line").fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsProperties.Text].joinToString { it.text } }.getOrDefault("")
        val rows = rule.onAllNodesWithTag("connection-row").fetchSemanticsNodes()
        line.contains("made it no faster") && rows.size == line.substringBefore(" of ").trim().toIntOrNull() &&
            rows.all { r -> r.config[androidx.compose.ui.semantics.SemanticsProperties.Text].any { it.text.startsWith("Downloading") } }
    }

    /**
     * Auto speed-up stops once a connection makes it no faster: under a 256 KB/s limit (16 MiB: about a minute) for the download a 5th
     * connection gains nothing, so the line says so, the stepper shows the 4 in use (+ and − start from it, Part I §8)
     * and the 4 rows are downloading.
     */
    @Test fun autoSpeedUpsStoppedLineMatchesTheStepperAndTheRowsRun() {
        val id = model.core.add("$L/slow.bin", emptyList(), dl.path, null, null, 32u, false, null, false, false).id
        model.core.setSpeedLimit(id, 256uL * 1024uL)
        model.core.resume(listOf(id))
        model.refresh()
        waitUntil(60) { model.core.detail(id)?.speedUp?.contains("made it no faster") == true }
        val line = model.core.detail(id)!!.speedUp!!
        val using = line.substringBefore(" of ").trim()
        rule.onNodeWithText("slow.bin").performClick()
        rule.onNodeWithText("Connections").performClick()
        waitFor("made it no faster")
        waitFor("Downloading")
        rule.onNodeWithTag("connections-line").assertExists()
        rule.onNodeWithTag("stepper-value", useUnmergedTree = true).assertTextEquals(using)
        try { rowsMatchTheLine() }
        catch (e: Throwable) { throw AssertionError("rows on the tab: ${model.core.detail(id)!!.connections.map { it.state }}, $using in use", e) }
        picture("connections-stopped", large = true) { rowsMatchTheLine() }
    }
}
