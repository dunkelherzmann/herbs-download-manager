package com.dnklhrzmnn.herbsdownloadmanager

import androidx.compose.ui.test.assertIsNotEnabled
import android.graphics.Bitmap
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextClearance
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
    companion object {
        /** Gecko reads its test preferences (the test sites' names) once, as it starts: before any test of the class. */
        @org.junit.BeforeClass @JvmStatic fun geckoPrefs() = BrowseTest.geckoPrefs()
    }

    private val mode = InstrumentationRegistry.getArguments().getString("shots")

    /** The rows read "Download" as on a phone (Designer round 4), from a private folder of that name: the shared one
     * holds other sessions' files. */
    override val downloadsName = "Download"

    // In Download: the test run uninstalls the app, and its own files with it.
    private val dir get() = File(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS), folder).apply { mkdirs() }

    /** Each run's own folder (shots.sh names it): other sessions' picture runs use the same emulator. */
    private val folder = InstrumentationRegistry.getArguments().getString("shotsDir") ?: "hdm-shots"

    /** The name of the one download this run saves into the shared Download folder ("test.bin"). */
    private var inDownload: String? = null

    /**
     * The phone goes back to light, as other sessions' runs expect it, and the download saved into Download goes: its
     * file under its own name (the core writes it there as it goes) and a copy's ".partial", nothing else: other
     * sessions' files are there too.
     */
    @get:org.junit.Rule val test = org.junit.rules.TestName()

    /** Do Not Disturb as it was before the run ("0" is off), put back after each test. */
    private var zen: String? = null

    /**
     * Do Not Disturb on while the pictures are taken: on my Pixel a messaging app's notification, with a person's
     * name, came over two pictures (bugs.md 2026-12-10). Off for the shade's pictures, which show the app's notifications:
     * a run killed partway could have left it on (shots.sh puts it back on exit too).
     */
    @org.junit.Before fun quiet() {
        if (mode == null) return
        zen = read("settings get global zen_mode").trim()
        // Off for the README's picture too: its moon would show, and the test fails on any other app's notification.
        dnd(test.methodName !in setOf("shade", "readmePictures"))
    }

    /** Do Not Disturb on (nothing may interrupt) or off; read to the end, or the command may not run. */
    private fun dnd(on: Boolean) { read("cmd notification set_dnd ${if (on) "none" else "off"}") }

    /** A shell command's output, read to its end: closed at once, a command can change nothing. */
    private fun read(command: String): String = android.os.ParcelFileDescriptor.AutoCloseInputStream(
        InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command)).use { String(it.readBytes()) }

    @org.junit.After fun lightAgain() {
        // As it was before the test (zen_mode 1 priority only, 2 total silence, 3 alarms only).
        try {
            zen?.let { read("cmd notification set_dnd ${mapOf("1" to "priority", "2" to "none", "3" to "alarms")[it] ?: "off"}") }
        } finally {
            if (mode != null) shell("cmd uimode night no")
        }
        val name = inDownload ?: return
        val download = File(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS).path)
        for (n in listOf(name, "$name.partial")) File(download, n).delete()
    }

    private fun save(name: String, bitmap: Bitmap) =
        File(dir, "$name-$mode.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }

    /** The screen as a picture, and beside it NAME-MODE.controls.json: each control's role, label, place and size. */
    private fun shot(name: String, wait: Long = 700, controls: Boolean = true) {
        rule.waitForIdle()
        Thread.sleep(wait)
        save(name, InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot())
        // A tooltip's popup leaves no Compose hierarchy to list while it's up: its picture comes without the list.
        if (!controls) return
        // A sheet or dialog's window can still be appearing: a few tries.
        val list = (1..10).firstNotNullOfOrNull { runCatching { controls() }.getOrElse { Thread.sleep(300); null } } ?: controls()
        File(dir, "$name-$mode.controls.json").writeText(list)
    }

    /** Back, as the gesture sends it (Espresso's waits for a window focus a sheet's window may hold). */
    private fun back() {
        InstrumentationRegistry.getInstrumentation().uiAutomation.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
        rule.waitForIdle()
        Thread.sleep(500)
    }

    /**
     * The keyboard put away with Back, as a user does, but only while it is up: with no keyboard Back closes the sheet
     * (a dark run once lost the Add sheet so, and found no Cancel). Typed text brings the keyboard up a moment later,
     * so it is waited for first; one that never came is left as it is.
     */
    private fun keyboardAway() {
        rule.waitForIdle()
        if ((1..30).none { imeUp() || run { Thread.sleep(100); false } }) return
        back()
        org.junit.Assert.assertTrue("the keyboard stayed up after Back", (1..30).any { !imeUp() || run { Thread.sleep(100); false } })
    }

    /** Whether the keyboard is up: the activity's insets, or the keyboard's own window (a sheet's window holds the field). */
    private fun imeUp(): Boolean {
        val automation = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation()).run { InstrumentationRegistry.getInstrumentation().uiAutomation }
        return keyboardShown() || automation.windows.any { it.type == android.view.accessibility.AccessibilityWindowInfo.TYPE_INPUT_METHOD }
    }

    private fun controls(): String = controlsOnScreen(rule, ctx.resources.displayMetrics.density)

    /** A long press's tooltip on an icon-only button, pictured, then let fade. */
    private fun tip(name: String, label: String) {
        rule.onAllNodesWithContentDescription(label, substring = true).onFirst().performTouchInput { longClick() }
        shot("tip-$name", wait = 300)
        // A tap on the title lets the tooltip go (it stays while the screen is untouched).
        rule.onAllNodesWithText("Downloads").onFirst().performClick()
        waitUntil { !rule.exists(":") }
    }

    private fun menu() = rule.onNodeWithContentDescription("Main menu").performClick()

    /**
     * Until the page's finds and the ad blocker's count stop changing (the same for 3 s): light and dark pictures then
     * show the same counts.
     */
    private fun foundSettled(page: com.dnklhrzmnn.herbsdownloadmanager.browser.Page) {
        runCatching { waitUntil(60) { !page.loading && !page.scanning } }
        var last: Any? = null
        var since = System.currentTimeMillis()
        val end = since + 60_000
        while (System.currentTimeMillis() < end) {
            val n = com.dnklhrzmnn.herbsdownloadmanager.ui.foundCount(page) to page.blocked
            if (n != last) { last = n; since = System.currentTimeMillis() }
            else if (System.currentTimeMillis() - since >= 3000 && !page.scanning) break
            Thread.sleep(250)
        }
    }

    /** The app in Spanish (Settings ▸ Language): the list, ☰, Settings, the Language page and a download's screen. */
    /** Downloads at the phone's largest text, empty and with downloads, in English and Spanish, in selection mode and
     *  Trash, and at the normal size beside them (SHOTS_TEST=largeTextPictures). */
    @Test fun largeTextPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        shot("en-downloads-normal-empty")
        fontScale(2f) {
            shot("en-downloads-large-empty")
            addDirect("$L/small.bin")
            addDirect("$NR/test.bin", start = false)
            waitUntil { model.rows.value.any { it.status.isFinished } }
            shot("en-downloads-large")
            InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, "es") }
            relaunch() // the list drawn anew in Spanish, as coming back from Settings ▸ Language does
            // The rows' words come with the next reading of the list, and the screen draws them a frame later: shot
            // at once, the picture drew the core's texts in English while its controls.json was Spanish (bugs.md).
            waitFor("En espera")
            Thread.sleep(1000)
            shot("es-downloads-large")
            InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, null) }
            relaunch()
            // The rows' words come with the next reading of the list, and the screen draws them a frame later.
            waitFor("Waiting")
            Thread.sleep(1000)
            val ui = com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!
            InstrumentationRegistry.getInstrumentation().runOnMainSync { ui.selection.add(model.rows.value.first().id) }
            shot("en-downloads-large-selected")
            InstrumentationRegistry.getInstrumentation().runOnMainSync { ui.selection.clear() }
            InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, "es") }
            relaunch()
            waitFor("En espera")
            Thread.sleep(1000)
            val spanish = com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!
            InstrumentationRegistry.getInstrumentation().runOnMainSync { spanish.selection.add(model.rows.value.first().id) }
            shot("es-downloads-large-selected")
            InstrumentationRegistry.getInstrumentation().runOnMainSync { spanish.selection.clear(); Words.pick(ctx, model.dataDir.path, null) }
            relaunch()
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Trash) }
            shot("en-trash-large")
            // The Trash with a file in it, picked, so its commands are lit; in Spanish too.
            model.trashNow(model.rows.value.filter { it.status.isFinished }.map { it.id })
            rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
            waitFor("small.bin")
            rule.onNodeWithText("small.bin").performClick()
            shot("en-trash-large-picked")
            InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, "es") }
            relaunch()
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Trash) }
            waitFor("small.bin")
            rule.onNodeWithText("small.bin").performClick()
            shot("es-trash-large-picked")
            InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, null) }
            relaunch()
            // The tab button with a two-digit count.
            InstrumentationRegistry.getInstrumentation().runOnMainSync { repeat(9) { com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.newTab() } }
            shot("en-tabs-count-large")
        }
    }

    /** Long names wrapping after - . _ in Downloads and the Trash, at the normal size and the largest text
     *  (SHOTS_TEST=longNamePictures). */
    @Test fun longNamePictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        // One address each: the same link twice is refused. The last one stays paused, with its bar.
        for ((url, name) in listOf("$L/small.bin" to "ubuntu-24.04.2-desktop-amd64.iso",
                                   "$M1/small.bin" to "photos-backup-october_2026-final-edited-version.zip",
                                   "$NR/test.bin" to "Big Buck Bunny 1080p.mp4"))
            model.core.add(url, emptyList(), dl.path, name, null, 4u, !url.startsWith(NR), null, false, false)
        model.refresh()
        waitUntil { model.rows.value.count { it.status.isFinished } == 2 }
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        fun language(code: String?) {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, code) }
            relaunch() // the list drawn anew in the language, as coming back from Settings ▸ Language does
        }
        fun trash() {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Trash) }
            waitFor("ubuntu-24.04.2-desktop-amd64.iso")
        }
        try {
            for (lang in listOf("en", "es")) {
                if (lang == "es") language("es")
                shot("$lang-long-names-normal")
                fontScale(2f) { shot("$lang-long-names-large") }
                selectionPictures(lang)
            }
            language(null)
            model.trashNow(model.rows.value.filter { it.status.isFinished }.map { it.id })
            rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
            for (lang in listOf("en", "es")) {
                if (lang == "es") language("es")
                trash()
                shot("$lang-trash-long-names-normal")
                // Select all, a word over the files: picked all (it reads Deselect all), then none again; Spanish's
                // longer words at text scale 1.3.
                val (all, none) = if (lang == "en") "Select all" to "Deselect all" else "Seleccionar todo" to "Deseleccionar todo"
                fun tips() {
                    rule.onNodeWithText(all).performClick()
                    shot("$lang-trash-deselect-all")
                    rule.onNodeWithText(none).performClick()
                    shot("$lang-trash-select-all")
                }
                if (lang == "en") tips() else fontScale(1.3f) { tips() }
                fontScale(2f) { shot("$lang-trash-long-names-large") }
            }
        } finally {
            language(null)
        }
    }

    /**
     * Selection mode's six commands, Select all and the three questions in the list's language, at 100% and 200%; then
     * a download's own screen at 200% (Designer, H28: the Spanish row was not pictured).
     */
    private fun selectionPictures(lang: String) {
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        rule.onNodeWithText("ubuntu-24.04.2-desktop-amd64.iso").performTouchInput { longClick() }
        rule.waitForIdle()
        device.pressBack() // the long-press menu goes; the download stays selected
        rule.waitForIdle()
        shot("$lang-selection-normal")
        fontScale(2f) { shot("$lang-selection-large") }
        rule.onNodeWithTag("select-all").performClick()
        shot("$lang-selection-all")
        if (lang == "es") {
            for ((word, name) in listOf("Quitar" to "remove", "Papelera" to "trash-question", "Eliminar" to "delete")) {
                rule.onNode(hasText(word) and hasClickAction()).performClick()
                shot("es-$name")
                rule.onNode(hasText("Cancelar") and hasAnyAncestor(isDialog())).performClick()
            }
        }
        device.pressBack() // out of selection mode
        rule.waitForIdle()
        val id = model.rows.value.first { it.name == "ubuntu-24.04.2-desktop-amd64.iso" }.id
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Detail(id))
        }
        rule.waitForIdle()
        fontScale(2f) { shot("$lang-detail-large") }
        device.pressBack()
        rule.waitForIdle()
    }

    /** The other screens large text changes, and the changed rows at the normal size beside them
     *  (SHOTS_TEST=largeTextMorePictures). */
    @Test fun largeTextMorePictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        addDirect("$L/small.bin")
        addDirect("$NR/test.bin", start = false)
        waitUntil { model.rows.value.any { it.status.isFinished } }
        val done = model.rows.value.first { it.status.isFinished }.id
        fun onMain(what: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(what)
        fun ui() = com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!
        fun language(code: String?) {
            onMain { Words.pick(ctx, model.dataDir.path, code) }
            relaunch()
            Thread.sleep(1000)
        }
        fun screen(name: String, s: com.dnklhrzmnn.herbsdownloadmanager.ui.Screen) {
            onMain { ui().go(s) }
            Thread.sleep(800)
            shot(name)
            rule.runOnUiThread { ui().back() }
        }
        val detail = com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Detail(done)
        val history = com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.History
        // The normal size.
        shot("en-downloads-normal")
        onMain { ui().selection.add(done) }
        shot("en-downloads-normal-selected")
        onMain { ui().selection.clear() }
        screen("en-detail-normal", detail)
        screen("en-history-normal-empty", history)
        screen("en-favorites-normal-empty", com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Favorites)
        // The largest text.
        fontScale(2f) {
            screen("en-detail-large", detail)
            language("es")
            val downloadsHint = com.dnklhrzmnn.herbsdownloadmanager.t("main.searchDownloads")
            rule.searchField().performTextInput("test")
            keyboardFor(rule.searchField())
            shot("es-downloads-large-typed")
            rule.onNodeWithContentDescription(downloadsHint).performTextClearance()
            shot("es-downloads-large-search")
            rule.onNodeWithTag("close-search").performClick()
            androidx.test.espresso.Espresso.closeSoftKeyboard()
            rule.waitForIdle()
            screen("es-detail-large", detail)
            screen("es-history-large-empty", history)
            model.places.visit("https://example.com/", "Example Domain")
            screen("es-history-large", history)
            val favorites = com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Favorites
            screen("es-favorites-large-empty", favorites)
            // A word typed in each search field, beside the empty hints.
            onMain { ui().go(history) }
            rule.searchField().performTextInput("exa")
            shot("es-history-large-typed")
            androidx.test.espresso.Espresso.closeSoftKeyboard()
            rule.runOnUiThread { ui().back() }
            rule.waitForIdle()
            narrowPhone {
                // Downloads' search on a 320 dp phone: the hint whole on one line (bugs.md).
                keyboardFor(rule.searchField())
                shot("es-downloads-large-search-narrow")
                rule.onNodeWithTag("close-search").performClick()
                androidx.test.espresso.Espresso.closeSoftKeyboard()
                rule.waitForIdle()
                screen("es-history-large-narrow", history)
                screen("es-favorites-large-empty-narrow", favorites)
                // A server's login box, its words whole on a narrow phone.
                val login = addDirect("$L/login.bin")
                waitFor(com.dnklhrzmnn.herbsdownloadmanager.t("login.heading", "host" to android.net.Uri.parse(L).host), 60)
                shot("es-login-large-narrow")
                // Its heading and text scroll above the fields, with a scroll bar: scrolled to the end of the text.
                rule.onNodeWithTag("login-text", useUnmergedTree = true).performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.ScrollBy) { it(0f, 10_000f) }
                shot("es-login-large-narrow-scrolled")
                rule.onNode(hasText(com.dnklhrzmnn.herbsdownloadmanager.t("common.cancel")) and hasClickAction()).performClick()
                model.core.remove(listOf(login), true)
                model.refresh()
            }
            language(null)
        }
        // The Trash with a picked file at the normal size.
        model.trashNow(listOf(done))
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        onMain { ui().go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Trash) }
        waitFor("small.bin")
        rule.onNodeWithText("small.bin").performClick()
        shot("en-trash-normal-picked")
    }

    /** History with its 🔍 in the top app bar, its search open, and Favorites in Spanish, at the normal size and at the
     *  largest text on a 320 dp phone (SHOTS_TEST=historyFavoritesPictures). */
    @Test fun historyFavoritesPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        fun onMain(what: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(what)
        fun ui() = com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!
        fun screen(name: String, s: com.dnklhrzmnn.herbsdownloadmanager.ui.Screen, then: () -> Unit = {}) {
            onMain { ui().go(s) }
            Thread.sleep(800)
            shot(name)
            then()
            rule.runOnUiThread { ui().back() }
            rule.waitForIdle()
        }
        val history = com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.History
        val favorites = com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Favorites
        val now = System.currentTimeMillis()
        model.places.visit("https://media.example.org/podcast", "Release notes podcast", now - 26 * 3_600_000L)
        model.places.visit("https://www.blender.org/", "Blender 4.3", now - 3_600_000L)
        model.places.visit("https://ubuntu.com/download/desktop", "Download Ubuntu Desktop", now - 120_000L)
        model.places.visit("https://example.com/", "Example Domain", now)
        screen("en-history", history) {
            keyboardFor(rule.searchField())
            rule.searchField().performTextInput("ubuntu")
            Thread.sleep(500)
            shot("en-history-search")
            androidx.test.espresso.Espresso.closeSoftKeyboard()
        }
        onMain { Words.pick(ctx, model.dataDir.path, "es") }
        relaunch()
        Thread.sleep(1000)
        screen("es-favorites-empty", favorites)
        fontScale(2f) {
            narrowPhone {
                screen("es-favorites-empty-large-narrow", favorites)
                screen("es-history-large-narrow", history)
                model.places.addFavorite("https://example.com/", "Example Domain")
                screen("es-favorites-large-narrow", favorites)
            }
        }
        onMain { Words.pick(ctx, model.dataDir.path, null) }
    }

    /** The large-text lows left from #142, in English and Spanish (SHOTS_TEST=largeTextLowsPictures): the header's
     *  status line, a History row, an empty filter, the locked Site Logins, and the empty screens' headings. */
    @Test fun largeTextLowsPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        fun onMain(what: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(what)
        fun ui() = com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!
        fun screen(name: String, s: com.dnklhrzmnn.herbsdownloadmanager.ui.Screen) {
            onMain { ui().go(s) }
            Thread.sleep(800)
            shot(name)
            rule.runOnUiThread { ui().back() }
            rule.waitForIdle()
        }
        val history = com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.History
        val favorites = com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Favorites
        shot("en-empty-downloads")
        screen("en-empty-history", history)
        screen("en-empty-favorites", favorites)
        model.places.visit("https://example.com/", "Example Domain")
        fontScale(2f) {
            for (lang in listOf("en", "es")) {
                onMain { Words.pick(ctx, model.dataDir.path, lang) }
                relaunch()
                onMain { ui().home() }
                Thread.sleep(1000)
                shot("$lang-status-large")
                narrowPhone {
                    shot("$lang-status-large-narrow")
                    screen("$lang-history-large-narrow", history)
                }
                screen("$lang-history-large", history)
            }
            onMain { Words.pick(ctx, model.dataDir.path, null) }
            relaunch()
            addDirect("$NR/test.bin", start = false)
            onMain { ui().home() }
            waitFor("test.bin")
            for (lang in listOf("en", "es")) {
                onMain { Words.pick(ctx, model.dataDir.path, lang) }
                relaunch()
                waitFor("test.bin")
                onMain { model.setFilter(com.dnklhrzmnn.herbsdownloadmanager.core.Filter.FINISHED) }
                Thread.sleep(800)
                shot("$lang-nothing-here-large")
                narrowPhone { shot("$lang-nothing-here-large-narrow") }
                onMain { model.setFilter(com.dnklhrzmnn.herbsdownloadmanager.core.Filter.ALL) }
                // A search with no match, keyboard up: the column starts under the chips (search.svg's second phone).
                narrowPhone {
                    rule.searchField().performTextInput("a long search word")
                    keyboardFor(rule.searchField())
                    shot("$lang-search-nothing-large-narrow")
                    rule.onNodeWithTag("close-search").performClick()
                    androidx.test.espresso.Espresso.closeSoftKeyboard()
                    rule.waitForIdle()
                }
            }
            onMain { Words.pick(ctx, model.dataDir.path, null) }
            relaunch()
        }
    }

    /** About with the "as is" notice and its Licence, in English and Spanish (SHOTS_TEST=aboutPictures). */
    @Test fun aboutPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        for (lang in listOf("en", "es")) {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, lang) }
            rule.waitForIdle()
            rule.onNodeWithContentDescription(t("parts.mainMenu")).performClick()
            rule.onNodeWithText(t("menu.about")).inSight().performClick()
            shot("$lang-about")
            rule.onNodeWithText(t("about.licence")).inSight().performClick()
            shot("$lang-licence")
            scrollDialogToEnd()
            shot("$lang-licence-end")
            rule.onNodeWithText(t("common.ok")).performClick()
            rule.onNodeWithText(t("common.ok")).performClick()
        }
        InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, null) }
        // About at the phone's largest text (Settings ▸ Display ▸ Font size, 2.0 on Android 16): it scrolls.
        shell("settings put system font_scale 2.0")
        try {
            waitUntil { ctx.resources.configuration.fontScale > 1.9f }
            Thread.sleep(2000)
            rule.onNodeWithContentDescription(t("parts.mainMenu")).performClick()
            rule.onNodeWithText(t("menu.about")).inSight().performClick()
            shot("en-about-large")
            scrollDialogToEnd()
            shot("en-about-large-end")
            rule.onNodeWithText(t("common.ok")).performClick()
        } finally {
            shell("settings put system font_scale 1.0")
        }
    }

    /** Scrolls the open dialog's text to its end: the scroller holding About's "By" line or Licence's heading, not the
     *  list behind the dialog (a swipe there can't be injected into the dialog's window). */
    private fun scrollDialogToEnd() {
        rule.onNode(
            androidx.compose.ui.test.hasScrollAction() and androidx.compose.ui.test.hasAnyDescendant(
                androidx.compose.ui.test.hasText(t("about.by")) or androidx.compose.ui.test.hasText(t("about.licence.mit")),
            ),
            useUnmergedTree = true, // the dialog's card is clickable, so its texts merge into it
        ).performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.ScrollBy) { it(0f, 100_000f) }
        rule.waitForIdle()
    }

    @Test fun spanishPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        val go = { screen: com.dnklhrzmnn.herbsdownloadmanager.ui.Screen ->
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.go(screen) }
        }
        InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, "es") }
        rule.waitForIdle()
        shot("es-main-empty")
        model.startQueue()
        model.setSettings(model.settings.value.copy(speedLimit = 3_000_000uL))
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.any { it.status.isFinished } }
        val slow = addDirect("$L/slow.bin")
        addDirect("$NR/test.bin")
        addDirect("$M1/small.bin", start = false)
        waitUntil { model.rows.value.count { it.status.isRunning } >= 2 }
        Thread.sleep(2500)
        shot("es-main")
        rule.onNodeWithContentDescription(t("parts.mainMenu")).performClick()
        shot("es-main-menu")
        back()
        go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Detail(slow))
        Thread.sleep(1500)
        shot("es-detail")
        go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Settings)
        shot("es-settings")
        // ←'s tooltip in Spanish: the control's name, then where it goes back to.
        rule.onNodeWithContentDescription(t("bars.navigateUp")).performTouchInput { longClick() }
        shot("es-tip-settings-back", wait = 300)
        waitGone(t("bars.navigateUp") + ":", 15)
        rule.onNodeWithText(t("settings.subtitles")).performScrollTo()
        shot("es-settings-2")
        rule.onNodeWithText(t("settings.serverLimits")).performScrollTo()
        shot("es-settings-3")
        repeat(3) { rule.onAllNodes(androidx.compose.ui.test.SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange)).onFirst().performTouchInput { swipeUp() } }
        shot("es-settings-4")
        // An imported language (a translator's German file with two texts) with its Remove button, and Remove's question.
        com.dnklhrzmnn.herbsdownloadmanager.core.languageImport(model.dataDir.path,
            org.json.JSONObject().put("language.code", "de").put("language.name", "Deutsch").put("languages.title", "Sprache").put("filter.paused", "Angehalten").toString())
        go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Language)
        shot("es-language")
        rule.onNodeWithContentDescription(t("languages.remove.tip", "language" to "Deutsch")).performClick()
        shot("es-language-remove")
        rule.onNodeWithText(t("common.cancel")).performClick()
        rule.onNodeWithContentDescription(t("languages.remove.tip", "language" to "Deutsch")).performTouchInput { longClick() }
        shot("es-language-tip", wait = 300, controls = false)
        // A tap elsewhere lets the tooltip go (it stays while the screen is untouched).
        rule.onNodeWithText(t("languages.howTo")).performClick()
        waitUntil { !shown(androidx.compose.ui.test.hasText(t("languages.remove.tip", "language" to "Deutsch"))) }
        importResults("es")
        InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, null) }
        Thread.sleep(800)
        shot("language")
        rule.onNodeWithContentDescription("Remove Deutsch").performClick()
        shot("language-remove")
        rule.onNodeWithText("Cancel").performClick()
        importResults("en")
        InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.back() }
        rule.onNodeWithText("Language").assertExists()
        shot("settings-language")
        model.stopQueue()
        model.pause(model.rows.value.map { it.id })
    }

    /** Import's result dialog, as an import of a German file says it: all texts, then some left out and named. */
    private fun importResults(prefix: String) {
        val dir = model.dataDir.path
        val english = org.json.JSONObject(com.dnklhrzmnn.herbsdownloadmanager.core.englishLanguageFile())
        val whole = org.json.JSONObject(english.toString()).put("language.code", "de").put("language.name", "Deutsch")
        val part = org.json.JSONObject().put("language.code", "de").put("language.name", "Deutsch").put("languages.title", "Sprache")
            .put("status.failed", "Fehler ({grund})").put("menu.oldCommand", "Alt")
        for ((name, json) in listOf("all" to whole, "some" to part)) {
            val text = com.dnklhrzmnn.herbsdownloadmanager.core.languageImport(dir, json.toString()).message
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.languageMessage = text }
            shot("$prefix-import-$name".removePrefix("en-"))
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.languageMessage = null }
        }
    }

    @Test fun pictures() {
        assumeTrue(mode != null)
        // Light or dark set here, while this run has the emulator: other sessions' runs share its setting.
        uiMode(mode == "dark")
        waitFor("No downloads yet")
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
        tip("new", "New download")
        tip("menu", "Main menu")
        tip("row", "Pause ")
        tip("queue", "Stop queue")
        statusBar()
        // The bar's Browser slot (Designer on B1; its label is also a page tab's word, so by its tag).
        rule.onNodeWithTag("browser-button").performTouchInput { longClick() }
        waitFor("Browser: ")
        shot("tip-browser", wait = 300)
        rule.onAllNodesWithText("Downloads").onFirst().performClick()
        waitUntil { !rule.exists("Browser: ") }
        // Rows in the other states, each with its button: Paused (Resume), Failed (Retry) and Waiting.
        model.stopQueue()
        waitUntil { rule.onAllNodesWithContentDescription("Start queue").fetchSemanticsNodes().isNotEmpty() }
        tip("queue-start", "Start queue")
        // The tooltips' waits can let every download finish first: then one more is started to pause.
        val paused = model.rows.value.firstOrNull { it.status.isRunning }?.id
            ?: addDirect("$L/slow.bin").also { id -> waitUntil { model.rows.value.first { it.id == id }.status.isRunning } }
        model.pause(listOf(paused))
        addDirect("$L/no-such-file.bin")
        addDirect("$L/slow.bin", start = false)
        waitUntil { model.rows.value.any { it.status.isFailed } && model.rows.value.first { it.id == paused }.status.isPaused }
        shot("main-states")
        // (Here, not with the tips above: its wait let the running download finish before the states.)
        tip("search", "Search downloads")
        // The end of a list longer than the screen (Designer round 5): room under the last row, clear of +. The
        // extra rows never start, and go without a note once pictured.
        val extra = listOf("sum.bin", "small.bin", "sum.bin", "small.bin").map { addDirect("$L/$it", start = false) }
        repeat(3) { rule.onAllNodes(androidx.compose.ui.test.SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange)).onFirst().performTouchInput { swipeUp() } }
        Thread.sleep(1000)
        shot("main-end")
        model.core.remove(extra, false)
        model.refresh()
        model.resume(listOf(paused))
        model.startQueue()
        model.vpnChanged(false)
        waitFor("No VPN is on")
        shot("vpn")
        model.dismissVpnNote()
        rule.searchField().performTextInput("slow")
        keyboardFor(rule.searchField())
        shot("search")
        // ←'s tooltip in the open search (a tap on the chips' row lets it go).
        rule.onNodeWithTag("close-search").performTouchInput { longClick() }
        shot("tip-search-close", wait = 300)
        rule.onAllNodesWithText("All", substring = true).onFirst().performClick()
        waitUntil { !rule.exists("Close search:") }
        // ✕'s tooltip, with the words still typed.
        rule.onNodeWithContentDescription("Clear search").performTouchInput { longClick() }
        shot("tip-search-clear", wait = 300)
        rule.onAllNodesWithText("All", substring = true).onFirst().performClick()
        waitUntil { !rule.exists("Clear search:") }
        rule.onNodeWithContentDescription("Clear search").performClick()
        rule.onNodeWithTag("close-search").performClick()
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        // More for an unfinished download (Designer round 4): its own commands, Add Mirror… and Connections.
        selectRow("test.bin")
        rule.onNodeWithText("More").performClick()
        shot("more-unfinished")
        back()
        rule.onNodeWithContentDescription("Leave selection").performClick()
        selectRow("small.bin")
        shot("selection")
        rule.onNodeWithText("More").performClick()
        shot("selection-more")
        back()
        // The three questions: Remove, Trash and Delete (enhancements.md 2026-12-08).
        for ((word, name) in listOf("Remove" to "remove", "Trash" to "trash-question", "Delete" to "delete")) {
            rule.onNode(hasText(word) and hasClickAction()).performClick()
            shot(name)
            rule.onNode(hasText("Cancel") and hasAnyAncestor(isDialog())).performClick()
        }
        rule.onNodeWithContentDescription("Leave selection").performClick()
        menu()
        shot("main-menu")
        rule.onNodeWithText("Tasks").performClick()
        shot("main-menu-tasks")
        rule.onNodeWithText("Remove").performClick()
        shot("main-menu-tasks-remove")
        back()
        menu()
        rule.onNodeWithText("File").performClick()
        shot("main-menu-file")
        back()
        menu()
        rule.onNodeWithText("Help").performClick()
        shot("main-menu-help")
        back()
        // Exit asks only while something downloads.
        if (model.rows.value.none { it.status.isRunning }) addDirect("$L/slow.bin")
        waitUntil { model.rows.value.any { it.status.isRunning } }
        menu()
        rule.onNodeWithText("Exit").performClick()
        shot("quit")
        rule.onNodeWithText("Cancel").performClick()
        // As on a phone: Save to is Download (the tests' own folder has a long private path).
        val download = android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS).path
        model.rememberFolder(download)
        rule.onNodeWithContentDescription("New download").performClick()
        rule.onNodeWithTag("link").performTextInput("$L/small.bin")
        waitFor("resumable")
        keyboardAway()
        shot("add-sheet")
        // The folder button's and the stepper's tooltips (a tap on the sheet's title lets each go), then mirrors added
        // (Designer round 7).
        for ((name, label) in listOf("folder" to "Choose folder", "stepper" to "Fewer connections")) {
            rule.onNodeWithContentDescription(label).performTouchInput { longClick() }
            shot("tip-$name", wait = 300)
            rule.onAllNodesWithText("New download").onFirst().performClick()
            waitUntil { !rule.exists("$label: ") }
        }
        rule.onNodeWithText("+ Add").performClick()
        rule.onNode(hasText("Mirror") and hasSetTextAction()).performTextInput("$M1/small.bin")
        keyboardAway()
        shot("add-sheet-mirror")
        rule.onNodeWithText("+ Add").performClick()
        rule.onAllNodes(hasText("Mirror") and hasSetTextAction()).onLast().performTextInput("$NR/small.bin")
        keyboardAway()
        shot("add-sheet-mirrors")
        rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
        waitGone("New download")
        File(download, "small.bin").delete()
        // A running download without ranges (one connection, the whole file): a finished one would open its file.
        // Into Download, as on a phone, so Info ▸ Folder and Settings ▸ Save to read "Download"; what it leaves
        // there goes at the end.
        // A link and a name of its own: the same link would join an unfinished test.bin as its mirror.
        val id = model.core.add("$NR/test.bin?for=pictures", emptyList(), download, "ubuntu-test.bin", null, 4u, true, null, false, false).id
        model.refresh()
        inDownload = model.rows.value.first { it.id == id }.name
        waitUntil { model.rows.value.first { it.id == id }.status.isRunning }
        // Newest first: the list's first row of that name is this one.
        rule.onAllNodesWithText(model.rows.value.first { it.id == id }.name).onFirst().performClick()
        Thread.sleep(1500)
        shot("detail")
        rule.onNodeWithText("Connections").performClick()
        shot("detail-connections")
        rule.onNodeWithText("Mirrors").performClick()
        shot("detail-mirrors")
        rule.onNode(hasText("Options") and hasClickAction()).performClick()
        shot("detail-options")
        rule.onNodeWithText("Info").performClick()
        rule.onNodeWithContentDescription("Navigate up").performClick()
        menu()
        // Save to is Download, as on a phone, for these pictures only.
        val settingsBefore = model.settings.value
        model.setSettings(settingsBefore.copy(saveTo = download))
        rule.onNodeWithText("Settings").performClick()
        shot("settings")
        // Notifications and Streams, between the first picture and the last.
        rule.onNodeWithText("Subtitles").performScrollTo()
        shot("settings-2")
        rule.onNodeWithText("Server limits").performScrollTo()
        shot("settings-3")
        // The very end: Network ▸ Only on Wi-Fi.
        rule.onNodeWithContentDescription("Only on Wi-Fi").performScrollTo()
        repeat(2) { rule.onAllNodes(androidx.compose.ui.test.SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange)).onFirst().performTouchInput { swipeUp() } }
        Thread.sleep(800)
        shot("settings-4")
        rule.onNodeWithContentDescription("Navigate up").performClick()
        model.setSettings(model.settings.value.copy(saveTo = settingsBefore.saveTo))
        model.pause(listOf(id))
        model.rememberFolder(dl.path)
        waitUntil { !model.rows.value.first { it.id == id }.status.isRunning }
        model.trashNow(model.rows.value.filter { it.status.isFinished }.map { it.id })
        menu()
        rule.onNodeWithText("Trash").performClick()
        waitFor("small.bin")
        rule.onNodeWithText("small.bin").performClick()
        shot("trash")
        rule.onNodeWithText("Empty trash").performClick()
        shot("trash-empty")
        rule.onNodeWithText("Cancel").performClick()
        rule.onNodeWithContentDescription("Navigate up").performClick()
        menu()
        rule.onNodeWithText("About Herb's Download Manager").performClick()
        shot("about")
        rule.onNodeWithText("Licence").inSight().performClick()
        shot("licence")
        rule.onNodeWithText("OK").performClick()
        rule.onNodeWithText("OK").performClick()
        icons()
        filesApp()
        ui()
    }

    private fun shell(command: String) =
        InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command).close()

    /** Sets the phone's light or dark mode and waits until the app's screen follows it. */
    private fun uiMode(dark: Boolean) {
        shell("cmd uimode night ${if (dark) "yes" else "no"}")
        val night = android.content.res.Configuration.UI_MODE_NIGHT_YES
        waitUntil { (ctx.resources.configuration.uiMode and android.content.res.Configuration.UI_MODE_NIGHT_MASK == night) == dark }
        Thread.sleep(1500)
    }

    /** Android's own Files app in the same mode: the colours the app's light and dark follow (design.md 4). */
    private fun filesApp() {
        shell("am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n com.google.android.documentsui/com.android.documentsui.files.FilesActivity")
        Thread.sleep(3000)
        save("files-app", InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot())
        shell("am force-stop com.google.android.documentsui")
    }

    /**
     * The status bar while downloading: a notification posted with the app's small icon (by the test: the background
     * service that posts it isn't built yet), pictured as Android draws it, the top of the screen only.
     */
    private fun statusBar() {
        val test = ctx
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            InstrumentationRegistry.getInstrumentation().uiAutomation.grantRuntimePermission(test.packageName, android.Manifest.permission.POST_NOTIFICATIONS)
        }
        val nm = test.getSystemService(android.app.NotificationManager::class.java)
        nm.createNotificationChannel(android.app.NotificationChannel("shots", "Pictures", android.app.NotificationManager.IMPORTANCE_LOW))
        val n = android.app.Notification.Builder(test, "shots")
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("Herb's DM · 1.4 MB/s").setContentText("slow.bin").setOngoing(true).build()
        // Do Not Disturb hides the icon from the status bar: off for this picture only.
        dnd(false)
        try {
            nm.notify(1, n)
            Thread.sleep(1500)
            val screen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
            save("statusbar", Bitmap.createBitmap(screen, 0, 0, screen.width, (120 * ctx.resources.displayMetrics.density).toInt()))
            nm.cancel(1)
        } finally { dnd(true) }
    }

    /**
     * The app's icons as the phone draws them: the adaptive icon in the phone's mask (48 and 96 dp), the themed icon
     * (Android 13 and later, its one-colour layer in the wallpaper's colours) and the notification's small icon (24 and
     * 48 dp, white on a dark bar and dark on a light one, as Android tints it).
     */
    private fun icons() {
        val d = ctx.resources.displayMetrics.density
        val dark = mode == "dark"
        val bmp = Bitmap.createBitmap((400 * d).toInt(), (330 * d).toInt(), Bitmap.Config.ARGB_8888)
        val c = android.graphics.Canvas(bmp)
        c.drawColor(if (dark) 0xFF1C1B1F.toInt() else 0xFFFFFFFF.toInt())
        val label = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
            textSize = 14 * d; color = if (dark) 0xFFE6E1E5.toInt() else 0xFF1C1B1F.toInt()
        }
        fun draw(dr: android.graphics.drawable.Drawable, x: Float, y: Float, size: Float) {
            dr.setBounds((x * d).toInt(), (y * d).toInt(), ((x + size) * d).toInt(), ((y + size) * d).toInt()); dr.draw(c)
        }
        val launcher = ctx.packageManager.getApplicationIcon(ctx.packageName)
        c.drawText("Launcher icon", 16 * d, 24 * d, label)
        draw(launcher.constantState!!.newDrawable().mutate(), 16f, 36f, 48f)
        draw(launcher.constantState!!.newDrawable().mutate(), 80f, 36f, 96f)
        if (android.os.Build.VERSION.SDK_INT >= 33 && launcher is android.graphics.drawable.AdaptiveIconDrawable && launcher.monochrome != null) {
            c.drawText("Themed icon", 200 * d, 24 * d, label)
            val bg = ctx.getColor(if (dark) android.R.color.system_neutral1_800 else android.R.color.system_accent1_100)
            val fg = ctx.getColor(if (dark) android.R.color.system_accent1_100 else android.R.color.system_accent1_700)
            for ((x, size) in listOf(200f to 48f, 264f to 96f)) {
                val mask = android.graphics.Path(launcher.iconMask)
                val m = android.graphics.Matrix().apply { setScale(size * d / 100f, size * d / 100f); postTranslate(x * d, 36 * d) }
                // The mask comes in a 100-unit box; drawn at the icon's size and place.
                mask.transform(m)
                c.save(); c.clipPath(mask); c.drawColor(bg)
                val mono = launcher.monochrome!!.constantState!!.newDrawable().mutate()
                mono.setTint(fg)
                // Its layer is 108 dp of which the mask shows the inner 72 (layout.md): drawn 1.5 times the icon's size.
                draw(mono, x - size / 4, 36f - size / 4, size * 1.5f)
                c.restore()
            }
        }
        c.drawText("Notification small icon, 24 and 48 dp", 16 * d, 172 * d, label)
        for ((i, bar) in listOf(0xFF1C1B1F.toInt(), 0xFFF3EDF7.toInt()).withIndex()) {
            val y = 184f + i * 70f
            val p = android.graphics.Paint().apply { color = bar }
            c.drawRect(16 * d, y * d, 380 * d, (y + 60) * d, p)
            for ((x, size) in listOf(32f to 24f, 72f to 48f)) {
                val small = ctx.getDrawable(R.drawable.ic_notification)!!.mutate()
                small.setTint(if (i == 0) 0xFFFFFFFF.toInt() else 0xFF1C1B1F.toInt())
                draw(small, x, y + (60 - size) / 2, size)
            }
        }
        save("icons", bmp)
    }

    /** Browse (layout.md [41–45]): the page, the ad blocker's panel, Found on this page, and a page's download. */
    /** Thumbnails in the list and a download's long-press menu (enhancements.md 2026-12-03). */
    @Test fun thumbnailsAndRowMenuPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        for (n in listOf("picture.png", "clip.mp4", "song.mp3", "plain.mp3", "small.bin")) {
            addDirect(if (n == "small.bin") "$L/small.bin" else "$L/thumbs/$n")
        }
        waitUntil(60) { model.rows.value.size == 5 && model.rows.value.all { it.status.isFinished } }
        rule.waitUntil(20_000) { rule.onAllNodes(androidx.compose.ui.test.hasTestTag("thumbnail"), useUnmergedTree = true).fetchSemanticsNodes().size == 3 }
        shot("list-thumbnails")
        rule.onNodeWithText("picture.png").performTouchInput { longClick() }
        shot("row-menu", wait = 400)
    }

    /**
     * The README's picture (AS1): a real day's list from hd-mock's /readme/ files, believable names and sizes in every
     * state: a Linux ISO downloading with its bar moving, a podcast episode paused partway, a backup archive waiting
     * in the queue, and photos, a video, a song and documents finished. Taken on the emulator
     * (`HDM_DEVICE=emulator SHOTS_TEST=readmePictures sh android/scripts/shots.sh`) with Android's demo-mode status bar
     * (a fixed clock, full Wi-Fi and battery, no notification icons, HDM's own too): a Pixel's showed other apps'
     * notifications, mute and Do Not Disturb.
     */
    @Test fun readmePictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        val allowed = read("settings get global sysui_demo_allowed").trim()
        fun demo(vararg extras: String) = read("am broadcast -a com.android.systemui.demo ${extras.joinToString(" ")}")
        val MiB = 1uL shl 20
        val before = model.settings.value
        fun rows() = model.rows.value.map { "${it.name} ${it.status} ${it.downloaded} of ${it.size}" }
        fun row(id: ULong) = model.rows.value.first { it.id == id }
        try {
            read("settings put global sysui_demo_allowed 1")
            demo("-e command enter")
            demo("-e command clock -e hhmm 1015")
            demo("-e command battery -e level 100 -e plugged false")
            demo("-e command network -e wifi show -e level 4 -e fully true")
            // No mobile network: demo mode draws its icon white on light mode's light bar.
            demo("-e command network -e mobile hide")
            demo("-e command notifications -e visible false")
            demo("-e command status -e volume hide -e bluetooth hide -e location hide -e alarm hide -e mute hide -e zen hide")
            model.setSettings(before.copy(speedLimit = null))
            // Oldest first: the list shows the newest at the top.
            val finished = listOf("meeting-notes.docx", "quarterly-report-q3.pdf", "NewPipe_v0.27.6.apk", "IMG_20261206_102947.jpg",
                "lofi-beats-vol-3.mp3", "sunset-timelapse.mp4", "IMG_20261207_181233.jpg")
            for (n in finished) {
                val id = addDirect("$L/readme/$n")
                runCatching { waitUntil(60) { row(id).status.isFinished } }.onFailure { throw AssertionError("$n: ${rows()}", it) }
            }
            rule.waitUntil(20_000) { rule.onAllNodes(androidx.compose.ui.test.hasTestTag("thumbnail"), useUnmergedTree = true).fetchSemanticsNodes().size == 4 }
            // The episode (1 MiB/s a connection) paused about a third of the way in.
            val episode = addDirect("$L/readme/tech-talk-episode-142.mp3")
            runCatching { waitUntil(60) { row(episode).downloaded >= 19uL * MiB } }.onFailure { throw AssertionError("episode: ${rows()}", it) }
            model.pause(listOf(episode))
            // The archive queued, then the ISO downloading (so it leads the list, newest first); with one download at
            // a time the archive waits behind it once the queue runs.
            model.setSettings(model.settings.value.copy(downloadsAtOnce = 1u))
            val archive = addDirect("$L/readme/project-backup-2026-12.zip", start = false)
            val iso = addDirect("$L/readme/debian-13.2.0-amd64-netinst.iso")
            runCatching { waitUntil(30) { row(iso).downloaded > 0uL } }.onFailure { throw AssertionError("iso: ${rows()}", it) }
            model.startQueue()
            runCatching {
                waitUntil(90) {
                    row(episode).status.isPaused && row(archive).status.isWaiting &&
                        row(iso).status is com.dnklhrzmnn.herbsdownloadmanager.core.DownloadStatus.Downloading && row(iso).downloaded >= 90uL * MiB
                }
            }.onFailure { throw AssertionError("states: ${rows()}", it) }
            // The README is public: no other app's notification may be up. Demo mode hides their icons on the emulator
            // (its own two, "android": Serial console enabled, Set a screen lock) but hid none of them on a Pixel.
            val app = InstrumentationRegistry.getInstrumentation().targetContext.packageName
            val others = read("cmd notification list").lines().mapNotNull { it.split("|").getOrNull(1) }
                .filter { it.isNotBlank() && it != app && it != "android" }
            if (others.isNotEmpty()) throw AssertionError("other apps' notifications would show in the status bar: $others")
            shot("readme-downloads", wait = 1500)
        } finally {
            model.pause(model.rows.value.filter { it.status.isRunning }.map { it.id })
            model.setSettings(model.settings.value.copy(downloadsAtOnce = before.downloadsAtOnce, speedLimit = before.speedLimit))
            demo("-e command exit")
            read(if (allowed == "null") "settings delete global sysui_demo_allowed" else "settings put global sysui_demo_allowed $allowed")
        }
    }

    /** Found on this page's files with their thumbnail and type (enhancements.md 2026-12-03), on Wikimedia Commons. */
    @Test fun foundFilesPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        val B = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        InstrumentationRegistry.getInstrumentation().runOnMainSync { B.reset() }
        rule.onNodeWithTag("browser-button").performClick()
        waitUntil(90) { com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko.ubo.value != null && B.shown != null }
        val page = B.shown!!
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        rule.runOnUiThread { page.go("https://commons.wikimedia.org/wiki/File:Example.jpg") }
        waitUntil(120) { page.files.size >= 2 && !page.scanning }
        rule.onNodeWithTag("found-button").performClick()
        waitFor("Files on this page")
        rule.waitUntil(30_000) { rule.onAllNodes(androidx.compose.ui.test.hasTestTag("file-picture"), useUnmergedTree = true).fetchSemanticsNodes().size >= 2 }
        shot("found-files")
    }

    /** Found on this page as its circle, at home and dragged with its home ring (enhancements.md 2026-12-18), on Wikimedia Commons. */
    @Test fun foundCirclePictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        val B = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        InstrumentationRegistry.getInstrumentation().runOnMainSync { B.reset() }
        rule.onNodeWithTag("browser-button").performClick()
        waitUntil(90) { com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko.ubo.value != null && B.shown != null }
        val page = B.shown!!
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        rule.runOnUiThread { page.go("https://commons.wikimedia.org/wiki/File:Example.jpg") }
        waitUntil(120) { page.files.size >= 2 && !page.scanning && !page.loading }
        shot("found-circle", wait = 1500)
        // Held mid-drag: lifted, its home a dashed ring (found-move.svg, second).
        val dp = rule.density.density
        rule.onNodeWithTag("found-button").performTouchInput { down(center); moveBy(androidx.compose.ui.geometry.Offset(-10f * dp, -10f * dp)); moveBy(androidx.compose.ui.geometry.Offset(-120f * dp, -160f * dp)) }
        shot("found-dragged", wait = 500)
        // Let go far from home: it stays there, at rest.
        rule.onNodeWithTag("found-button").performTouchInput { up() }
        shot("found-away", wait = 700)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.foundAway = null }
        // At home it rides above a note with Undo, the added bubble showing too.
        rule.runOnIdle {
            model.showNote("TEST note: Removed “TEST clip.mp4”", "Undo") {}
            model.showAdded("Downloading “TEST clip.mp4”")
        }
        shot("found-note", wait = 500)
        // The bubble sits above the note, not over its Undo.
        val bubble = rule.onNodeWithTag("added-bubble", useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        val noteAt = rule.onNode(androidx.compose.ui.test.hasText("TEST note", substring = true), useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        org.junit.Assert.assertTrue("the bubble $bubble is drawn over the note $noteAt", bubble.bottom <= noteAt.top + 1)
        rule.runOnIdle { model.clearNote(model.note.value ?: return@runOnIdle) }
        // Past 99 found the badge reads 99+ (kernel.org's Linux 2.0 folder links to some 300 files; GNU's IPv4 was down).
        rule.runOnUiThread { page.go("https://cdn.kernel.org/pub/linux/kernel/v2.0/") }
        runCatching { waitUntil(240) { com.dnklhrzmnn.herbsdownloadmanager.ui.foundCount(page) > 99 && !page.scanning && !page.loading } }.onFailure { throw AssertionError("found ${com.dnklhrzmnn.herbsdownloadmanager.ui.foundCount(page)} of ${page.files.size}", it) }
        shot("found-circle-many", wait = 1000)
        // At text size 1.3: the badge's 99+ and the drag with its home ring.
        fontScale(1.3f) {
            shot("found-circle-many-large", wait = 1000)
            rule.onNodeWithTag("found-button").performTouchInput { down(center); moveBy(androidx.compose.ui.geometry.Offset(-10f * dp, -10f * dp)); moveBy(androidx.compose.ui.geometry.Offset(-120f * dp, -160f * dp)) }
            shot("found-dragged-large", wait = 500)
            rule.onNodeWithTag("found-button").performTouchInput { up() }
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.foundAway = null }
        }
        // With nothing found: outlined and dimmed, no badge (hd-mock's features page links to no file).
        rule.runOnUiThread { page.go("$L/browse/features.html") }
        waitUntil(60) { page.url.endsWith("features.html") && !page.loading && !page.scanning && com.dnklhrzmnn.herbsdownloadmanager.ui.foundCount(page) == 0 }
        shot("found-circle-empty", wait = 1500)
    }

    /** ☰ ▸ Full Screen and a page in it (enhancements.md 2026-12-03), on Wikipedia. */
    /** The redraw's last screens (H30) at text size 1.3 and the states other runs miss: a running queue with downloads
     *  waiting, a server's login box and its second ask, the search engine picker, Remove Deutsch?. */
    @Test fun redrawGapPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        fun go(screen: com.dnklhrzmnn.herbsdownloadmanager.ui.Screen) =
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.go(screen) }
        // One at a time, three slow ones: the queue runs with two waiting.
        val before = model.settings.value
        // 20 kB/s keeps slow.bin running for minutes: at the mock's own pace all three finished in ~30 s, first.
        model.setSettings(before.copy(downloadsAtOnce = 1u, speedLimit = 20_000uL))
        try {
            // Three names: two links to one name would ask which to keep. The slow one runs first, the others wait.
            for (link in listOf("$L/slow.bin", "$L/sum.bin", "$L/small.bin")) addDirect(link, start = false)
            waitUntil { model.rows.value.size == 3 }
            rule.onNodeWithContentDescription("Start queue").performClick()
            // Downloading with bytes in, not Connecting.
            runCatching { waitUntil(60) { model.rows.value.count { it.status is com.dnklhrzmnn.herbsdownloadmanager.core.DownloadStatus.Downloading && it.downloaded > 0u } == 1 && model.rows.value.count { it.status.isWaiting } == 2 } }
                .onFailure { throw AssertionError("queue: ${model.rows.value.map { it.name + " " + it.status }}", it) }
            waitFor("2\u00A0waiting") // the status line keeps a number with its word (MainScreen.kt)
            shot("main-waiting")
            // Stopped with slow.bin paused and the other two still waiting.
            model.stopQueue()
            model.pause(model.rows.value.filter { it.status.isRunning }.map { it.id })
            runCatching { waitUntil(30) { !model.queueRunning.value && model.rows.value.none { it.status.isRunning } && model.rows.value.count { it.status.isWaiting } == 2 } }
                .onFailure { throw AssertionError("stopped: ${model.rows.value.map { it.name + " " + it.status }}", it) }
            waitFor("Queue stopped")
            shot("main-stopped-waiting")
        } finally {
            model.setSettings(model.settings.value.copy(downloadsAtOnce = before.downloadsAtOnce, speedLimit = before.speedLimit))
        }
        fontScale(1.3f) {
            // A server's login box (hd-mock's login.bin: HTTP Basic), refused once: asked again with its user name.
            val login = addDirect("$L/login.bin")
            waitFor(com.dnklhrzmnn.herbsdownloadmanager.t("login.heading", "host" to android.net.Uri.parse(L).host), 60)
            shot("large-login")
            rule.onNode(hasText("Username") and hasSetTextAction()).performTextInput("herb")
            rule.onNode(hasText("Password") and hasSetTextAction()).performTextInput("wrong")
            rule.onNode(hasText("Sign in") and hasClickAction()).performClick()
            waitFor("weren't accepted", 60)
            shot("large-login-again")
            rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
            model.core.remove(listOf(login), true)
            model.refresh()
            // The box's longest text: two downloads waiting on one server ("and 1 more from this site"), refused
            // before (herb is still this session's login). The list is held until both have failed, so one reading
            // shows both.
            fun addLogin(q: String) = model.core.add("$L/login.bin?$q", emptyList(), dl.path, "TEST login $q.bin", null, 4u, false, null, false, false).id
            val two = listOf(addLogin("a"), addLogin("b"))
            model.holdList = true
            try {
                model.core.resume(two)
                waitUntil(60) { model.core.rows().count { it.id in two && it.needsLogin != null } == 2 }
            } finally {
                model.holdList = false
            }
            waitFor("1 more from this site", 30)
            shot("large-login-more")
            rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
            model.core.remove(two, true)
            model.refresh()
            go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Settings)
            rule.onNodeWithText("Search engine").performScrollTo().performClick()
            shot("large-settings-browser-engine")
            rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
            com.dnklhrzmnn.herbsdownloadmanager.core.languageImport(model.dataDir.path,
                org.json.JSONObject().put("language.code", "de").put("language.name", "Deutsch").put("languages.title", "Sprache").toString())
            go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Language)
            rule.onNodeWithContentDescription("Remove Deutsch").performClick()
            shot("large-language-remove")
            rule.onNodeWithText("Cancel").performClick()
            go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Main)
        }
        // The browser's sign-in box, on a link that asks for a login (hd-mock's login.bin: HTTP Basic).
        val B = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        InstrumentationRegistry.getInstrumentation().runOnMainSync { B.reset() }
        rule.onNodeWithTag("browser-button").performClick()
        waitUntil(90) { B.shown != null }
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        rule.runOnUiThread { B.shown!!.go("$L/login.bin") }
        waitUntil(30) { shown(androidx.compose.ui.test.hasTestTag("auth-user")) }
        waitFor("Sign in to ${android.net.Uri.parse(L).host}") // the site, not "This page" (bugs.d)
        shot("browse-sign-in")
        // Last, since it restarts the app: the one-time note after an update from a version that saved site logins.
        // Taken before the browser part, the restart left the next run's app crashing on its notification.
        fontScale(1.3f) {
            java.io.File(model.dataDir, "sign-ins.json").writeText("""{"protection":{"kind":"plain"},"sites":[]}""")
            model = com.dnklhrzmnn.herbsdownloadmanager.AppModel.reset(ctx, model.dataDir, dl)
            restartApp()
            waitFor("no longer saves passwords", 30)
            shot("large-note-passwords")
        }
    }

    @Test fun fullScreenPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        val B = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        InstrumentationRegistry.getInstrumentation().runOnMainSync { B.reset() }
        rule.onNodeWithTag("browser-button").performClick()
        waitUntil(90) { com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko.ubo.value != null && B.shown != null }
        val page = B.shown!!
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        rule.runOnUiThread { page.go("https://en.m.wikipedia.org/wiki/Web_browser") }
        waitUntil(60) { !page.loading && page.url.contains("Web_browser") }
        menu()
        rule.onNodeWithTag("tile:Full screen").performScrollTo()
        shot("menu-full-screen")
        noFullScreenNotice()
        rule.onNodeWithTag("tile:Full screen").performClick()
        waitUntil(10) { page.immersive }
        shot("full-screen", wait = 1500)
        rule.onNodeWithTag("leave-full-screen").performTouchInput { longClick() }
        shot("full-screen-tip", wait = 300, controls = false)
        fontScale(1.3f) {
            rule.onNodeWithTag("leave-full-screen").performTouchInput { longClick() }
            shot("large-full-screen-tip", wait = 300, controls = false)
        }
    }

    @Test fun browsePictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        // (www.example.net answers on the phone: geckoPrefs.)
        val B = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        InstrumentationRegistry.getInstrumentation().runOnMainSync { B.reset() }
        // A few pages in History, for the new tab's Most visited and the suggestions.
        for ((url, title) in listOf("https://ubuntu.com/download/desktop" to "Download Ubuntu Desktop", "https://www.debian.org/" to "Debian",
                                    "https://archive.org/" to "Internet Archive")) model.places.visit(url, title)
        model.places.addFavorite("https://releases.ubuntu.com/", "Ubuntu releases")
        // ☰ ▸ New tab (Browser raises no keyboard [56]).
        InstrumentationRegistry.getInstrumentation().runOnMainSync { com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!.newTab() }
        waitUntil(90) { com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko.ubo.value != null && B.shown != null }
        val page = B.shown!!
        // A new tab: favorites and most visited over the keyboard; typing suggests (new-tab.png).
        waitFor("Most visited")
        waitUntil(10) { keyboardShown() } // the field over the keyboard [56]
        shot("new-tab")
        rule.onNodeWithTag("address").performTextInput("ubu")
        waitFor("Search with")
        shot("new-tab-typing")
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        // hd-mock's picture page (shots.html): page.html holds only BrowseTest's guards, with too little to draw.
        rule.runOnUiThread { page.go("$L/browse/shots.html") }
        runCatching { waitUntil(60) { page.items.any { it.optString("url").endsWith("/framed.mp4") } && page.items.size >= 3 && page.files.isNotEmpty() } }
            .onFailure { throw AssertionError("shots.html's finds: items ${page.items.map { it.optString("kind") + " " + it.optString("url") }}, scanning ${page.scanning}, files ${page.files.map { it.name }}, at ${page.url}, loading ${page.loading}", it) }
        Thread.sleep(1500)
        rule.onNodeWithTag("shield").performClick()
        waitFor("blocked on this page")
        shot("browser-shield")
        androidx.test.espresso.Espresso.pressBack()
        rule.onNodeWithTag("found-button").performClick()
        waitFor("Played on this page")
        Thread.sleep(3000)
        shot("browser-found")
        rule.onNodeWithTag("file:guarded.bin").performScrollTo().performClick()
        rule.onNodeWithTag("file:hello-2.10.tar.gz").performScrollTo().performClick()
        shot("browser-found-selected")
        // ✕ on one item, then Delete All (browser.png, fourth and fifth).
        rule.onAllNodesWithContentDescription("Remove framed.mp4 from this list").onFirst().performScrollTo().performClick()
        waitFor("Removed from the list")
        shot("browser-found-removed", wait = 300)
        rule.onNodeWithText("Delete all").performClick()
        waitFor("Found list emptied")
        shot("browser-found-emptied", wait = 300)
        rule.onNode(hasText("Undo") and hasClickAction()).performClick()
        waitGone("Found list emptied", 15)
        rule.runOnUiThread { page.session.loadUri("$L/browse/shots.html#download") }
        waitFor("resumable", 60)
        shot("browser-download")
        androidx.test.espresso.Espresso.pressBack()
        // The page on a named site (the phone itself, as BrowseTest maps it): uBlock Origin hides its ADVERT box there,
        // as it doesn't on a bare address.
        // On $L's port: test-app.sh gives a phone run other ports than an emulator run.
        rule.runOnUiThread { page.go(L.replace("127.0.0.1", "www.example.net") + "/browse/shots.html") }
        waitUntil(60) { page.url.contains("example.net") && page.blocked > 0 }
        Thread.sleep(3000)
        // (The page's guarded clip answers this site name with a sign-in request: not this picture's subject.)
        rule.runOnUiThread { page.prompt?.dismiss() }
        // The page finishes loading once it's answered; then it's looked through.
        runCatching { waitUntil(60) { com.dnklhrzmnn.herbsdownloadmanager.ui.foundCount(page) > 0 } }
        Thread.sleep(500)
        shot("browser")
        rule.onNodeWithContentDescription("Reload").performTouchInput { longClick() }
        waitFor("load this page again")
        shot("browser-tooltip")
        // (A long press's tooltip goes by itself; Back would leave Browse.)
        waitGone("load this page again", 10)
        // The row's tooltips (bar-tooltips.png), each let go before the next.
        for ((name, label, tip) in listOf(Triple("back", "Back", "Back: "), Triple("downloads", "Downloads", "Downloads: "),
                                         Triple("menu", "Main menu", "Main menu: "))) {
            rule.onAllNodesWithContentDescription(label, substring = true).onFirst().performTouchInput { longClick() }
            shot("tip-bar-$name", wait = 300)
            waitGone(tip, 15)
        }
    }

    /**
     * The helper's button on a wide player and a tall one, real YouTube pages (helper-wide.png, helper-tall.png): a tap
     * in the video's middle brings YouTube's play button there and the helper's button right of it (enhancements.md,
     * 2026-12-03). Needs the internet.
     */
    @Test fun helperPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        val B = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        InstrumentationRegistry.getInstrumentation().runOnMainSync { B.reset() }
        rule.onNodeWithTag("browser-button").performClick()
        waitUntil(90) { com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko.ubo.value != null && B.shown != null }
        val page = B.shown!!
        kotlinx.coroutines.runBlocking { com.dnklhrzmnn.herbsdownloadmanager.browser.YouTube.consentAsked() }
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val players = {
            kotlinx.coroutines.runBlocking {
                com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko.ask(org.json.JSONObject().put("type", "hdm-player").put("tabId", page.tabId), 10)
            } as? org.json.JSONObject ?: org.json.JSONObject()
        }
        for ((name, url) in listOf("helper-wide" to "https://m.youtube.com/watch?v=aqz-KE-bpKQ",
                                   "helper-tall" to "https://m.youtube.com/shorts/urnPpXD8el0")) {
            rule.runOnUiThread { page.go(url) }
            val rect = { players().optJSONArray("videos")?.optJSONObject(0)?.optJSONObject("rect") }
            waitUntil(90) { page.url.contains(url.substringAfter("youtube.com")) && !page.loading }
            // A phone's YouTube sizes its video once the player plays: started as the app starts it, muted.
            kotlinx.coroutines.runBlocking { com.dnklhrzmnn.herbsdownloadmanager.browser.YouTube.startPlayer(page.tabId!!, mute = true, seconds = 60) }
            waitUntil(30) { (rect()?.optDouble("bottom") ?: 0.0) > 100 }
            Thread.sleep(4000) // its player settled
            val r = rect()!!
            val v = geckoOnScreen()
            val scale = v.width() / players().getJSONObject("view").getDouble("width")
            val top = maxOf(r.getDouble("top"), 0.0)
            val bottom = minOf(r.getDouble("bottom"), players().getJSONObject("view").getDouble("height"))
            device.click((v.left + (r.getDouble("left") + r.getDouble("right")) / 2 * scale).toInt(), (v.top + (top + bottom) / 2 * scale).toInt())
            shot(name, wait = 250)
        }
    }

    /** Firefox's features (find-reader.png, long-press.png, prompts.png, settings-browser.png), from a fresh start. */
    @Test fun featurePictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        val B = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        InstrumentationRegistry.getInstrumentation().runOnMainSync { B.reset() }
        rule.onNodeWithTag("browser-button").performClick()
        waitUntil(90) { com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko.ubo.value != null && B.shown != null }
        val page = B.shown!!
        rule.runOnUiThread { page.go("$L/browse/features.html") }
        waitUntil(60) { page.title == "Browser features" && !page.loading }
        Thread.sleep(1500) // its layout settled
        // Pressed again if a press didn't land. (Before Find, which scrolls the page to its matches.)
        val device = androidx.test.uiautomator.UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        for (round in 1..3) {
            val v = geckoOnScreen()
            device.swipe(v.centerX(), v.top + v.height() / 5, v.centerX(), v.top + v.height() / 5, 200)
            if (runCatching { waitUntil(8) { rule.onAllNodes(hasTestTag("long-press")).fetchSemanticsNodes().isNotEmpty() } }.isSuccess) break
        }
        waitUntil(8) { rule.onAllNodes(hasTestTag("long-press")).fetchSemanticsNodes().isNotEmpty() }
        val view = geckoOnScreen()
        val x = view.centerX()
        shot("long-press")
        back()
        waitUntil(15) { page.contextMenu == null }
        val choices = { rule.onAllNodes(hasText("Noble Numbat")).fetchSemanticsNodes().isNotEmpty() }
        for (round in 1..3) {
            Thread.sleep(800)
            val v = geckoOnScreen()
            device.click(v.centerX(), v.top + (v.height() * 0.58f).toInt())
            if (runCatching { waitUntil(8) { choices() } }.isSuccess) break
        }
        runCatching { waitUntil(5) { choices() } }.onFailure {
            throw AssertionError("no choice box: ${geckoOnScreen()}, page ${page.url} \"${page.title}\", prompt ${page.prompt?.prompt}, menu ${page.contextMenu}", it)
        }
        shot("prompt-choice")
        rule.onNodeWithText("Noble Numbat").performClick()
        waitUntil(15) { page.title == "Picked noble" }
        menu()
        rule.onNodeWithTag("tile:Find in page").performClick()
        // Typed only once the keyboard is up and the page has its short height: typed before, Gecko found in the tall
        // view and the dark picture showed no match in sight. Then the picture waits for Find's scroll to stop.
        keyboardFor(rule.onNodeWithTag("find"))
        settled { geckoOnScreen().toShortString() }
        rule.onNodeWithTag("find").performTextInput("needle")
        waitFor("1 of 3")
        settled { pageView(page) }
        shot("find")
        // Nothing matches: "0 of 0" in the error colour, ▲ ▼ dimmed.
        rule.onNodeWithTag("find").performTextInput("zzz")
        waitFor("0 of 0")
        shot("find-none")
        rule.onNodeWithContentDescription("Close find").performClick()
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        // Find over a dark page (Designer on H21): its bar and the matches' marks against dark colours, the page's own
        // whatever the app's mode. A page of its own, written here: no test page is dark.
        val dark = "<meta name=viewport content='width=device-width'><title>Dark page</title>" +
            "<body style='background:#121212;color:#e3e3e3;font:18px sans-serif;margin:24px'><h1>Dark page</h1>" +
            "<p>needle one, needle two, needle three.</p></body>"
        // Straight to the session: the address bar's go() reads "data:" as words to search for.
        rule.runOnUiThread { page.session.loadUri("data:text/html;charset=utf-8," + android.net.Uri.encode(dark)) }
        waitUntil(30) { page.title == "Dark page" && !page.loading }
        Thread.sleep(1000)
        // ☰ lights Find only on an http page, and no test page is dark: the same bar opened through the page's state.
        rule.runOnUiThread { page.finding = true }
        keyboardFor(rule.onNodeWithTag("find"))
        settled { geckoOnScreen().toShortString() }
        rule.onNodeWithTag("find").performTextInput("needle")
        waitFor("1 of 3")
        // (The extension doesn't run in a data: page, so there's no view to ask about: a short pause for the scroll.)
        Thread.sleep(1500)
        shot("find-dark-page")
        rule.onNodeWithContentDescription("Close find").performClick()
        androidx.test.espresso.Espresso.closeSoftKeyboard()

        // Settings ▸ Browser (settings-browser.png).
        menu()
        rule.onNodeWithText("Settings").performClick()
        // The whole Browser group in sight, its title to its last row, with nothing over it.
        rule.onNodeWithText("Clear browsing data…").performScrollTo()
        rule.onAllNodes(hasText("Browser") and hasAnyAncestor(androidx.compose.ui.test.hasScrollAction())).onFirst().performScrollTo()
        Thread.sleep(800)
        // Its last row whole in sight (assertIsDisplayed passes for a few pixels of it).
        rule.onNodeWithText("Clear browsing data…").fetchSemanticsNode().let { row ->
            org.junit.Assert.assertTrue("the group's last row is cut: ${row.boundsInRoot}", row.boundsInRoot.height >= row.size.height - 1)
        }
        shot("settings-browser")
        rule.onNodeWithText("Search engine").performClick()
        shot("settings-browser-engine")
        back()
        // Its pages and question: Site permissions, Delete Browsing Data…; a server's login box.
        rule.onNodeWithText("Site permissions").performScrollTo().performClick()
        waitFor("none yet")
        shot("site-permissions")
        rule.onNodeWithContentDescription("Navigate up").performClick()
        rule.onNodeWithText("Clear browsing data…").performScrollTo().performClick()
        waitFor("Clear browsing data?")
        shot("delete-browsing-data")
        rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
        val login = addDirect("$L/login.bin")
        waitFor(com.dnklhrzmnn.herbsdownloadmanager.t("login.heading", "host" to android.net.Uri.parse(L).host), 60)
        shot("login")
        rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
        model.core.remove(listOf(login), true)
        model.refresh()

        // Reader View and its text settings, Translate's question, on a real article (needs the internet).
        val ui = com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!
        rule.runOnUiThread { ui.openPage("https://en.wikipedia.org/wiki/Big_Buck_Bunny", newTab = true) }
        waitUntil(90) { B.shown?.url?.contains("Big_Buck_Bunny") == true && B.shown?.readable == true }
        menu()
        rule.onNodeWithTag("tile:Reader view").performClick()
        waitUntil(30) { B.shown?.reader != null }
        foundSettled(B.shown!!)
        Thread.sleep(1000)
        shot("reader")
        rule.onNodeWithContentDescription("Text settings").performClick()
        waitFor("Reader view text")
        shot("reader-text")
        // − and +'s tooltips (find-reader.svg), each let go by a tap on the sheet's title.
        for ((name, label) in listOf("smaller" to "Smaller text", "larger" to "Larger text")) {
            rule.onNodeWithContentDescription(label).performTouchInput { longClick() }
            shot("reader-text-tip-$name", wait = 300, controls = false)
            rule.onNodeWithText("Reader view text").performClick()
            Thread.sleep(500)
        }
        back()
        rule.runOnUiThread { B.shown?.readerView(false) }
        // Translate's question on a page in another language (translate.png): German into the phone's English.
        rule.runOnUiThread { ui.openPage("https://de.wikipedia.org/wiki/Big_Buck_Bunny", newTab = true) }
        waitUntil(90) { B.shown?.url?.contains("de.wikipedia") == true && B.shown?.loading == false }
        runCatching { waitUntil(20) { B.shown?.pageLanguage?.startsWith("de") == true } }
        // German off the phone (an earlier run downloaded it), so the strip shows its download.
        var deleted = false
        rule.runOnUiThread {
            org.mozilla.geckoview.TranslationsController.RuntimeTranslation.manageLanguageModel(
                org.mozilla.geckoview.TranslationsController.RuntimeTranslation.ModelManagementOptions.Builder().languageToManage("de")
                    .operation(org.mozilla.geckoview.TranslationsController.RuntimeTranslation.DELETE)
                    .operationLevel(org.mozilla.geckoview.TranslationsController.RuntimeTranslation.LANGUAGE).build()
            ).accept({ deleted = true }, { deleted = true })
        }
        waitUntil(30) { deleted }
        foundSettled(B.shown!!)
        menu()
        rule.onNodeWithTag("tile:Translate").performClick()
        waitFor("Translate this page?")
        runCatching { waitFor("about", 20) } // the download's size
        shot("translate")
        // Translate: the strip while German downloads, then translated with Show Original (translate.png, second and
        // third). A language already on the phone from an earlier run skips the download: the strip shows a moment.
        rule.onAllNodes(hasText("Translate") and hasClickAction()).onLast().performClick()
        waitUntil(10) { B.shown?.translation != null }
        runCatching { waitFor("Downloading German", 15) }.onFailure { throw AssertionError("no download strip: ${B.shown?.translation}", it) }
        // The bar is indeterminate: the tests run with animations off (scale 0, build.gradle's animationsDisabled),
        // which stops it, and the test's clock stands still. Animations on for this picture and the clock moved on a
        // little, or the bar draws only its track.
        // The shell command runs only while its output is read: closed at once, it changed nothing (round 2).
        val scale = { v: String -> android.os.ParcelFileDescriptor.AutoCloseInputStream(InstrumentationRegistry.getInstrumentation().uiAutomation
            .executeShellCommand("settings put global animator_duration_scale $v")).use { it.readBytes() }; Unit }
        try {
            scale("1")
            Thread.sleep(500)
            rule.mainClock.autoAdvance = false
            rule.mainClock.advanceTimeBy(600)
            shot("translate-downloading", wait = 300)
        } finally {
            rule.mainClock.autoAdvance = true
            scale("0")
        }
        waitUntil(240) { B.shown?.translation?.state != com.dnklhrzmnn.herbsdownloadmanager.browser.Translation.State.Working }
        waitFor("Show original")
        Thread.sleep(2000) // the page's words replaced
        foundSettled(B.shown!!)
        shot("translate-done")
        rule.onNode(hasText("Show original") and hasClickAction()).performClick()
        // Clear browsing data… once there is something to clear (Designer on H21): the cache's size after Wikipedia's
        // pages, and German kept by the translation, with its size; then at 1.3 times the text.
        fun clearData(name: String) {
            menu()
            rule.onNodeWithText("Settings").performClick()
            rule.onNodeWithText("Clear browsing data…").performScrollTo().performClick()
            waitFor("Clear browsing data?")
            waitFor("Frees ")
            runCatching { waitFor("German, ") }.onFailure {
                // What Gecko says of each language model (the dialog lists those downloaded, with a size).
                var states: String? = null
                rule.runOnUiThread {
                    org.mozilla.geckoview.TranslationsController.RuntimeTranslation.listModelDownloadStates().accept(
                        { l -> states = l.orEmpty().joinToString { m -> "${m.language?.code}:${m.isDownloaded}:${m.size}" } },
                        { e -> states = "error $e" })
                }
                runCatching { waitUntil(15) { states != null } }
                throw AssertionError("no kept German; Gecko's models: $states", it)
            }
            shot(name)
            rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
            waitGone("Clear browsing data?")
            rule.onNodeWithContentDescription("Navigate up").performClick()
        }
        clearData("delete-browsing-data-filled")
        fontScale(1.3f) { clearData("delete-browsing-data-filled-large") }
    }

    /** Until [state] reads the same three times in a row, a quarter second apart (at most 8 s). */
    private fun settled(state: () -> String) {
        var last = state()
        var same = 0
        for (round in 1..32) {
            Thread.sleep(250)
            val now = state()
            if (now == last) { if (++same == 2) return } else { same = 0; last = now }
        }
    }

    /** The page's own size and scroll (android.js's hdm-player `view`), as text. */
    private fun pageView(page: com.dnklhrzmnn.herbsdownloadmanager.browser.Page): String =
        (kotlinx.coroutines.runBlocking {
            com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko.ask(org.json.JSONObject().put("type", "hdm-player").put("tabId", page.tabId), 10)
        } as? org.json.JSONObject)?.optJSONObject("view")?.let { "${it.opt("height")} ${it.opt("scrollY")} ${it.opt("visualTop")}" } ?: ""

    /** Where the page's view is on the screen, in pixels. */
    private fun geckoOnScreen(): android.graphics.Rect {
        var bounds: android.graphics.Rect? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val activity = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
                .getActivitiesInStage(androidx.test.runner.lifecycle.Stage.RESUMED).first()
            fun find(v: android.view.View): org.mozilla.geckoview.GeckoView? = v as? org.mozilla.geckoview.GeckoView
                ?: (v as? android.view.ViewGroup)?.let { g -> (0 until g.childCount).firstNotNullOfOrNull { find(g.getChildAt(it)) } }
            val gecko = find(activity.window.decorView) ?: error("no GeckoView on screen")
            val at = IntArray(2).also(gecko::getLocationOnScreen)
            bounds = android.graphics.Rect(at[0], at[1], at[0] + gecko.width, at[1] + gecko.height)
        }
        return bounds!!
    }

    /**
     * The browser's ☰, History, Favorites and Incognito (layout.md [47–53]), as `browser-menu.png`, `history.png`,
     * `favorites.png`, `incognito.png` and `browser-tooltips.png` draw them. History and Favorites are filled through
     * the app's own store (with yesterday's and earlier visits, which a run can't make).
     */
    @Test fun browserPlacesPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        val B = com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
        InstrumentationRegistry.getInstrumentation().runOnMainSync { B.reset() }
        val places = model.places
        val now = System.currentTimeMillis()
        val day = 86_400_000L
        rule.onNodeWithTag("browser-button").performClick()
        waitUntil(90) { com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko.ubo.value != null && B.shown != null }
        val page = B.shown!!
        rule.runOnUiThread { page.go("$L/browse/shots.html") }
        waitUntil(60) { page.title == "Ubuntu 24.04.2 LTS" }
        waitUntil(60) { page.items.size >= 3 }
        Thread.sleep(1500)
        menu()
        waitFor("Add to favorites")
        shot("browser-menu")
        rule.onNodeWithText("Add to favorites").performClick()
        waitFor("Added to favorites")
        shot("browser-favorite-added")
        // The note's 8 seconds run on the test's clock, which stood still here (it stayed 15 s): the picture is taken, so it goes.
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        waitGone("Added to favorites", 15)
        menu()
        waitFor("Remove from favorites")
        shot("browser-menu-saved")
        back()
        rule.onNodeWithContentDescription("Main menu").performTouchInput { longClick() }
        shot("tip-browser-menu", wait = 300)
        waitGone("Main menu:", 15)

        // History: today's, yesterday's and earlier pages.
        places.clearSince(0)
        for ((i, v) in listOf(
            Triple("https://www.debian.org/CD/http-ftp/", "Debian 13 installer images", now - 2 * day - 3_600_000L),
            Triple("https://en.wikipedia.org/wiki/Big_Buck_Bunny", "Big Buck Bunny - Wikipedia", now - day),
            Triple("https://www.blender.org/download/", "Blender 4.3", now - day - 600_000L),
            Triple("https://www.google.com/search?q=ubuntu+24.04+iso", "ubuntu 24.04 iso - Google Search", now - 3_000_000L),
            Triple("https://ubuntu.com/download/desktop", "Download Ubuntu Desktop", now - 1_200_000L),
            Triple("$L/browse/shots.html", "Ubuntu 24.04.2 LTS", now - 60_000L),
        ).withIndex()) places.visit(v.first, v.second, v.third + i)
        menu()
        rule.onNodeWithText("History").performClick()
        waitFor("Clear history…")
        shot("history")
        rule.onNodeWithContentDescription("Remove Blender 4.3 from history").performScrollTo().performClick()
        waitFor("“Blender 4.3” removed")
        shot("history-removed")
        rule.onNode(hasText("Undo") and hasClickAction()).performClick()
        waitGone("removed", 15)
        rule.onAllNodesWithContentDescription("from history", substring = true).onFirst().performTouchInput { longClick() }
        shot("tip-history-remove", wait = 300)
        waitGone("Remove from history:", 15)
        rule.searchField().performTextInput("ubuntu")
        waitFor(" “ubuntu”")
        shot("history-search")
        rule.onNodeWithContentDescription("Clear search").performTouchInput { longClick() }
        shot("tip-history-search-clear", wait = 300)
        waitGone("Clear search:", 15)
        rule.onNodeWithContentDescription("Clear search").performClick()
        // The open search's ← (Close search) stands where Navigate up goes, and Clear history… comes back once it closes.
        rule.onNodeWithTag("close-search").performClick()
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        rule.onNodeWithContentDescription("Navigate up").performTouchInput { longClick() }
        shot("tip-history-back", wait = 300)
        waitGone("back to", 15)
        rule.onNodeWithText("Clear history…").performClick()
        waitFor("Takes visited pages out")
        shot("history-clear")
        rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
        val kept = places.history.value
        places.clearSince(0)
        waitFor("No pages yet")
        shot("history-empty")
        kept.forEach { places.visit(it.url, it.title, it.at) }
        rule.onNodeWithContentDescription("Navigate up").performClick()

        // Favorites.
        places.removeFavorite("$L/browse/shots.html")
        for ((url, name) in listOf(
            "https://releases.ubuntu.com/" to "Ubuntu releases", "https://www.debian.org/distrib/" to "Debian downloads",
            "https://archive.org/" to "Internet Archive", "https://www.blender.org/download/" to "Blender downloads",
            "https://en.wikipedia.org/" to "Wikipedia",
        )) places.addFavorite(url, name)
        menu()
        rule.onNodeWithText("Favorites").performClick()
        waitFor("Wikipedia")
        shot("favorites")
        rule.onNodeWithContentDescription("Navigate up").performTouchInput { longClick() }
        shot("tip-favorites-back", wait = 300)
        waitGone("back to", 15)
        rule.onNodeWithContentDescription("Edit Ubuntu releases").performTouchInput { longClick() }
        shot("tip-favorite-edit", wait = 300)
        waitGone("Edit favorite:", 15)
        rule.onNodeWithContentDescription("Edit Ubuntu releases").performClick()
        waitFor("Edit favorite")
        shot("favorite-edit")
        rule.onNode(hasText("Remove") and hasClickAction()).performClick()
        waitFor("“Ubuntu releases” removed")
        shot("favorites-removed")
        val favs = places.favorites.value
        favs.forEach { places.removeFavorite(it.url) }
        waitFor("No favorites yet")
        waitGone("removed", 15)
        shot("favorites-empty")
        rule.onNodeWithContentDescription("Navigate up").performClick()

        // Incognito.
        menu()
        rule.onNodeWithText("New incognito tab").performClick()
        waitFor("You're browsing incognito")
        shot("incognito-new")
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        shot("incognito-new-nokeyboard")
        val private = B.shown!!
        rule.runOnUiThread { private.go("$L/browse/shots.html") }
        waitUntil(60) { private.title == "Ubuntu 24.04.2 LTS" }
        waitUntil(60) { private.items.size >= 3 }
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        Thread.sleep(1500)
        shot("incognito")
        menu()
        waitFor("History")
        shot("incognito-menu")
        back()
        // Tabs from an incognito tab: only the incognito ones, in the tint (tabs-modes.png, fifth), and its circles'
        // tooltips (tabs-modes-more.png, fifth and sixth).
        rule.onNodeWithTag("tabs-button").performClick()
        waitFor("Hold the tab button to go back to your tabs")
        shot("tabs-incognito")
        circleTip("tabs-leave", "delete their cookies", "tabs-tip-leave")
        circleTip("tabs-new-incognito", "isn't kept in History", "tabs-tip-new-incognito")
        back()
        rule.onNode(hasText("Close all") and hasClickAction()).performClick()
        waitFor("Incognito tabs closed")
        shot("incognito-left", wait = 300)
        // Tabs: the pages only (tabs.png, second), then ✕ on one with Undo (fifth) and Close all (fourth).
        val ui = com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!
        // Settings pushed over Downloads stays there, out of Tabs.
        menu()
        rule.onNodeWithText("Settings").performClick()
        rule.onNodeWithText("Clear browsing data…").performScrollTo()
        rule.runOnUiThread { ui.openPage("$L/browse/player.html", newTab = true) }
        waitUntil(60) { B.shown?.title?.isNotEmpty() == true && B.shown?.loading == false }
        // A hold on the tab button from a page: Tabs in incognito, none open (tabs-modes.png, third).
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        waitGone("Incognito tabs closed", 15)
        rule.onNodeWithTag("tabs-button").performTouchInput { longClick() }
        waitFor("No incognito tabs")
        waitFor("hold again to go back", substring = true)
        shot("tabs-hold-from-page")
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        back()
        waitUntil { !ui.showTabs }
        rule.onNodeWithTag("tabs-button").performClick()
        waitFor("Hold the tab button for incognito tabs", substring = true)
        // Incognito tabs closed's note would still cover the list: its seconds run on the test's clock (see Added to Favorites).
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        waitGone("Incognito tabs closed", 15)
        shot("tabs")
        circleTip("tabs-close-all", "close every page tab", "tabs-tip-close-all")
        circleTip("tabs-new", "ready for an address", "tabs-tip-new")
        // Hold the tab button: incognito, none open (tabs-modes.png, fourth); hold again: your tabs (tabs-modes-more.png, first).
        rule.onNodeWithTag("tabs-button").performTouchInput { longClick() }
        waitFor("No incognito tabs")
        waitFor("hold again to go back", substring = true)
        shot("tabs-incognito-none")
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        rule.onNodeWithTag("tabs-button").performTouchInput { longClick() }
        waitFor("Your tabs")
        shot("tabs-hold-back")
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        waitUntil(15) { rule.onAllNodes(hasText("Your tabs")).fetchSemanticsNodes().isEmpty() } // the note, not the hint that names your tabs
        rule.onAllNodesWithContentDescription("Close tab ", substring = true).onLast().performClick()
        waitFor("Tab closed")
        shot("tabs-closed", wait = 300)
        rule.onNodeWithContentDescription("Close all").performClick()
        waitFor("1 tab closed")
        shot("tabs-closed-all", wait = 300)
        // Tabs with no page open: "No open tabs", Close all dimmed (tabs-more.png).
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        rule.onNodeWithTag("tabs-button").performClick()
        waitFor("No open tabs")
        rule.onNodeWithTag("tabs-close-all").assertIsNotEnabled()
        rule.onNodeWithTag("no-open-tabs").assertExists()
        shot("tabs-none-open", wait = 300)
        back()
        // Many tabs, at the list's end: the last row and the hint clear of the circles (tabs-modes-more.png, second).
        rule.runOnUiThread {
            model.note.value?.let { model.clearNote(it) }
            repeat(13) { ui.openPage("$L/browse/shots.html?$it", newTab = true, behind = true) }
            model.note.value?.let { model.clearNote(it) }
        }
        rule.onNodeWithTag("tabs-button").performClick()
        // The list holds the normal pages, then its hint.
        rule.onNodeWithTag("tabs").performScrollToIndex(ui.tabs.count { (it.root as? com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Web)?.incognito == false })
        shot("tabs-many", wait = 300)
    }

    /** A long press on one of Tabs' circles: its tooltip, pictured, then let go. */
    private fun circleTip(tag: String, words: String, name: String) {
        rule.onNodeWithTag(tag).performTouchInput { longClick() }
        waitFor(words, substring = true)
        shot(name, wait = 300)
        waitGone(words, 15)
    }

    /** The notification shade: one download running beside a finished one, then two folded into one (layout.md). */
    @Test fun shade() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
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

    /** Torrents (SHOTS_TEST=torrentPictures): New download for a magnet link while it reads the details, then for a
     *  .torrent with its files, at normal and large text; a running torrent's screen on each tab. The running one is
     *  Debian's netinst from its real peers (it needs the internet), stopped and removed with its file after. */
    @Test fun torrentPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        fun onMain(what: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(what)
        fun ui() = com.dnklhrzmnn.herbsdownloadmanager.ui.Ui.last!!
        onMain { ui().newDownload = com.dnklhrzmnn.herbsdownloadmanager.ui.NewRequest("magnet:?xt=urn:btih:cc35ab29073482c16e55c3d3d13ee20e0b1d3e72&dn=TEST+magnet") }
        waitFor("Getting the torrent's details from peers…")
        shot("torrent-sheet-loading")
        fontScale(1.3f) { shot("torrent-sheet-loading-large") }
        onMain { ui().newDownload = null }
        rule.waitForIdle()
        val f = File(ctx.cacheDir, "TEST torrent.torrent")
        InstrumentationRegistry.getInstrumentation().context.assets.open("test.torrent").use { i -> f.outputStream().use { i.copyTo(it) } }
        onMain { ui().newDownload = com.dnklhrzmnn.herbsdownloadmanager.ui.NewRequest(f.path) }
        waitFor("3 of 3 files")
        shot("torrent-sheet")
        fontScale(1.3f) { shot("torrent-sheet-large") }
        // No file ticked: Add to queue and Download wait for one. A new font size can make the sheet anew, all ticked.
        fun untickAll() {
            if (rule.exists("0 of 3 files")) return
            for (file in listOf("Sub", "a.bin", "c.txt")) rule.onNodeWithContentDescription("Download $file").performScrollTo().performClick()
            waitFor("0 of 3 files")
        }
        untickAll()
        shot("torrent-sheet-none")
        fontScale(1.3f) { untickAll(); shot("torrent-sheet-none-large") }
        onMain { ui().newDownload = null }
        rule.waitForIdle()
        // Save to in red: a torrent of that name is already in the folder, and a new one never writes over it.
        val there = File(model.saveFolder(), "TEST torrent").apply { mkdirs() }
        try {
            onMain { ui().newDownload = com.dnklhrzmnn.herbsdownloadmanager.ui.NewRequest(f.path) }
            waitFor("is already in this folder")
            rule.onNodeWithTag("saveTo").performScrollTo()
            shot("torrent-sheet-in-use")
            fontScale(1.3f) { waitFor("is already in this folder"); rule.onNodeWithTag("saveTo").performScrollTo(); shot("torrent-sheet-in-use-large") }
            onMain { ui().newDownload = null }
            rule.waitForIdle()
        } finally { there.deleteRecursively() }
        // A waiting torrent's Files: its tree with one file left out ("Skipped").
        val test = model.core.torrentDetails(f.path)
        val waiting = model.core.addTorrent(test.hash, dl.path, listOf(0u, 1u), false, false)
        model.refresh()
        onMain { ui().go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Detail(waiting)) }
        waitFor("Files")
        rule.onNode(hasText("Files") and hasClickAction()).performClick()
        waitFor("Skipped")
        shot("torrent-files-tree")
        fontScale(1.3f) { waitFor("Skipped"); shot("torrent-files-tree-large") }
        // The last file unticked: it stays, and the note says to use Remove instead.
        val lastOne = "Tick at least one file: to download none, use Remove"
        fun untickTheLast() {
            // a.bin alone, set in the core: the screen reads the choice every 500 ms, so quick taps would undo each other.
            model.core.chooseTorrentFiles(waiting, listOf(model.core.torrent(waiting)!!.files.single { it.path == "a.bin" }.index))
            // Sub, b.bin and c.txt skipped on screen.
            waitUntil { rule.onAllNodes(hasText("Skipped", substring = true)).fetchSemanticsNodes().size == 3 }
            rule.onNodeWithContentDescription("Download a.bin").performScrollTo().performClick()
            waitFor(lastOne)
        }
        untickTheLast()
        shot("torrent-files-last")
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        fontScale(1.3f) { untickTheLast(); shot("torrent-files-last-large") }
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        // Copy info hash's tooltip on a long press (Info).
        rule.onNode(hasText("Info") and hasClickAction()).performClick()
        waitFor(test.hash)
        fun hashTip() {
            rule.onNodeWithContentDescription("Copy info hash").performTouchInput { longClick() }
            waitFor("Copy the torrent's info hash")
        }
        fun tipGone() {
            rule.onAllNodesWithText("Info").onFirst().performClick()
            waitUntil { !rule.exists("Copy the torrent's info hash") }
        }
        hashTip()
        shot("torrent-copy-hash-tip", wait = 300)
        tipGone()
        fontScale(1.3f) { hashTip(); shot("torrent-copy-hash-tip-large", wait = 300); tipGone() }
        rule.runOnUiThread { ui().back() }
        rule.waitForIdle()
        model.core.remove(listOf(waiting), true)
        // Debian's netinst from its real peers, held at 2 MB/s so it's caught part way (on the Pixel it takes 14 s at
        // full speed). Its .torrent's name carries the release, so it's read from the folder's list.
        val folder = "https://cdimage.debian.org/debian-cd/current/amd64/bt-cd/"
        val list = java.net.URL(folder).readText()
        val name = Regex("debian-[0-9.]+-amd64-netinst\\.iso\\.torrent").find(list)?.value
            ?: throw AssertionError("no netinst .torrent in $folder")
        val d = model.core.torrentDetails(folder + name)
        val id = model.core.addTorrent(d.hash, dl.path, null, false, false)
        model.core.setSpeedLimit(id, 2_000_000uL)
        model.core.resume(listOf(id))
        try {
            runCatching { waitUntil(120) { (model.core.torrent(id)?.files?.sumOf { it.have } ?: 0uL) > 30_000_000uL } }
                .onFailure { throw AssertionError("Debian's netinst didn't come in: ${model.core.torrent(id)?.files}", it) }
            model.refresh()
            onMain { ui().go(com.dnklhrzmnn.herbsdownloadmanager.ui.Screen.Detail(id)) }
            // The test clock stands still: move it on so the screen shows the torrent as it is now.
            fun now() { model.refresh(); rule.mainClock.advanceTimeBy(3000); rule.waitForIdle() }
            // The screen opens on the tab used last (Files, above): Info is chosen first.
            rule.onNode(hasText("Info") and hasClickAction()).performClick()
            now()
            waitFor(d.hash)
            // Part way, the bar draws the pieces it has (torrent-files mockup), not plain progress.
            rule.onNodeWithTag("pieceMap").assertExists()
            shot("torrent-info")
            fontScale(1.3f) { now(); shot("torrent-info-large") }
            for ((tab, picture) in listOf("Files" to "torrent-files", "Peers" to "torrent-peers", "Trackers" to "torrent-trackers", "Options" to "torrent-options")) {
                rule.onNode(hasText(tab) and hasClickAction()).performClick()
                now()
                shot(picture)
                fontScale(1.3f) { now(); shot("$picture-large") }
            }
            // Paused, its Peers tab says none are connected.
            model.core.pause(listOf(id))
            rule.onNode(hasText("Peers") and hasClickAction()).performClick()
            runCatching { waitUntil(30) { model.core.torrent(id)?.peers?.isEmpty() == true } }
                .onFailure { throw AssertionError("Paused, the core still lists peers: ${model.core.torrent(id)?.peers?.size}", it) }
            now()
            waitFor("No peers connected.")
            shot("torrent-peers-none")
            fontScale(1.3f) { now(); waitFor("No peers connected."); shot("torrent-peers-none-large") }
            // Finished at full speed, it shares: the header says Sharing and Info offers Stop sharing.
            model.core.setSpeedLimit(id, null)
            model.core.resume(listOf(id))
            runCatching { waitUntil(180) { model.core.torrent(id)?.sharing == true } }
                .onFailure { throw AssertionError("Debian's netinst didn't finish and share: ${model.rows.value.firstOrNull { it.id == id }}", it) }
            rule.onNode(hasText("Info") and hasClickAction()).performClick()
            now()
            waitFor("Sharing")
            shot("torrent-sharing")
            fontScale(1.3f) { now(); shot("torrent-sharing-large") }
        } finally {
            model.core.remove(listOf(id), true)
        }
    }

    /** Open with, a web link to a file (SHOTS_TEST=openWithLinkPictures): New download over Downloads, once it has
     *  checked the link, at normal and large text. */
    @Test fun openWithLinkPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        openWith(android.net.Uri.parse("$L/small.bin"))
        waitFor("resumable")
        shot("open-with-new-download")
        fontScale(1.3f) { waitFor("resumable"); shot("open-with-new-download-large") }
    }

    /** Open with, a .torrent from another app (SHOTS_TEST=openWithTorrentPictures): the torrent's New download. */
    @Test fun openWithTorrentPictures() {
        assumeTrue(mode != null)
        uiMode(mode == "dark")
        val f = File(ctx.cacheDir, "shared/TEST shared.torrent").apply { parentFile!!.mkdirs() }
        InstrumentationRegistry.getInstrumentation().context.assets.open("test.torrent").use { i -> f.outputStream().use { i.copyTo(it) } }
        openWith(com.dnklhrzmnn.herbsdownloadmanager.ui.fileUri(ctx, f.path), "application/x-bittorrent")
        waitFor("3 of 3 files")
        shot("open-with-torrent")
        fontScale(1.3f) { shot("open-with-torrent-large") }
    }

    private fun openWith(uri: android.net.Uri, type: String? = null) {
        val intent = android.content.Intent(android.content.Intent.ACTION_VIEW).setClass(ctx, ShareActivity::class.java)
            .addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION)
        if (type == null) intent.data = uri else intent.setDataAndType(uri, type)
        androidx.test.core.app.ActivityScenario.launch<ShareActivity>(intent)
    }

    /** Add Links from several shared links. */
    private fun ui() {
        val intent = android.content.Intent(ctx, ShareActivity::class.java).setAction(android.content.Intent.ACTION_SEND).setType("text/plain")
            .putExtra(android.content.Intent.EXTRA_TEXT, "$L/My%20Movie.mkv\n$L/small.bin\n$L/sum.bin\n$M1/slow.bin")
        androidx.test.core.app.ActivityScenario.launch<ShareActivity>(intent)
        waitFor("Add links")
        Thread.sleep(2500)
        shot("add-links")
    }
}
