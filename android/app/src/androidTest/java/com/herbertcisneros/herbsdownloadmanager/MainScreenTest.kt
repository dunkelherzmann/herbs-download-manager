package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.filterToOne
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.isDialog
import com.herbertcisneros.herbsdownloadmanager.core.bytesText
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTouchInput
import com.herbertcisneros.herbsdownloadmanager.core.Filter
import org.junit.Assert.assertEquals
import androidx.compose.ui.test.assertTextEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** The main screen (design/android/layout.md): list, chips, search, selection, Delete with Undo, the footer. */
class MainScreenTest : Base() {
    @get:org.junit.Rule val testName = org.junit.rules.TestName()

    /** aDamagedListIsSetAsideAndSaidOnce starts on a list that can't be read: a fresh folder with a damaged downloads.json. */
    override fun beforeLaunch() {
        if (testName.methodName != "aDamagedListIsSetAsideAndSaidOnce") return
        val data = File(ctx.cacheDir, "test-damaged-${System.nanoTime()}/data").apply { mkdirs() }
        File(data, "downloads.json").writeText("{ \"downloads\": [ not a list")
        model = AppModel.reset(ctx, data, dl)
        model.vpnChanged(true)
    }

    @Test fun anEmptyListSaysHowToAddDownloads() {
        rule.onNodeWithText("No downloads yet").assertIsDisplayed()
        rule.onNodeWithText("Tap + to add a link, the globe to find files on a page, or share a link from another app.").assertIsDisplayed()
        rule.onNodeWithTag("browser-button").assertIsDisplayed()
        // Search is a 🔍 in the title row: no field until it's tapped (search.png).
        rule.onNodeWithTag("search-button").assertIsDisplayed()
        // Dimmed with nothing to search, as on an empty History (phone/README.md, round 5).
        rule.onNodeWithTag("search-button").assertIsNotEnabled()
        rule.onNodeWithTag("search").assertDoesNotExist()
        rule.onNodeWithContentDescription("New download").assertIsDisplayed()
        // No page open: the tab button reads 0, and Downloads' row has no ‹ (home-tooltips.png).
        rule.onNodeWithContentDescription("Tabs, 0 open").assertIsDisplayed()
        rule.onNodeWithContentDescription("Back").assertDoesNotExist()
    }

    /** At the phone's largest text (font scale 2.0) the header's two lines and the chips' labels are whole: the 52 dp
     *  title row grows, so the status line isn't cut off or run under the chips. */
    @Test fun atTheLargestTextTheHeaderAndChipsAreWhole() {
        fontScale(2f) {
            val title = rule.onNodeWithText("Downloads", useUnmergedTree = true)
            val line = rule.onNodeWithTag("subtitle", useUnmergedTree = true)
            val chip = rule.onNodeWithText("All 0", useUnmergedTree = true)
            for (node in listOf(title, line, chip)) assertWhole(node)
            val chips = rule.onNodeWithText("All 0").fetchSemanticsNode().boundsInRoot
            assertTrue("the status line ends above the chips", line.fetchSemanticsNode().boundsInRoot.bottom <= chips.top)
            val label = chip.fetchSemanticsNode().boundsInRoot
            assertTrue("the chip's label is inside its chip: $label in $chips", label.top >= chips.top && label.bottom <= chips.bottom)
        }
    }

