package com.dnklhrzmnn.herbsdownloadmanager

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import com.dnklhrzmnn.herbsdownloadmanager.ui.Screen
import com.dnklhrzmnn.herbsdownloadmanager.ui.Ui
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * My requests 1 and 3 of #278 (enhancements.md 2026-12-08): Remove (off the list, the file kept), Trash (the
 * file to the app's Trash) and Delete (the file gone for good) are three commands wherever downloads are picked, each
 * asking first; and Select all is a word I can see in selection mode, not an icon alone.
 */
class SelectionTest : Base() {
    private fun threeFinished() {
        addDirect("$L/small.bin")
        addDirect("$L/sum.bin")
        addDirect("$L/sum.bin.sha256")
        waitUntil { model.rows.value.size == 3 && model.rows.value.all { it.status.isFinished } }
    }

    private fun names() = model.rows.value.map { it.name }.sorted()
    private fun clearNote() = rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
    private fun inDialog(text: String) = rule.onNode(hasText(text) and hasAnyAncestor(isDialog()))
    private fun action() = rule.onNodeWithTag("question-action")
    private fun cancel() = rule.onNodeWithTag("question-cancel")

    /** Selection mode's row: Remove, Trash and Delete, each with its own question that Cancel leaves alone. */
    @Test fun selectionsRemoveTrashAndDeleteEachAskAndDoTheirOwnThing() {
        threeFinished()
        val (first, second, third) = names()

        selectRow(first)
        rule.onNode(hasText("Remove") and hasClickAction()).performClick()
        inDialog("Remove 1 download from the list?").assertIsDisplayed()
        cancel().performClick()
        assertEquals(3, model.rows.value.size)
        rule.onNode(hasText("Remove") and hasClickAction()).performClick()
        action().performClick()
        waitFor("1 removed")
        waitUntil { model.rows.value.size == 2 }
        assertTrue("Remove kept the file", File(dl, first).exists())
        assertTrue(model.trash.value.isEmpty())
        clearNote()

        selectRow(second)
        rule.onNode(hasText("Trash") and hasClickAction()).performClick()
        inDialog("Move 1 download to the trash?").assertIsDisplayed()
        action().performClick()
        waitFor("1 moved to the trash")
        waitUntil { model.trash.value.size == 1 }
        assertFalse(File(dl, second).exists())
        clearNote()

        selectRow(third)
        rule.onNode(hasText("Delete") and hasClickAction()).performClick()
        inDialog("Delete 1 download permanently?").assertIsDisplayed()
        // One action, no choice of two: Remove is its own command now.
        rule.onNodeWithText("Remove from list only").assertDoesNotExist()
        action().performClick()
        waitFor("1 deleted")
        waitUntil { model.rows.value.isEmpty() }
        assertFalse(File(dl, third).exists())
        assertEquals(1, model.trash.value.size)
    }

    /** The long-press menu has the three, each asking. */
    @Test fun theRowMenuHasRemoveTrashAndDelete() {
        threeFinished()
        val (first, second, third) = names()
        fun menu(name: String, item: String) {
            rule.onNodeWithText(name).performTouchInput { longClick() }
            rule.onNodeWithText(item).performClick()
        }
        menu(first, "Remove…")
        action().performClick()
        waitUntil { first !in names() }
        assertTrue(File(dl, first).exists())
        clearNote()
        menu(second, "Move to trash…")
        action().performClick()
        waitUntil { model.trash.value.size == 1 }
        clearNote()
        menu(third, "Delete…")
        action().performClick()
        waitUntil { model.rows.value.isEmpty() }
        assertFalse(File(dl, third).exists())
        assertEquals(1, model.trash.value.size)
    }

