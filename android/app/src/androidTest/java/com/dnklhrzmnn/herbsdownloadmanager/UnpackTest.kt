package com.dnklhrzmnn.herbsdownloadmanager

import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import com.dnklhrzmnn.herbsdownloadmanager.ui.Screen
import com.dnklhrzmnn.herbsdownloadmanager.ui.Ui
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Unpacking finished archives on Android (SPECIFICATION.md Part I §20; mockups design/android/mdm-features P9 and P11,
 * gd3-features P1 to P6): Unpack in a finished archive's long-press menu and on its Info, S27 and S28 in Settings ▸
 * Files, and the password asked over Downloads. The archives are the core's fixtures, served by hd-mock.
 */
class UnpackTest : Base() {
    /** Where a finished archive goes, and unpacks beside: Archives, by Auto-categorize (S31, on by default). */
    private val archives get() = File(dl, "Archives")

    private fun finished(id: ULong) = waitUntil(60) { model.rows.value.any { it.id == id && it.status.isFinished } }

    private fun button(text: String) = rule.onNode(hasText(text) and hasClickAction())

    private val nm get() = ctx.getSystemService(android.app.NotificationManager::class.java)
    /** The failed-unpack notices on the phone ("Couldn't unpack: name"). */
    private fun unpackNotices() = nm.activeNotifications.map { it.notification }.filter {
        it.extras.getCharSequence(android.app.Notification.EXTRA_TITLE)?.toString()?.startsWith("Couldn't unpack") == true
    }
    override fun beforeLaunch() {
        nm.cancelAll()
    }