    /** The selection's commands keep their words whole there too, at the size the user chose: the row grows taller (a
     *  second line of commands) instead of making the words smaller or breaking one in two. */
    @Test fun atTheLargestTextTheSelectionsCommandsAreWhole() {
        addDirect("$NR/test.bin", start = false)
        waitFor("test.bin")
        fontScale(2f) {
            val id = model.rows.value.single().id
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.selection.add(id) }
            waitFor("1 selected")
            for (word in listOf("Resume", "Pause", "Remove", "Trash", "Delete", "More")) assertCommandWord(word)
            // Spanish's longer words too.
            try {
                InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, "es") }
                rule.waitForIdle()
                for (word in listOf("Reanudar", "Pausar", "Quitar", "Papelera", "Eliminar", "Más")) assertCommandWord(word)
            } finally {
                InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, null) }
            }
        }
    }

    /** At the normal text size nothing grew: the chips stay put when a selection starts or the search opens (#142's
     *  Reviewer: the title row grew 4 dp in selection), and nothing sits over the button row any more. */
    @Test fun atTheNormalTextSizeNoRowGrew() {
        addDirect("$NR/test.bin", start = false)
        waitFor("test.bin")
        fun chipsTop() = rule.onNodeWithText("All 1").fetchSemanticsNode().boundsInRoot.top
        val before = chipsTop()
        val list = rule.onNodeWithText("test.bin").fetchSemanticsNode().boundsInRoot
        val row = rule.onNodeWithTag("button-row").fetchSemanticsNode().boundsInRoot
        assertTrue("the list runs down to the button row: $list, $row", row.top > list.bottom)
        rule.onNodeWithTag("search-button").performClick()
        rule.waitForIdle()
        assertEquals("the chips moved when the search opened", before, chipsTop(), 1f)
        rule.onNodeWithTag("close-search").performClick()
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        rule.waitForIdle()
        val id = model.rows.value.single().id
        InstrumentationRegistry.getInstrumentation().runOnMainSync { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.selection.add(id) }
        waitFor("1 selected")
        assertEquals("the chips moved when the selection started", before, chipsTop(), 1f)
    }

    /** On a narrow phone at the normal text size the six commands stay on one line where their words fit. */
    @Test fun onANarrowPhoneShortCommandsStayOnOneLine() {
        addDirect("$NR/test.bin", start = false)
        waitFor("test.bin")
        narrowPhone {
            val id = model.rows.value.single().id
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.selection.add(id) }
            waitFor("1 selected")
            assertEquals(1, listOf("Resume", "Pause", "Remove", "Trash", "Delete", "More")
                .map { rule.onNodeWithText(it, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot.top }.distinct().size)
        }
    }

    /** At the largest text the Trash's commands keep their icons on one line, though one word takes two. */
    @Test fun atTheLargestTextTheTrashsCommandsLineUp() {
        fontScale(2f) {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Trash) }
            waitFor("Restore")
            val words = listOf("Restore", "Delete permanently", "Empty trash")
            words.forEach(::assertCommandWord)
            // Each word starts under its icon, so one height for the words' tops is one height for the icons.
            val tops = words.map { rule.onNodeWithText(it, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot.top }
            assertTrue("the words start at one height: $tops", tops.max() - tops.min() < 1.5f)
        }
    }

    private fun onMain(what: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(what)
    private fun go(screen: com.herbertcisneros.herbsdownloadmanager.ui.Screen) = onMain { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.go(screen) }

    /** At the normal text size a long second line (a page's address) stays one line: the title row stays 52 dp. */
    @Test fun atTheNormalTextSizeALongSecondLineStaysOneLine() {
        go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.AddLinks(emptyList(), "https://example.com/" + "a-long-address/".repeat(8)))
        rule.waitForIdle()
        assertEquals(1, layoutOf(rule.onNodeWithTag("subtitle", useUnmergedTree = true)).lineCount)
    }

    /** At the largest text the search field keeps its height as typing starts: its two-line hint held it taller. */
    @Test fun atTheLargestTextTheSearchPillKeepsItsHeightWhileTyping() {
        addDirect("$L/small.bin", start = false)  // 🔍 is dimmed on an empty Downloads
        waitFor("small.bin")
        fontScale(2f) {
            rule.searchField()
            fun height() = rule.onNodeWithTag("search").fetchSemanticsNode().boundsInRoot.height
            val before = height()
            rule.searchField().performTextInput("a")
            rule.waitForIdle()
            assertEquals(before, height(), 1f)
        }
    }

    /** At the largest text the search field keeps its height after the window is made anew mid-search (a turn of the
     *  phone): the hint's measured height was lost and the field jumped when cleared (bugs.md). */
    @Test fun atTheLargestTextTheSearchFieldKeepsItsHeightAfterTheWindowIsMadeAnew() {
        addDirect("$L/small.bin", start = false)  // 🔍 is dimmed on an empty Downloads
        waitFor("small.bin")
        fontScale(2f) {
            rule.searchField()
            fun height() = rule.onNodeWithTag("search").fetchSemanticsNode().boundsInRoot.height
            val before = height()
            rule.searchField().performTextInput("a")
            rule.waitForIdle()
            recreate()
            rule.waitForIdle()
            // Still open with its word after the turn.
            rule.onNodeWithText("a", useUnmergedTree = true).assertExists()
            rule.onNodeWithContentDescription("Clear search").performClick()
            rule.waitForIdle()
            assertEquals(before, height(), 1f)
        }
    }

    /** 🔍 turns the title row into the field, with the keyboard: the chips count only what matches; ← and Back each
     *  close it and show every download again, and it opens empty the next time. */
    @Test fun theSearchButtonTurnsTheTitleRowIntoTheField() {
        addDirect("$L/small.bin", start = false)
        addDirect("$L/sum.bin", start = false)
        waitFor("sum.bin")
        rule.onNodeWithTag("search-button").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Downloads").assertDoesNotExist()
        rule.searchField().assertIsFocused()
        rule.searchField().performTextInput("sum")
        waitFor("All 1")
        rule.onNodeWithText("small.bin").assertDoesNotExist()
        rule.onNodeWithTag("close-search").performClick()
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        waitFor("All 2")
        rule.onNodeWithText("Downloads").assertIsDisplayed()
        rule.onNodeWithText("small.bin").assertIsDisplayed()
        assertEquals("the field opens empty", "", rule.searchField().fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsProperties.EditableText].text)
        rule.searchField().performTextInput("sum")
        waitFor("All 1")
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        androidx.test.espresso.Espresso.pressBack()
        waitFor("All 2")
        rule.onNodeWithTag("search").assertDoesNotExist()
        rule.onNodeWithText("Downloads").assertIsDisplayed()
    }

    /** Only 🔍 brings the keyboard: leaving a selection made while searching gives the field back as it was, words
     *  kept and the keyboard still away (#211's Reviewer: the field asked for the keyboard again as it came back). */
    @Test fun leavingASelectionMadeWhileSearchingLeavesTheKeyboardAway() {
        addDirect("$L/small.bin", start = false)
        addDirect("$L/sum.bin", start = false)
        waitFor("sum.bin")
        rule.searchField().performTextInput("small")
        waitFor("All 1")
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        waitUntil(5) { !keyboardShown() }
        selectRow("small.bin")
        rule.onNodeWithText("1 selected").assertIsDisplayed()
        androidx.test.espresso.Espresso.pressBack()
        waitFor("All 1")
        assertEquals("the words stay", "small", rule.searchField().fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsProperties.EditableText].text)
        Thread.sleep(2000)
        assertFalse("the keyboard came back unasked", keyboardShown())
    }

    /** While the search field has the keyboard the button row goes under it, at the normal and the largest text, in
     *  English and Spanish, empty and typed (search.png; the Designer saw it over the keyboard at the largest text). */
    @Test fun whileSearchingTheButtonRowGoesUnderTheKeyboard() {
        addDirect("$L/small.bin", start = false)
        waitFor("small.bin")
        fun check(what: String) {
            waitUntil(10) { !rule.onAllNodesWithTag("button-row").fetchSemanticsNodes().any() }
            assertTrue(what, rule.onAllNodesWithTag("button-row").fetchSemanticsNodes().isEmpty())
        }
        try {
            for (scale in listOf(1f, 2f)) fontScale(scale) {
                for (lang in listOf(null, "es")) {
                    onMain { Words.pick(ctx, model.dataDir.path, lang) }
                    // A new window, as after a change of language (the pictures' run).
                    relaunch()
                    // 🔍 is dimmed until the list is back.
                    waitFor("small.bin")
                    rule.searchField()
                    rule.waitForIdle()
                    check("empty, at $scale, $lang")
                    rule.searchField().performTextInput("small")
                    rule.waitForIdle()
                    check("typed, at $scale, $lang")
                    rule.onNodeWithTag("close-search").performClick()
                    androidx.test.espresso.Espresso.closeSoftKeyboard()
                    rule.waitForIdle()
                }
            }
        } finally {
            onMain { Words.pick(ctx, model.dataDir.path, null) }
        }
    }

    /** The search hint is one whole line: at the largest text on a 320 dp phone (it was cut beside Browse, “Buscar
     *  desca…”), and in Spanish History on a 360 dp phone at the normal size (it took two lines there) (bugs.md). */
    @Test fun theSearchHintIsOneWholeLine() {
        addDirect("$L/small.bin", start = false)  // 🔍 is dimmed on an empty Downloads
        waitFor("small.bin")
        fun assertOneWholeLine(hint: String) {
            val node = rule.onNodeWithText(hint, useUnmergedTree = true)
            assertWhole(node)
            assertEquals("\"$hint\" takes more than one line", 1, layoutOf(node).lineCount)
        }
        try {
            fontScale(2f) {
                narrowPhone {
                    for (lang in listOf(null, "es")) {
                        onMain { Words.pick(ctx, model.dataDir.path, lang) }
                        rule.searchField()
                        val hint = com.herbertcisneros.herbsdownloadmanager.t("main.searchDownloads")
                        waitFor(hint)
                        assertOneWholeLine(hint)
                        rule.onNodeWithTag("close-search").performClick()
                        androidx.test.espresso.Espresso.closeSoftKeyboard()
                        rule.waitForIdle()
                    }
                }
            }
            // (🔍 is dimmed on an empty History: a page to search.)
            model.places.visit("https://example.com/", "Example Domain")
            narrowPhone(360) {
                onMain { Words.pick(ctx, model.dataDir.path, "es") }
                go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.History)
                rule.searchField()
                waitFor("Buscar en el historial")
                assertOneWholeLine("Buscar en el historial")
            }
        } finally {
            onMain { Words.pick(ctx, model.dataDir.path, null) }
        }
    }

    /** At the largest text the search's result line keeps the word searched: it was cut at one line (#142's Designer). */
    @Test fun atTheLargestTextTheSearchsResultLineIsWhole() {
        addDirect("$L/small.bin")
        waitFor("small.bin")
        fontScale(2f) {
            narrowPhone {
                rule.searchField().performTextInput("a long search word")
                rule.waitForIdle()
                // It starts under the chips, not centred in what the keyboard leaves (search.svg's second phone): on
                // the emulator, which shows no keyboard, centred put it far down.
                val field = rule.searchField().fetchSemanticsNode().boundsInRoot.bottom
                val nothing = rule.onNodeWithTag("nothing-here", useUnmergedTree = true).fetchSemanticsNode().boundsInRoot.top
                val gap = with(rule.density) { (nothing - field).toDp().value }
                assertTrue("“Nothing here” starts $gap dp under the search field", gap < 140)
                // Taller than what the keyboard leaves, it rests at its end: the result line is whole without a scroll.
                assertWhole(rule.onNodeWithText("a long search word”", substring = true, useUnmergedTree = true))
            }
        }
    }

    /** On a narrow phone, in Spanish, History's search pill keeps its height as typing starts: ✕ takes some of its
     *  width, and the unseen hint wrapped there (#142's Reviewer). */
    @Test fun onANarrowPhoneHistorysSearchPillKeepsItsHeightWhileTyping() {
        model.places.visit("https://example.com/", "Example Domain")
        // Widths where the hint fits on one line in the empty field but not beside ✕.
        for (dp in listOf(392, 384, 376)) narrowPhone(dp) {
            try {
                onMain { Words.pick(ctx, model.dataDir.path, "es") }
                go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.History)
                rule.onNodeWithTag("search-button").performClick()
                waitFor("Buscar en el historial")
                fun height() = rule.onNodeWithTag("search").fetchSemanticsNode().boundsInRoot.height
                val before = height()
                rule.onNodeWithContentDescription("Buscar en el historial").performTextInput("e")
                rule.waitForIdle()
                assertEquals("at $dp dp", before, height(), 1f)
            } finally {
                onMain { Words.pick(ctx, model.dataDir.path, null) }
                onMain { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.back() }
            }
        }
    }

    /** At the largest text on a narrow phone, an empty screen's explanation can be read to its end: it scrolls. */
    @Test fun atTheLargestTextAnEmptyScreensTextCanBeReadToItsEnd() {
        fontScale(2f) {
            narrowPhone {
                // Downloads' own empty screen, and Site Logins' with a heading that wraps: centred, as its text.
                rule.onNodeWithTag("empty-text", useUnmergedTree = true).performScrollTo().let(::assertWhole)
                assertEquals(androidx.compose.ui.text.style.TextAlign.Center, layoutOf(rule.onNodeWithText("No downloads yet", useUnmergedTree = true)).layoutInput.style.textAlign)
                go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.SignIns)
                waitFor("No site logins yet")
                val text = rule.onNodeWithTag("empty-text", useUnmergedTree = true)
                text.performScrollTo()
                assertWhole(text)
                assertEquals(androidx.compose.ui.text.style.TextAlign.Center, layoutOf(rule.onNodeWithText("No site logins yet", useUnmergedTree = true)).layoutInput.style.textAlign)
            }
        }
    }

    /** At the largest text, in Spanish, History's search hint and Site Logins' commands are whole. */
    @Test fun atTheLargestTextHistorysHintAndSignInsCommandsAreWholeInSpanish() {
        model.places.visit("https://example.com/", "Example Domain")
        fontScale(2f) {
            try {
                onMain { Words.pick(ctx, model.dataDir.path, "es") }
                go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.History)
                rule.searchField()
                waitFor("Buscar en el historial")
                assertWhole(rule.onNodeWithText("Buscar en el historial", useUnmergedTree = true))
                androidx.test.espresso.Espresso.closeSoftKeyboard()
                go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.SignIns)
                waitFor("Crear contraseña")
                val word = rule.onNodeWithText("Crear contraseña", useUnmergedTree = true)
                assertWhole(word)
                assertEquals("every letter is drawn", word.let(::layoutOf).let { it.getLineEnd(it.lineCount - 1) }, "Crear contraseña".length)
            } finally {
                onMain { Words.pick(ctx, model.dataDir.path, null) }
            }
        }
    }

    /** At the largest text the header's status line wraps between its parts, no "·" left at a line's end or start. */
    @Test fun atTheLargestTextTheHeadersStatusBreaksBetweenItsParts() {
        fontScale(2f) {
            for (dp in listOf(411, 320)) narrowPhone(dp) {
                val line = rule.onNodeWithTag("subtitle", useUnmergedTree = true)
                assertWhole(line)
                val text = layoutOf(line)
                val words = text.layoutInput.text.text
                val lines = (0 until text.lineCount).map { words.substring(text.getLineStart(it), text.getLineEnd(it)).trim() }
                assertTrue("at $dp dp: $lines", lines.none { it.startsWith("·") || it.endsWith("·") })
                for (part in listOf("Nothing downloading", "Queue stopped")) assertTrue("at $dp dp \"$part\" is in $lines", lines.joinToString(" ").contains(part))
            }
        }
    }

    /** At the largest text on a narrow phone, a History row keeps its page's name and its time. */
    @Test fun atTheLargestTextAHistoryRowsTimeIsWhole() {
        val at = System.currentTimeMillis()
        model.places.visit("https://example.com/", "Example Domain")
        val time = android.text.format.DateFormat.getTimeFormat(ctx).format(java.util.Date(at))
        fontScale(2f) {
            narrowPhone {
                go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.History)
                waitFor("Example Domain")
                assertWhole(rule.onNodeWithText("Example Domain", useUnmergedTree = true))
                val line = rule.onNodeWithText("example.com", substring = true, useUnmergedTree = true)
                assertWhole(line)
                val shown = layoutOf(line).layoutInput.text.text
                assertTrue("the time $time is in \"$shown\"", shown.endsWith(time) || shown.endsWith(android.text.format.DateFormat.getTimeFormat(ctx).format(java.util.Date(at + 60_000))))
            }
        }
    }

    /** At the largest text on a narrow phone a History row's two-line name is spaced as the lines under it: its lines
     *  were 24 sp apart per 16 sp of text, the site and time's 16 per 12 (#147's Designer, bugs.md). */
    @Test fun atTheLargestTextAHistoryRowsNameIsSpacedAsTheLinesUnderIt() {
        model.places.visit("https://example.com/", "Example Domain")
        fun spacing(node: androidx.compose.ui.test.SemanticsNodeInteraction): Float {
            val style = layoutOf(node).layoutInput.style
            return if (style.lineHeight.isEm) style.lineHeight.value else style.lineHeight.value / style.fontSize.value
        }
        fontScale(2f) {
            narrowPhone {
                go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.History)
                waitFor("Example Domain")
                val name = rule.onNodeWithText("Example Domain", useUnmergedTree = true)
                assertEquals("the name takes two lines", 2, layoutOf(name).lineCount)
                val under = spacing(rule.onNodeWithText("example.com", substring = true, useUnmergedTree = true))
                assertEquals("the name's lines are as far apart as the site and time's", under, spacing(name), 0.02f)
            }
        }
    }

    /** In Spanish, Favorites says "ninguno todavía" (a favorite, not "ninguna", a page), and its ☰ ▸ path is never
     *  broken across lines; History's search result agrees with its count ("1 de 2 páginas contiene") (bugs.md). */
    @Test fun inSpanishFavoritesAndHistorysWordsAgreeAndTheMenuSignsStayWithTheirCommand() {
        // At twice the size on a 320 dp phone the whole path is wider than a line: only ☰ ▸ and the command's first word are held together.
        fun assertPathOnOneLine(node: androidx.compose.ui.test.SemanticsNodeInteraction, path: String) {
            val text = layoutOf(node)
            val words = text.layoutInput.text.text
            val at = words.replace('\u00A0', ' ').indexOf(path)
            assertTrue("\"$path\" is in \"$words\"", at >= 0)
            assertEquals("\"$path\" is on one line of \"$words\"", text.getLineForOffset(at), text.getLineForOffset(at + path.length - 1))
        }
        try {
            onMain { Words.pick(ctx, model.dataDir.path, "es") }
            fontScale(2f) {
                narrowPhone {
                    go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Favorites)
                    waitFor("ninguno todavía")
                    assertFalse(rule.exists("ninguna"))
                    assertPathOnOneLine(rule.onNodeWithTag("empty-text", useUnmergedTree = true).performScrollTo(), "☰ ▸ Añadir")
                    onMain { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.back() }
                    model.places.addFavorite("https://example.com/", "Example Domain")
                    go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Favorites)
                    waitFor("1 página")
                    assertPathOnOneLine(rule.onNodeWithText("guarda aquí la página", substring = true, useUnmergedTree = true), "☰ ▸ Añadir")
                    onMain { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.back() }
                }
            }
            model.places.visit("https://example.org/", "Example Org")
            model.places.visit("https://example.com/", "Example Domain")
            go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.History)
            rule.searchField().performTextInput("org")
            waitFor("1 de 2 páginas contiene “org”")
        } finally {
            onMain { Words.pick(ctx, model.dataDir.path, null) }
        }
    }

    /** The empty screens' headings are semibold, as the mockups draw all of them. */
    @Test fun theEmptyScreensHeadingsAreSemibold() {
        fun semibold(heading: String) {
            waitFor(heading)
            assertEquals(heading, androidx.compose.ui.text.font.FontWeight.SemiBold,
                         layoutOf(rule.onNodeWithText(heading, useUnmergedTree = true)).layoutInput.style.fontWeight)
        }
        semibold("No downloads yet")
        go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.History)
        semibold("No pages yet")
        onMain { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.back() }
        go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Favorites)
        semibold("No favorites yet")
    }

    /** At the largest text an empty filter's "Nothing here" stands above the filter's name, not over it. */
    @Test fun atTheLargestTextAnEmptyFiltersTwoLinesDontOverlap() {
        addDirect("$NR/test.bin", start = false)
        waitFor("test.bin")
        fontScale(2f) {
            rule.onNodeWithText("Finished 0").performScrollTo().performClick()
            val title = rule.onNodeWithText("Nothing here", useUnmergedTree = true)
            val name = rule.onNodeWithText("Finished", useUnmergedTree = true)
            assertWhole(title)
            assertWhole(name)
            val above = title.fetchSemanticsNode().boundsInRoot
            val below = name.fetchSemanticsNode().boundsInRoot
            assertTrue("\"Nothing here\" $above ends above the filter's name $below", above.bottom <= below.top)
        }
    }

    /** At the largest text on a narrow phone, the locked Site Logins explanation is whole. */
    @Test fun atTheLargestTextTheLockedSignInsExplanationIsWhole() {
        model.core.createAdminPassword("correct horse")
        model.core.lockSignIns()
        fontScale(2f) {
            narrowPhone {
                go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.SignIns)
                waitFor("Saved site logins are locked")
                assertWhole(rule.onNodeWithText("Saved site logins are locked", substring = true, useUnmergedTree = true))
            }
        }
    }

    /** At the largest text in a short window the locked explanation scrolls with the sign-ins, which stay in reach. */
    @Test fun atTheLargestTextALockedSignInIsStillInReachInAShortWindow() {
        model.core.createAdminPassword("correct horse")
        model.core.saveSignIn(com.herbertcisneros.herbsdownloadmanager.core.NewSignIn("example.com", "someone", "secret", "", ""))
        model.core.lockSignIns()
        fontScale(2f) {
            // A window as short as half a split screen.
            fun size(args: String, tall: (Int) -> Boolean) {
                InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand("wm size $args").close()
                waitUntil { tall(ctx.resources.configuration.screenHeightDp) }
                Thread.sleep(2000)
                rule.waitForIdle()
            }
            try {
                size("1080x1300") { it < 520 }
                go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.SignIns)
                waitFor("Saved site logins are locked")
                rule.onNodeWithTag("sign-ins").performScrollToNode(androidx.compose.ui.test.hasContentDescription("Edit example.com"))
                // The whole button: "displayed" is also said of the few pixels the list kept below the explanation.
                val delete = rule.onNodeWithContentDescription("Edit example.com").fetchSemanticsNode()
                assertTrue("Delete is out of reach: ${delete.boundsInRoot} of ${delete.size}", delete.boundsInRoot.height >= delete.size.height - 1)
            } finally {
                size("reset") { it > 700 }
            }
        }
    }

    /** Locking with a long list open shows the explanation at the top, not scrolled out of sight above the first row. */
    @Test fun lockingALongListOfSignInsShowsTheExplanation() {
        model.core.createAdminPassword("correct horse")
        for (n in 10..30) model.core.saveSignIn(com.herbertcisneros.herbsdownloadmanager.core.NewSignIn("site$n.example.com", "someone", "secret", "", ""))
        go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.SignIns)
        waitFor("site10.example.com")
        rule.onNodeWithText("Lock").performClick()
        waitFor("locked")
        rule.waitForIdle()
        rule.onNodeWithText("Saved site logins are locked", substring = true, useUnmergedTree = true).assertIsDisplayed().let(::assertWhole)
    }

    /** A new window (the phone turned) keeps the place in a long list of sign-ins. */
    @Test fun aNewWindowKeepsThePlaceInTheSignIns() {
        model.core.createAdminPassword("correct horse")
        for (n in 10..30) model.core.saveSignIn(com.herbertcisneros.herbsdownloadmanager.core.NewSignIn("site$n.example.com", "someone", "secret", "", ""))
        go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.SignIns)
        waitFor("site10.example.com")
        rule.onNodeWithTag("sign-ins").performScrollToNode(androidx.compose.ui.test.hasText("site30.example.com"))
        recreate()
        // A row from the middle of the last screenful: a new list at the top doesn't reach it. (The very last row
        // may come back a few pixels under the list's end.)
        waitFor("site25.example.com")
        rule.onNodeWithText("site25.example.com").assertIsDisplayed()
    }

    /** A command's word: whole, as large as the phone's text asks, on two lines at most and never broken inside a word. */
    private fun assertCommandWord(word: String) {
        val node = rule.onNodeWithText(word, useUnmergedTree = true)
        assertWhole(node)
        val text = layoutOf(node)
        assertEquals("\"$word\" is smaller than the user's text size", 2f, text.layoutInput.density.fontScale, 0.05f)
        assertTrue("\"$word\" takes ${text.lineCount} lines", text.lineCount <= 2)
        for (line in 0 until text.lineCount - 1) assertTrue("\"$word\" is broken inside a word", word[text.getLineEnd(line) - 1].isWhitespace() || word[text.getLineEnd(line)].isWhitespace())
    }

    private fun layoutOf(node: androidx.compose.ui.test.SemanticsNodeInteraction): androidx.compose.ui.text.TextLayoutResult {
        val layouts = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
        node.fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsActions.GetTextLayoutResult].action!!(layouts)
        return layouts.single()
    }

    /** A text drawn whole: no line cut by its own box, and no part of the box clipped away by a parent's. */
    private fun assertWhole(node: androidx.compose.ui.test.SemanticsNodeInteraction) {
        val n = node.fetchSemanticsNode()
        val text = layoutOf(node)
        val words = text.layoutInput.text.text
        assertFalse("\"$words\" doesn't fit its height (${text.lineCount} lines, ${text.size} px drawn in ${n.size} px, font scale ${text.layoutInput.density.fontScale})", text.didOverflowHeight)
        // (didOverflowWidth says yes of whole words here: each line's own width is compared instead.)
        assertTrue("\"$words\" doesn't fit its width", (0 until text.lineCount).all { text.getLineRight(it) - text.getLineLeft(it) <= n.size.width + 1 })
        assertFalse("\"$words\" is cut short", (0 until text.lineCount).any { text.isLineEllipsized(it) })
        assertTrue("\"$words\" is clipped: ${n.boundsInRoot} of ${n.size}", n.boundsInRoot.height >= n.size.height - 1)
    }

    /** A long file name wraps to more lines rather than end in …, each line breaking after a - . or _
     *  (design/android/phone/layout.md, spanish-large.png): in the list and in the Trash, at the normal size and at
     *  the largest text. */
    @Test fun aLongNameWrapsAfterItsDashesDotsAndUnderscores() {
        val name = "ubuntu-24.04.2-desktop-amd64_live-server_with-extra-packages.iso"
        model.core.add("$L/small.bin", emptyList(), dl.path, name, null, 4u, true, null, false, false)
        model.refresh()
        waitUntil { model.rows.value.single().status.isFinished }
        waitFor(name)
        fun check(where: String) {
            val node = rule.onNodeWithText(name, useUnmergedTree = true)
            assertWhole(node)
            val text = layoutOf(node)
            val shown = text.layoutInput.text.text
            assertTrue("$where: \"$name\" is on one line", text.lineCount > 1)
            for (i in 0 until text.lineCount - 1) {
                val line = shown.substring(text.getLineStart(i), text.getLineEnd(i)).trimEnd('​', ' ')
                assertTrue("$where: line ${i + 1} (\"$line\") doesn't end after - . _", line.last() in "-._")
            }
        }
        check("the list")
        fontScale(2f) { check("the list at the largest text") }
        model.trashNow(listOf(model.rows.value.single().id))
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Trash)
        waitFor(name)
        check("the Trash")
        fontScale(2f) { check("the Trash at the largest text") }
    }

    @Test fun aDownloadShowsInTheListAndFinishes() {
        addDirect("$L/small.bin")
        waitFor("small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        waitFor(bytesText(4uL shl 20))
        rule.onNodeWithText("small.bin").assertIsDisplayed()
        assertEquals(4L shl 20, File(dl, "small.bin").length())
    }

    @Test fun chipsCountTheirDownloadsAndTheChosenOneIsRemembered() {
        addDirect("$L/small.bin")
        addDirect("$NR/test.bin", start = false)
        waitUntil { model.rows.value.any { it.status.isFinished } }
        waitFor("Finished 1")
        rule.onNodeWithText("All 2").assertIsDisplayed()
        rule.onNodeWithText("Finished 1").performClick()
        rule.onNodeWithText("test.bin").assertDoesNotExist()
        rule.onNodeWithText("small.bin").assertIsDisplayed()
        relaunch()
        rule.onNodeWithText("Finished 1").assertIsSelected()
        assertEquals(Filter.FINISHED, model.filter.value)
        rule.onNodeWithText("Unfinished 1").performClick()
        rule.onNodeWithText("Downloading 0").performClick()
        rule.onNodeWithText("Nothing here").assertIsDisplayed()
    }

    /** bugs.md 2026-12-05: at the largest text on a narrow phone the chosen chip is in sight as the screen opens; the
     *  chips scroll to it (with Finished chosen only All and Downloading showed, neither selected). */
    @Test fun atTheLargestTextTheChosenChipIsInSight() {
        fontScale(2f) {
            narrowPhone {
                for ((filter, label) in listOf(Filter.FINISHED to "Finished 0", Filter.UNFINISHED to "Unfinished 0")) {
                    InstrumentationRegistry.getInstrumentation().runOnMainSync { model.setFilter(filter) }
                    relaunch()
                    waitFor(label)
                    val chip = rule.onNodeWithText(label).fetchSemanticsNode()
                    assertTrue("“$label” is in sight: ${chip.boundsInRoot} of ${chip.size}", chip.boundsInRoot.width >= chip.size.width - 1)
                }
            }
        }
    }

    /** The chips scroll to the chosen one only when it changes or the screen opens: a row the user scrolled by hand
     *  away from it stays where it was left (#273's Reviewer: keyed on places, every scroll pulled it back). */
    @Test fun theChipsStayWhereTheyAreScrolledByHand() {
        fontScale(2f) {
            narrowPhone {
                waitFor("All 0")
                rule.onNodeWithText("Downloading 0").performTouchInput { swipeLeft() }
                rule.waitForIdle()
                Thread.sleep(1000)
                rule.waitForIdle()
                val all = rule.onNodeWithText("All 0").fetchSemanticsNode()
                assertTrue("the row stays scrolled away from the chosen “All 0”: ${all.boundsInRoot} of ${all.size}", all.boundsInRoot.width < all.size.width - 1)
            }
        }
    }

    /** The search's result line stands under the rows, as the mockup has it (design/android/phone/search.svg). */
    @Test fun theSearchsResultLineIsUnderTheRows() {
        addDirect("$L/small.bin", start = false)
        addDirect("$L/sum.bin", start = false)
        waitFor("sum.bin")
        rule.searchField().performTextInput("s")
        waitFor("2 of 2 downloads hold “s”")
        val line = rule.onNodeWithText("2 of 2 downloads hold “s”").fetchSemanticsNode().boundsInRoot
        for (name in listOf("small.bin", "sum.bin")) {
            val row = rule.onNodeWithText(name).fetchSemanticsNode().boundsInRoot
            assertTrue("$name's row $row ends above the result line $line", row.bottom <= line.top)
        }
    }

    /**
     * bugs.d/mdm-fixes.md: a list that can't be read never stops the app. It is set aside beside the list, the app starts
     * with an empty one, and says so once: not again at the next start.
     */
    @Test fun aDamagedListIsSetAsideAndSaidOnce() {
        waitFor("Herb's DM couldn't read its saved data")
        rule.onNodeWithText("The download list was damaged and no earlier copy was left, so the list starts empty.", substring = true).assertExists()
        val kept = model.dataDir.listFiles().orEmpty().map { it.name }.filter { it.startsWith("downloads.json.damaged-") }
        assertEquals("the damaged list is kept beside it: ${model.dataDir.list()?.toList()}", 1, kept.size)
        rule.onNodeWithText(kept.single(), substring = true).assertExists()
        rule.onNodeWithText("OK").performClick()
        waitGone("couldn't read its saved data")
        relaunch()
        rule.onNodeWithText("No downloads yet").assertIsDisplayed()
        assertFalse(rule.exists("couldn't read its saved data"))
    }

    /** bugs.d/fix-format-name-check.md: New Download names a stream link after the stream (clip.mp4), not its playlist. */
    @Test fun newDownloadNamesAStreamLinkAfterTheStream() {
        rule.onNodeWithContentDescription("New download").performClick()
        rule.onNodeWithTag("link").performTextInput("$L/clip/index.m3u8")
        fun name() = rule.onNodeWithTag("name").fetchSemanticsNode().config
            .getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.EditableText) { null }?.text.orEmpty()
        waitUntil { name().isNotEmpty() }
        assertEquals("clip.mp4", name())
    }

    /** bugs.d/android-search-result-plural.md: with one download the result line says "download", in Spanish too. */
    @Test fun aSearchOfOneDownloadSaysDownload() {
        addDirect("$L/sum.bin", start = false)
        waitFor("sum.bin")
        rule.searchField().performTextInput("sum")
        waitFor("1 of 1 download holds “sum”")
        rule.searchField().performTextInput("x")
        waitFor("0 of 1 download holds “sumx”")
        try {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, "es") }
            waitFor("0 de 1 descarga contiene “sumx”")
        } finally {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, model.dataDir.path, null) }
        }
    }

    @Test fun searchShowsOnlyWhatMatchesAndClearShowsAll() {
        addDirect("$L/small.bin", start = false)
        addDirect("$L/sum.bin", start = false)
        waitFor("sum.bin")
        rule.searchField().performTextInput("sum")
        waitFor("1 of 2 downloads holds “sum”")
        rule.onNodeWithText("All 1").assertIsDisplayed()
        rule.onNodeWithText("small.bin").assertDoesNotExist()
        rule.onNodeWithContentDescription("Clear search").performClick()
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        rule.onNodeWithText("small.bin").assertIsDisplayed()
    }

    @Test fun deleteRemovesTheEntryAndUndoPutsItBack() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        selectRow("small.bin")
        rule.onNodeWithText("1 selected").assertIsDisplayed()
        rule.onNode(hasText("Remove") and hasClickAction()).performClick()
        rule.onNodeWithText("Remove 1 download from the list?").assertIsDisplayed()
        rule.onNodeWithTag("question-action").performClick()
        waitFor("1 removed")
        rule.onNodeWithText("small.bin").assertDoesNotExist()
        assertTrue(File(dl, "small.bin").exists())
        rule.onNodeWithText("Undo").performClick()
        waitFor("small.bin")
        assertEquals(1, model.rows.value.size)
    }

    @Test fun deletingTheFileMovesItToTheTrashAndRestorePutsItBack() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        selectRow("small.bin")
        // Trash asks first; Undo and ☰ ▸ Trash bring it back.
        rule.onNodeWithText("Trash").performClick()
        rule.onNodeWithTag("question-action").performClick()
        waitFor("1 moved to the trash")
        assertFalse(File(dl, "small.bin").exists())
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Trash").performClick()
        waitFor("1 file · ${bytesText(4uL shl 20)}")
        rule.onNodeWithText("small.bin").performClick()
        rule.onNodeWithText("Restore").performClick()
        waitFor("1 restored")
        // A delete made meanwhile shows its Undo here too (Designer: the Trash showed "N removed" without it).
        model.deleteNow(model.rows.value.map { it.id }, false)
        waitFor("1 removed")
        rule.onNodeWithText("Undo").performClick()
        waitFor("1 put back")
        assertTrue(File(dl, "small.bin").exists())
        rule.onNodeWithContentDescription("Navigate up").performClick()
        rule.onNodeWithText("small.bin").assertIsDisplayed()
    }

    /**
     * bugs.md 2026-12-05: the twice-a-second reading of the list ran on a background thread and set the list there, so
     * the screen's collectors resumed on that thread (the Compose test's dispatcher runs them where they're resumed)
     * and one ended in `View.requestLayout` (`CalledFromWrongThreadException`). Readings made off the main thread
     * reach the list on the main thread, and the screen survives a stream of them.
     */
    @Test fun readingsOfTheListMadeInTheBackgroundReachTheScreenOnTheMainThread() {
        val id = addDirect("$L/small.bin", start = false)
        waitFor("small.bin")
        val offMain = java.util.concurrent.atomic.AtomicInteger()
        val seen = java.util.concurrent.atomic.AtomicInteger()
        val watch = kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.Dispatchers.Unconfined).launch {
            // drop(1): the value a collector gets as it starts comes on the thread that starts it (this one).
            model.rows.drop(1).collect {
                seen.incrementAndGet()
                if (android.os.Looper.myLooper() != android.os.Looper.getMainLooper()) offMain.incrementAndGet()
            }
        }
        var failed: Throwable? = null
        val reader = Thread {
            try {
                for (i in 0 until 300) {
                    model.core.setConnections(id, (i % 8 + 1).toUInt())
                    model.refresh()
                    Thread.sleep(5)
                }
            } catch (e: Throwable) { failed = e }
        }
        reader.start()
        reader.join()
        rule.waitForIdle()
        watch.cancel()
        failed?.let { throw AssertionError("a background reading failed: $it", it) }
        assertTrue("the list changed ${seen.get()} times", seen.get() > 1)
        assertEquals("readings that reached the list off the main thread", 0, offMain.get())
        rule.onNodeWithText("small.bin").assertIsDisplayed()
    }

    /**
     * bugs.md 2026-12-02: a note made on one screen gave its full 8 s again on the list or in the Trash (up to about
     * 14 s). It lives its few seconds from when it was made, wherever it shows.
     */
    @Test fun aNoteLastsItsSecondsFromWhenItWasMadeOnTheNextScreen() {
        fun noteFor5sThenGo(text: String, go: () -> Unit) {
            // The note is timed by two clocks: the app reads how long ago it was made from System.nanoTime, and its
            // wait runs on the Compose clock, which under the test rule is the test's own and ran at about 0.6x real
            // time on the Pixel (a note there "lasted" 9.7 s of real time). So the test drives that clock itself: the
            // 5 s before going are real (the app's reading), the rest of the 8 s are the clock's, moved by hand.
            rule.runOnIdle { model.showNote(text, "Undo") {} }
            val stamp = model.note.value!!.stamp
            fun ms() = (System.nanoTime() - stamp) / 1_000_000
            waitFor(text)
            Thread.sleep(5000)
            rule.mainClock.autoAdvance = false
            try {
                // The next screen's note reads its time left somewhere between these two moments of both clocks.
                val clock0 = rule.mainClock.currentTime
                val before = ms()
                rule.mainClock.autoAdvance = true
                go()
                rule.mainClock.autoAdvance = false
                val clock1 = rule.mainClock.currentTime
                val after = ms()
                // Earliest it may end: made `after` ago at clock0; latest: made `before` ago at clock1.
                val earliest = clock0 + 8000 - after
                val latest = clock1 + 8000 - before
                fun showsNote() = rule.runOnIdle { model.note.value?.stamp == stamp }
                rule.mainClock.advanceTimeBy((earliest - 300 - rule.mainClock.currentTime).coerceAtLeast(0))
                assertTrue("“$text” gone before 8 s (went at $before–$after ms, clock $clock0–$clock1)", showsNote())
                rule.onNodeWithText(text).assertIsDisplayed()
                rule.mainClock.advanceTimeBy(latest + 300 - rule.mainClock.currentTime)
                assertTrue("“$text” still shown after 8 s (went at $before–$after ms, clock $clock0–$clock1)", !showsNote())
            } finally {
                rule.mainClock.autoAdvance = true
            }
            waitGone(text, 10)
        }
        noteFor5sThenGo("Made on the list") {
            rule.onNodeWithContentDescription("Main menu").performClick()
            rule.onNodeWithText("Trash").performClick()
            waitFor("Trash")
        }
        noteFor5sThenGo("Made in the Trash") {
            rule.onNodeWithContentDescription("Navigate up").performClick()
            waitFor("No downloads yet")
        }
    }

    @Test fun selectionDimsWhatDoesntApply() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        selectRow("small.bin")
        rule.onNode(hasText("Pause") and hasClickAction()).assertIsNotEnabled()
        rule.onNodeWithContentDescription("Leave selection").performClick()
        rule.onNodeWithText("Downloads").assertIsDisplayed()
    }

    /**
     * enhancements.md 2026-12-03 (Herbert: "the downloads page should have an option to select/deselect all"): Select All
     * in the selection header selects every download shown, then reads Deselect All, which unselects them; ☰ ▸ Tasks ▸
     * Select All starts a selection of them all.
     */
    @Test fun selectAllAndDeselectAll() {
        addDirect("$L/small.bin")
        addDirect("$L/sum.bin")
        waitUntil { model.rows.value.size == 2 && model.rows.value.all { it.status.isFinished } }
        selectRow("small.bin")
        waitFor("1 selected")
        rule.onNodeWithTag("select-all").performClick()
        waitFor("2 selected")
        rule.onNodeWithText("Deselect all").performClick()
        rule.onNodeWithText("Downloads").assertIsDisplayed()
        rule.onNodeWithContentDescription("Main menu", substring = true).performClick()
        rule.onNodeWithText("Tasks").performClick()
        rule.onNodeWithText("Select all").performClick()
        waitFor("2 selected")
    }

    /** android-bugs.md: double-clicking a finished download whose file is gone did nothing. */
    @Test fun tappingAFinishedDownloadWhoseFileIsGoneOpensItsScreen() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        assertTrue(File(dl, "small.bin").delete())
        rule.onNodeWithText("small.bin").performClick()
        waitFor("The file isn't there any more")
        rule.onNodeWithText("Info").assertIsDisplayed()
    }

    /** android-bugs.md: Pause didn't ask first for a download that can't resume (Windows). */
    @Test fun pausingADownloadThatCantResumeAsksFirst() {
        addDirect("$NR/test.bin")
        waitUntil { model.rows.value.single().status.isRunning && !model.rows.value.single().resumable }
        rule.onNodeWithContentDescription("Pause test.bin").performClick()
        rule.onNodeWithText("will start over", substring = true).assertIsDisplayed()
        rule.onNodeWithText("Cancel").performClick()
        assertTrue(model.rows.value.single().status.isRunning)
        rule.onNodeWithContentDescription("Pause test.bin").performClick()
        rule.onNodeWithText("Pause anyway").performClick()
        waitUntil { model.rows.value.single().status.isPaused }
    }

    /** Designer, 2026-12-02: selection shows every row's circle, no row buttons, and "N of M selected" in the footer. */
    @Test fun selectionShowsItsCountAndHidesTheRowsButtons() {
        addDirect("$L/slow.bin")
        addDirect("$L/small.bin", start = false)
        waitUntil { model.rows.value.any { it.status.isRunning } }
        rule.onNodeWithContentDescription("Pause slow.bin").assertIsDisplayed()
        selectRow("small.bin")
        rule.onNodeWithText("1 selected").assertIsDisplayed()
        rule.onNodeWithContentDescription("Pause slow.bin").assertDoesNotExist()
        rule.onNodeWithText("More").performClick()
        rule.onNodeWithTag("moreTitle").assertTextEquals("small.bin")
    }

    /** Designer, 2026-12-02: a running row says "N s left", never a bare figure. */
    @Test fun aRunningRowSaysHowLongIsLeft() {
        addDirect("$L/slow.bin")
        waitUntil { model.rows.value.single().timeLeftText.isNotEmpty() }
        waitFor(" left")
    }

    @Test fun theFooterStartsAndStopsTheQueue() {
        assertFalse(model.queueRunning.value)
        rule.onNodeWithText("Nothing downloading · Queue stopped").assertIsDisplayed()
        rule.onNodeWithContentDescription("Start queue").performClick()
        waitUntil { model.queueRunning.value }
        // Running, the queue button says so: the status line drops "Queue running" (phone/README.md).
        rule.onNodeWithText("Nothing downloading").assertIsDisplayed()
        rule.onNodeWithText("Queue running", substring = true).assertDoesNotExist()
        rule.onNodeWithContentDescription("Stop queue").performClick()
        waitUntil { !model.queueRunning.value }
    }

    @Test fun exitAsksFirstWhileDownloadsRun() {
        addDirect("$L/slow.bin")
        waitUntil { model.rows.value.single().status.isRunning }
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Exit").performClick()
        rule.onNodeWithText("Exit while downloads run?").assertIsDisplayed()
        rule.onNodeWithText("Cancel").performClick()
        assertTrue(model.rows.value.single().status.isRunning)
    }

    @Test fun theMenuHasItsSubmenus() {
        model.startQueue()
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Tasks").performClick()
        rule.onNodeWithText("Move to trash").performClick()
        rule.onNodeWithText("All finished…").assertIsDisplayed()
        // (Its title row goes back to Tasks.)
        rule.onNodeWithText("Move to trash").performClick()
        rule.onNodeWithText("Delete").performClick()
        rule.onNodeWithText("All finished…").assertIsDisplayed()
        // (Downloads has no ‹ of its own now: this is the submenu's.)
        rule.onAllNodes(hasContentDescription("Back") and hasClickAction()).filterToOne(androidx.compose.ui.test.isEnabled()).performClick()
        rule.onNodeWithText("Start queue").assertIsNotEnabled()
    }

    /**
     * enhancements.md 2026-12-03 (Herbert): "Trash sends the file to the bin, while delete deletes it permanently".
     * Delete, its default kept, deletes the file and its entry for good: nothing in the Trash, no Undo. From the row's
     * long-press menu too (Delete…), where Cancel keeps it.
     */
    @Test fun deleteDeletesTheFileForGood() {
        addDirect("$L/small.bin")
        addDirect("$L/sum.bin")
        waitUntil { model.rows.value.size == 2 && model.rows.value.all { it.status.isFinished } }
        selectRow("small.bin")
        rule.onNode(hasText("Delete") and hasClickAction()).performClick()
        rule.onNodeWithTag("question-action").performClick()
        waitFor("1 deleted")
        assertFalse(File(dl, "small.bin").exists())
        assertEquals(listOf("sum.bin"), model.rows.value.map { it.name })
        waitUntil { model.trash.value.isEmpty() }
        assertTrue(!rule.exists("Undo"))
        rule.onNodeWithText("sum.bin").performTouchInput { longClick() }
        rule.onNodeWithText("Delete…").performClick()
        rule.onNode(hasText("Cancel") and hasAnyAncestor(isDialog())).performClick()
        assertTrue(File(dl, "sum.bin").exists())
        rule.onNodeWithText("sum.bin").performTouchInput { longClick() }
        rule.onNodeWithText("Move to trash…").performClick()
        rule.onNodeWithTag("question-action").performClick()
        waitFor("1 moved to the trash")
        assertFalse(File(dl, "sum.bin").exists())
        waitUntil { model.trash.value.size == 1 }
    }

    /**
     * enhancements.md 2026-12-03 (Herbert): "tap and hold until pop up menu appears offering to open file, share file,
     * share link", and "tap-and-hold should select the file first then show the menu so that if no option from the
     * menu is chosen the file is still selected". A finished download offers all three; Share Link opens Android's
     * Sharesheet. One still downloading offers Share Link only (its file isn't there yet). Each long press adds its
     * download to the selection, which stays after the menu closes, ready for Select All.
     */
    @Test fun aLongPressOffersOpenFileShareFileAndShareLink() {
        val device = androidx.test.uiautomator.UiDevice.getInstance(androidx.test.platform.app.InstrumentationRegistry.getInstrumentation())
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        // slow.bin must still be downloading at its long press, after the Sharesheet's waits of up to 10 s each: at
        // the mock's own pace it finished first on the Linux worker's emulator (bugs.d). 20 kB/s gives it ~14 minutes.
        model.setSettings(model.settings.value.copy(speedLimit = 20_000uL))
        addDirect("$L/slow.bin")
        waitUntil { model.rows.value.any { it.status.isRunning } }
        rule.onNodeWithText("small.bin").performTouchInput { longClick() }
        rule.onNodeWithText("1 selected").assertIsDisplayed()
        rule.onNodeWithText("Remove…").assertIsEnabled()
        rule.onNodeWithText("Move to trash…").assertIsEnabled()
        rule.onNodeWithText("Delete…").assertIsEnabled()
        rule.onNodeWithText("Open file").assertIsEnabled()
        rule.onNodeWithText("Share file").assertIsEnabled()
        rule.onNodeWithText("Share link").performClick()
        val sheet = androidx.test.uiautomator.By.pkg(java.util.regex.Pattern.compile("com\\.android\\.intentresolver|android"))
        assertTrue("the Sharesheet opens", device.wait(androidx.test.uiautomator.Until.hasObject(sheet), 10_000))
        device.pressBack()
        device.wait(androidx.test.uiautomator.Until.gone(sheet), 10_000)
        assertTrue("slow.bin is still downloading", model.rows.value.single { it.name == "slow.bin" }.status.isRunning)
        rule.onNodeWithText("slow.bin").performTouchInput { longClick() }
        rule.onNodeWithText("Open file").assertIsNotEnabled()
        rule.onNodeWithText("Share file").assertIsNotEnabled()
        rule.onNodeWithText("Share link").assertIsEnabled()
        device.pressBack()
        rule.waitUntil(5_000) { !rule.exists("Share link") }
        rule.onNodeWithText("2 selected").assertIsDisplayed()
        assertEquals(model.rows.value.map { it.id }.toSet(), com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.selection.toSet())
    }

    /**
     * enhancements.md 2026-12-03 (Herbert): thumbnails "of downloaded content in downloads that support it (pictures,
     * videos, audio with pic tag)", with a switch. A picture, a video and a song with a cover get one; a song without
     * a cover keeps its icon; Show Thumbnails off shows none.
     */
    @Test fun thumbnailsShowPicturesVideoFramesAndCoversAndTheSwitchHidesThem() {
        val names = listOf("picture.png", "clip.mp4", "song.mp3", "plain.mp3")
        for (n in names) addDirect("$L/thumbs/$n")
        waitUntil(60) { model.rows.value.size == 4 && model.rows.value.all { it.status.isFinished } }
        val made = model.rows.value.associate { it.name to (com.herbertcisneros.herbsdownloadmanager.ui.Thumbnails.of(it.path!!, it.kind) != null) }
        assertEquals(mapOf("picture.png" to true, "clip.mp4" to true, "song.mp3" to true, "plain.mp3" to false), made)
        val shown = { rule.onAllNodes(androidx.compose.ui.test.hasTestTag("thumbnail"), useUnmergedTree = true).fetchSemanticsNodes().size }
        try {
            rule.runOnIdle { model.setShowThumbnails(true) }
            runCatching { rule.waitUntil(20_000) { shown() == 3 } }.onFailure { throw AssertionError("thumbnails shown: ${shown()}", it) }
            rule.runOnIdle { model.setShowThumbnails(false) }
            rule.waitUntil(10_000) { shown() == 0 }
        } finally {
            rule.runOnIdle { model.setShowThumbnails(true) }
        }
    }
}

fun hasClickAction() = androidx.compose.ui.test.hasClickAction()