    /** A download's own tab has Remove beside Trash and Delete. */
    @Test fun aDownloadsTabHasRemove() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.singleOrNull()?.status?.isFinished == true }
        rule.runOnUiThread { Ui.last!!.go(Screen.Detail(model.rows.value.single().id)) }
        rule.onNode(hasText("Remove") and hasClickAction()).performClick()
        action().performClick()
        waitUntil { model.rows.value.isEmpty() }
        assertTrue(File(dl, "small.bin").exists())
    }

    /** ☰ ▸ Tasks has Remove ▸ beside Move to trash ▸ and Delete ▸, with the same choices. */
    @Test fun tasksHasRemove() {
        threeFinished()
        rule.onNode(hasContentDescription("Main menu", substring = true)).performClick()
        rule.onNodeWithText("Tasks").performClick()
        rule.onNodeWithText("Remove").performClick()
        rule.onNodeWithText("Entire list…").performClick()
        // The question opens as the menu's sheet slides away: wait until it is in sight.
        try {
            waitUntil { runCatching { inDialog("Remove 3 downloads from the list?").assertIsDisplayed() }.isSuccess }
        } catch (e: Throwable) {
            val nodes = rule.onAllNodes(hasText("Remove", substring = true), useUnmergedTree = true).fetchSemanticsNodes()
                .joinToString { "${it.config} @ ${it.boundsInRoot}" }
            throw AssertionError("Remove's question isn't in sight; ask=${Ui.last!!.ask}; nodes: $nodes", e)
        }
        action().performClick()
        waitUntil { model.rows.value.isEmpty() }
        assertEquals(3, dl.listFiles().orEmpty().count { it.isFile })
    }

    /**
     * I couldn't find Select all (an icon alone at the title row's end): it is a word on screen now, and Deselect
     * all once every download shown is picked.
     */
    @Test fun selectAllIsAWordOnScreen() {
        threeFinished()
        selectRow(names().first())
        rule.onNode(hasText("Select all") and hasClickAction()).assertIsDisplayed().performClick()
        waitFor("3 selected")
        rule.onNode(hasText("Deselect all") and hasClickAction()).assertIsDisplayed().performClick()
        rule.onNodeWithText("Downloads").assertIsDisplayed()
    }

    /**
     * enhancements.md 2026-12-18: "make it so that select/deselect is always present on top of the list of downloads".
     * Select all is over the list with nothing selected, selects every download shown, then reads Deselect all.
     */
    @Test fun selectAllIsOverTheListWithNothingSelected() {
        threeFinished()
        assertTrue(Ui.last!!.selection.isEmpty())
        rule.onNodeWithTag("select-all").assertIsDisplayed()
        rule.onNode(hasText("Select all") and hasClickAction()).assertIsDisplayed().performClick()
        waitFor("3 selected")
        assertEquals(model.rows.value.map { it.id }.toSet(), Ui.last!!.selection.toSet())
        rule.onNode(hasText("Deselect all") and hasClickAction()).performClick()
        rule.onNodeWithText("Downloads").assertIsDisplayed()
        rule.onNodeWithTag("select-all").assertIsDisplayed()
        assertTrue(Ui.last!!.selection.isEmpty())
    }

    /**
     * "tap to open and tap n hold for options is what I meant" (2026-12-18): the icon selects and unselects, named for
     * TalkBack; a tap on the rest of the row opens the download even while something is selected.
     */
    @Test fun theIconSelectsAndTheRestOfTheRowOpens() {
        addDirect("$L/small.bin")
        addDirect("$L/sum.bin", start = false)
        waitUntil { model.rows.value.size == 2 && model.rows.value.any { it.status.isFinished } }
        val done = model.rows.value.single { it.name == "small.bin" }.id
        rule.onNode(hasContentDescription("Select small.bin")).performClick()
        waitFor("1 selected")
        assertEquals(setOf(done), Ui.last!!.selection.toSet())
        rule.onNode(hasContentDescription("Unselect small.bin")).assertExists().performClick()
        waitUntil { Ui.last!!.selection.isEmpty() }
        rule.onNodeWithText("Downloads").assertIsDisplayed()
        // A long press on the icon opens the menu too, and selects nothing.
        rule.onNode(hasContentDescription("Select small.bin")).performTouchInput { longClick() }
        rule.onNodeWithText("Share link").assertExists()
        androidx.test.uiautomator.UiDevice.getInstance(androidx.test.platform.app.InstrumentationRegistry.getInstrumentation()).pressBack()
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Share link")).fetchSemanticsNodes().isEmpty() }
        assertTrue(Ui.last!!.selection.isEmpty())
        // Mid-selection, a tap on an unfinished download's name opens its screen and leaves the selection alone.
        selectRow("small.bin")
        rule.onNodeWithText("sum.bin").performClick()
        waitUntil { Ui.last!!.pushed }
        assertEquals(setOf(done), Ui.last!!.selection.toSet())
    }
}