    /**
     * With `shots` (light or dark) and `shotsDir` (shots.sh with SHOTS_CLASS=UnpackTest), the tests picture each
     * unpack screen for the design check into Download/shotsDir, once more at font scale 1.3; without them, nothing.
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
        File(dir, "unpack-$name-$shotsMode.png").outputStream().use {
            androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot().compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it)
        }
        // Beside it each control's role, label, place and size, for the design check's spacing and targets.
        val list = (1..10).firstNotNullOfOrNull { runCatching { controlsOnScreen(rule, ctx.resources.displayMetrics.density) }.getOrElse { Thread.sleep(300); null } }
        list?.let { File(dir, "unpack-$name-$shotsMode.controls.json").writeText(it) }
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

    @Test fun unpackFromTheMenuAndInfoSaysWhereItWent() {
        val id = addDirect("$L/album.zip")
        finished(id)
        waitFor("album.zip")
        // S27 is off by default: it stays packed until Unpack is asked for.
        assertFalse(File(archives, "Album").exists())
        rule.runOnUiThread { Ui.last!!.go(Screen.Detail(id)) }
        waitFor("Zip · not unpacked")
        picture("info-not-unpacked", large = true) { rule.onNodeWithTag("archive-field").inSight() }
        rule.runOnUiThread { Ui.last!!.back() }
        // Unpack sits under Open file in the long-press menu.
        rule.onNodeWithText("album.zip").performTouchInput { longClick() }
        val menu = rule.onAllNodes(hasClickAction() and androidx.compose.ui.test.hasAnyAncestor(hasTestTag("row-menu")))
            .fetchSemanticsNodes().map { n -> n.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.Text) { null }.orEmpty().joinToString { it.text } }
        assertEquals("Open file", menu[0])
        assertEquals("Unpack", menu[1])
        // A font change closes the menu: it is opened again.
        picture("menu", large = true) {
            if (rule.onAllNodes(hasTestTag("row-menu")).fetchSemanticsNodes().isEmpty())
                rule.onNodeWithText("album.zip").performTouchInput { longClick() }
            button("Unpack").assertExists()
        }
        button("Unpack").performClick()
        waitFor("unpacked into Album", 60)
        assertEquals("hello from the archive\n", File(archives, "Album/hello.txt").readText())
        assertTrue("the archive stays (S28's default)", File(archives, "album.zip").exists())
        rule.runOnUiThread { Ui.last!!.go(Screen.Detail(id)) }
        waitFor("Unpacked into Album")
        picture("info-unpacked", large = true) { rule.onNodeWithTag("archive-field").inSight() }
        assertTrue(rule.onAllNodes(hasTestTag("unpack-button")).fetchSemanticsNodes().isEmpty())
    }

    @Test fun settingsTurnOnUnpackingAndSendTheArchiveToTheTrash() {
        rule.runOnUiThread { Ui.last!!.go(Screen.Settings) }
        waitFor("Unpack archives when they finish")
        // Then the archive is dimmed while unpacking is off.
        // Settings is taller than the screen: a tap on a row out of sight does nothing, so each is brought into sight.
        rule.onNodeWithTag("then-archive").inSight().performClick()
        assertTrue(rule.onAllNodes(hasText("Goes to the trash")).fetchSemanticsNodes().isEmpty())
        rule.onNodeWithText("Unpack archives when they finish").inSight().performClick()
        waitUntil { model.settings.value.unpackOn }
        rule.onNodeWithTag("then-archive").inSight().performClick()
        waitFor("Herb's DM's own trash")
        // A font scale change (the large picture) rebuilds the screen and closes the menu: it is opened again.
        picture("settings-then-archive", large = true) {
            if (rule.onAllNodes(hasText("Goes to the trash") and hasClickAction()).fetchSemanticsNodes().isEmpty()) {
                rule.onNodeWithTag("then-archive").inSight().performClick()
                waitFor("Herb's DM's own trash")
            }
        }
        button("Goes to the trash").performClick()
        waitUntil { model.settings.value.unpackTrash }
        picture("settings-files", large = true) { rule.onNodeWithTag("then-archive").inSight() }
        rule.runOnUiThread { Ui.last!!.back() }

        val id = addDirect("$L/album.zip")
        waitFor("unpacked into Album", 60)
        picture("row-unpacked", large = true)
        assertEquals("hello from the archive\n", File(archives, "Album/hello.txt").readText())
        waitUntil { !File(archives, "album.zip").exists() }
        assertTrue(model.rows.value.single { it.id == id }.unpacked!!.endsWith("/Album"))
    }

    @Test fun aLockedArchiveAsksForItsPasswordAndUnpackAsksAgain() {
        model.setSettings(model.settings.value.copy(unpackOn = true))
        val id = addDirect("$L/locked-aes.zip")
        waitFor("locked-aes.zip needs a password", 60)
        waitFor("Skip leaves it packed")
        picture("password-skip", large = true)
        // With the keyboard up, as it is while typing: the box stays in sight above it, at a large font size too.
        picture("password-keyboard", large = true) { keyboardFor(rule.onNodeWithTag("archive-password-field")) }
        rule.onNodeWithTag("archive-password-field").performTextInput("wrong")
        button("Unpack").performClick()
        waitFor("Wrong password: 2 tries left", 60)
        // What was typed stays, to correct: Unpack stays on, at a larger font size too (which rebuilds the screen).
        button("Unpack").assertIsEnabled()
        picture("password-wrong", large = true) { button("Unpack").assertIsEnabled() }
        // Skip leaves it packed, its row no longer red.
        button("Skip").performClick()
        waitUntil { model.passwordAsks.value.isEmpty() && model.rows.value.single { it.id == id }.let { it.statusText == "Finished" && !it.unpackFailed } }
        picture("row-skipped")
        // Unpack from its menu asks again, with Cancel in Skip's place, and the right one unpacks it.
        rule.onNodeWithText("locked-aes.zip").performTouchInput { longClick() }
        button("Unpack").performClick()
        waitFor("locked-aes.zip needs a password", 60)
        assertTrue(rule.onAllNodes(hasText("Skip")).fetchSemanticsNodes().isEmpty())
        button("Cancel").assertExists()
        picture("password-cancel", large = true)
        rule.onNodeWithTag("archive-password-field").performTextInput("secret")
        button("Unpack").performClick()
        waitFor("unpacked into Album", 60)
        assertEquals("hello from the archive\n", File(archives, "Album/hello.txt").readText())
    }

    @Test fun threeWrongPasswordsGiveOneNoticeAfterTheLast() {
        // A password asked for isn't a failure: the row keeps its colour and no notice comes until the last wrong try
        // (the core never reads it as failed between an answer and its try either: unpack_downloads.rs).
        model.setSettings(model.settings.value.copy(unpackOn = true, notifyWhenFinished = true))
        val id = addDirect("$L/locked-aes.zip")
        for (n in 1..3) {
            waitUntil(60) { model.passwordAsks.value.any { it.id == id } }
            assertFalse("a row whose password is asked for reads as failed", model.rows.value.single { it.id == id }.unpackFailed)
            Thread.sleep(1500) // a reading or two of the list, for a notice that shouldn't come
            assertTrue("a failure notice before the last try: ${unpackNotices().map { it.extras }}", unpackNotices().isEmpty())
            rule.runOnUiThread { model.answerPassword(id, "nope $n") }
            waitUntil(60) { model.passwordAsks.value.none { it.id == id } }
        }
        waitUntil(60) { model.rows.value.single { it.id == id }.unpackFailed }
        waitUntil(10) { unpackNotices().isNotEmpty() }
        Thread.sleep(1500)
        val notices = unpackNotices()
        assertEquals(1, notices.size)
        assertEquals("Wrong password", notices[0].extras.getCharSequence(android.app.Notification.EXTRA_TEXT)?.toString())
    }

    @Test fun aBrokenArchiveSaysWhyInRedAndStaysPacked() {
        model.setSettings(model.settings.value.copy(unpackOn = true, notifyWhenFinished = true))
        val id = addDirect("$L/broken.zip")
        waitUntil(60) { model.rows.value.any { it.id == id && it.unpackFailed } }
        // The cause and the next step (§20); the row leaves out the name its title already shows (P6).
        val full = model.rows.value.single { it.id == id }.statusText
        assertEquals("The archive broken.zip is damaged. Restart to download it again", full)
        val why = "The archive is damaged. Restart to download it again"
        val line = com.dnklhrzmnn.herbsdownloadmanager.ui.rowLine(model.rows.value.single { it.id == id })
        assertTrue("the row's line repeats the name or drops the next step: \"$line\"", line.startsWith("$why ·"))
        // Only the whole name goes: an archive named "a" keeps the "a" of "archive".
        val short = model.rows.value.single { it.id == id }.let { it.copy(name = "a", statusText = "The archive a is damaged. Restart to download it again") }
        assertTrue(com.dnklhrzmnn.herbsdownloadmanager.ui.rowLine(short), com.dnklhrzmnn.herbsdownloadmanager.ui.rowLine(short).startsWith("$why ·"))
        waitFor(why)
        picture("row-failed", large = true)
        assertTrue("the archive stays when its unpack fails", File(archives, "broken.zip").exists())
        // Its notice names the archive in its title, so its line doesn't, and offers the step it names: Restart.
        waitUntil(10) { unpackNotices().isNotEmpty() }
        unpackNotices().single().let { n ->
            assertEquals("Couldn't unpack: broken.zip", n.extras.getCharSequence(android.app.Notification.EXTRA_TITLE)?.toString())
            assertEquals(why, n.extras.getCharSequence(android.app.Notification.EXTRA_TEXT)?.toString())
            assertEquals(listOf("Restart"), n.actions.orEmpty().map { it.title.toString() })
        }
        // Info's Archive line too sits under a title that names it.
        rule.runOnUiThread { Ui.last!!.go(Screen.Detail(id)) }
        rule.onNode(hasTestTag("archive-field") and androidx.compose.ui.test.hasAnyDescendant(hasText(why))).assertExists()
        picture("info-failed", large = true) { rule.onNodeWithTag("archive-field").inSight() }
        // Its finished notification says why (§20), in the phone's shade.
        if (shotsMode != null) {
            val device = androidx.test.uiautomator.UiDevice.getInstance(androidx.test.platform.app.InstrumentationRegistry.getInstrumentation())
            device.openNotification()
            val said = androidx.test.uiautomator.By.textContains("Restart to download it again")
            device.wait(androidx.test.uiautomator.Until.findObject(said), 10_000)
                ?: throw AssertionError("no notification saying the archive is damaged and what to do")
            // Expanded (its own expand button, found from its line up), so the picture shows the whole line. The shade
            // may still be settling: a stale view is looked up again.
            device.waitForIdle()
            for (attempt in 1..3) try {
                var card = device.findObject(said)
                while (card != null && card.findObject(androidx.test.uiautomator.By.res("android", "expand_button")) == null) card = card.parent
                card?.findObject(androidx.test.uiautomator.By.res("android", "expand_button"))?.click()
                break
            } catch (e: androidx.test.uiautomator.StaleObjectException) {
                device.waitForIdle()
            }
            device.waitForIdle()
            device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.text("Restart")), 5_000)
            save("notification-failed")
            device.pressBack()
        }
    }

    @Test fun theLongestFailureLinesFitTheirRowsWhole() {
        // The longest of §20's failures, in Spanish (the longer language), on the row at 1.0 and 1.3: each line keeps
        // its next step (three lines at most). The size and file-count stops can't be made on a phone, so the list is
        // saved with them, as a list the app quit with, and opened again.
        model.setSettings(model.settings.value.copy(unpackOn = true))
        val id = addDirect("$L/broken.zip")
        waitUntil(60) { model.rows.value.any { it.id == id && it.unpackFailed } }
        val broken = File(archives, "broken.zip")
        val failures = listOf(
            "Fotos de la boda.zip" to "Se detuvo: el archivo comprimido Fotos de la boda.zip ocuparía más de 1,0 TB descomprimido. Si confías en él, usa otra app",
            "Escaneos 2026.zip" to "Se detuvo: el archivo comprimido Escaneos 2026.zip tiene más de 100000 archivos. Si confías en él, usa otra app",
            "copia-antigua.rar" to "El archivo comprimido copia-antigua.rar usa una compresión que Herb's DM no puede leer: ábrelo con otra app",
        )
        val dataDir = model.dataDir
        val list = File(dataDir, "downloads.json")
        waitUntil { list.exists() && list.readText().contains("\"failed\"") }
        // The list closed (its last save done) by opening another, so nothing writes over the edit below.
        model = AppModel.reset(ctx, File(dataDir.parentFile, "elsewhere"), dl)
        val entries = org.json.JSONArray(list.readText())
        val first = entries.getJSONObject(0)
        failures.forEachIndexed { i, (name, message) ->
            val file = File(archives, name).also { broken.copyTo(it, overwrite = true) }
            entries.put(org.json.JSONObject(first.toString()).put("id", 900 + i).put("name", name).put("dest", file.path)
                .put("unpack", org.json.JSONObject().put("failed", message)))
        }
        list.writeText(entries.toString())
        model = AppModel.reset(ctx, dataDir, dl)
        assertEquals("the saved list's rows: ${list.readText()}", 4, model.rows.value.size.takeIf { it == 4 } ?: run { model.refresh(); Thread.sleep(2000); model.rows.value.size })
        androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, dataDir.path, "es") }
        restartApp()
        val lines = failures.map { (name, message) -> message.replace(" $name", "") }
        lines.forEach { waitFor(it.substringBefore(" ·").take(30), 60) }
        fun whole() = lines.forEach { line ->
            val node = rule.onNode(hasText(line, substring = true), useUnmergedTree = true).inSight()
            val layouts = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
            node.fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsActions.GetTextLayoutResult].action!!(layouts)
            val text = layouts.single()
            assertFalse("\"$line\" is cut short at font scale ${text.layoutInput.density.fontScale}", (0 until text.lineCount).any { text.isLineEllipsized(it) })
        }
        whole()
        fontScale(1.3f) { whole() }
        picture("rows-longest-es", large = true)
        androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, dataDir.path, null) }
    }

    @Test fun anUnpackShowsItsPercentInItsRowAndOnInfo() {
        model.setSettings(model.settings.value.copy(unpackOn = true))
        val id = addDirect("$L/many.zip")
        waitUntil(120) { (model.rows.value.single { it.id == id }.unpackPercent ?: 0u).toInt() > 0 }
        waitFor("Unpacking")
        // Only an unpack runs (the row is finished): the service keeps going, its notification says so.
        waitUntil(10) {
            // The progress notification has no tag: a "Finished" notice (tag finished) shares its id 1 with the first download.
            nm.activeNotifications.firstOrNull { it.id == Background.PROGRESS_ID && it.tag == null }?.notification?.let { n ->
                n.extras.getCharSequence(android.app.Notification.EXTRA_TITLE)?.toString() == "many.zip" &&
                    n.extras.getCharSequence(android.app.Notification.EXTRA_TEXT)?.toString()?.startsWith("Unpacking") == true
            } == true
        }
        picture("row-unpacking", large = true)
        waitUntil(600) { model.rows.value.single { it.id == id }.unpacked != null }
        assertEquals(60_000, File(archives, "Many").list()!!.size)
        // Its folder gone, Info offers Unpack again, and shows the percent while it runs (one unpack is too quick to
        // picture both the row and Info at two font sizes).
        assertTrue(File(archives, "Many").deleteRecursively())
        rule.runOnUiThread { Ui.last!!.go(Screen.Detail(id)) }
        // 48 dp tall at a large font size too (it was 43 at 1.3).
        fontScale(1.3f) {
            val b = rule.onNodeWithTag("unpack-button").inSight().fetchSemanticsNode()
            assertTrue("Unpack is ${b.size.height / ctx.resources.displayMetrics.density} dp tall", b.size.height >= 48 * ctx.resources.displayMetrics.density - 0.5f)
        }
        rule.onNodeWithTag("unpack-button").inSight().performClick()
        waitFor("Unpacking")
        picture("info-unpacking", large = true) { rule.onNodeWithTag("archive-field").inSight() }
        waitFor("Unpacked into Many", 600)
    }

    @Test fun anArchiveWithAPartMissingWaitsForIt() {
        model.setSettings(model.settings.value.copy(unpackOn = true))
        // Part 3 is in the list, not downloaded yet, as the core's own test has it.
        addDirect("$L/big.7z.003", start = false)
        addDirect("$L/big.7z.001")
        addDirect("$L/big.7z.002")
        waitFor("Waiting for part 3", 60)
        picture("row-waiting", large = true)
    }
}
