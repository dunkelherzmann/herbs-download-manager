package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import org.junit.Assert.assertEquals
import org.junit.Test

/** The Trash (design/android/phone/layout.md, decision 2): picking files, Restore, Delete permanently, Empty trash. */
class TrashTest : Base() {
    /** Two downloads deleted to the Trash, and the Trash open with neither picked. */
    private fun twoInTheTrash() {
        addDirect("$L/small.bin")
        addDirect("$L/sum.bin")
        waitUntil { model.rows.value.size == 2 && model.rows.value.all { it.status.isFinished } }
        model.trashNow(model.rows.value.map { it.id })
        rule.runOnUiThread { model.note.value?.let { model.clearNote(it) } }
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Trash").performClick()
        waitFor("2 files ·")
    }

    /**
     * bugs.md 2026-12-08 (Herbert): the Trash had no Select all or Deselect all, while Downloads' selection has both.
     * Select all picks every file in the Trash and turns into Deselect all, which picks none again.
     */
    @Test fun selectAllPicksEveryFileAndDeselectAllPicksNone() {
        twoInTheTrash()
        rule.onNodeWithText("Restore").assertIsNotEnabled()
        rule.onNodeWithContentDescription("Select all").performClick()
        rule.onNodeWithText("Restore").assertIsEnabled()
        rule.onNodeWithText("Delete permanently").assertIsEnabled()
        rule.onNodeWithContentDescription("Select all").assertDoesNotExist()
        rule.onNodeWithContentDescription("Deselect all").performClick()
        rule.onNodeWithText("Restore").assertIsNotEnabled()
        rule.onNodeWithContentDescription("Deselect all").assertDoesNotExist()
        // One file picked by hand: Select all adds the rest.
        rule.onNodeWithText("small.bin").performClick()
        rule.onNodeWithContentDescription("Select all").performClick()
        rule.onNodeWithText("Restore").performClick()
        waitFor("2 restored")
        waitUntil { model.trash.value.isEmpty() }
        assertEquals(2, model.rows.value.size)
    }

    /**
     * Every file picked (one tap each) and Delete permanently pressed: the question is Delete permanently's, not Empty trash's (it
     * asked "Empty the trash?" whenever the files picked were all of them); Cancel keeps them, the action deletes them.
     */
    @Test fun deletingEveryPickedFileAsksDeletePermanently() {
        twoInTheTrash()
        rule.onNodeWithText("small.bin").performClick()
        rule.onNodeWithText("sum.bin").performClick()
        rule.onNodeWithText("Delete permanently").performClick()
        rule.onNodeWithText("Delete permanently?").assertExists()
        rule.onNodeWithText("Empty the trash?").assertDoesNotExist()
        rule.onNodeWithText("Cancel").performClick()
        assertEquals(2, model.trash.value.size)
        rule.onNodeWithText("Delete permanently").performClick()
        rule.onAllNodesWithTextExact("Delete permanently").let { it[it.fetchSemanticsNodes().size - 1].performClick() }
        waitUntil { model.trash.value.isEmpty() }
        // Empty trash still asks its own question.
        rule.onNodeWithContentDescription("Navigate up").performClick()
        twoInTheTrash()
        rule.onNodeWithText("Empty trash").performClick()
        rule.onNodeWithText("Empty the trash?").assertExists()
        rule.onNodeWithText("Cancel").performClick()
    }

    private fun androidx.compose.ui.test.junit4.ComposeTestRule.onAllNodesWithTextExact(text: String) =
        onAllNodes(androidx.compose.ui.test.hasText(text, substring = false))
}
