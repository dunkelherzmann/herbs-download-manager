package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.onNodeWithText
import com.herbertcisneros.herbsdownloadmanager.ui.Ask
import com.herbertcisneros.herbsdownloadmanager.ui.Screen
import com.herbertcisneros.herbsdownloadmanager.ui.Ui
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Every question reads | Cancel | action |, Cancel the default (enhancements.md 2026-12-08, Herbert's request 2 of
 * #278): Cancel sits left of the action and is the filled button, and the action is a plain text button.
 */
class QuestionsTest : Base() {
    private fun ask(what: Ask) = rule.runOnUiThread { Ui.last!!.ask = what }

    /** Cancel is left of the action, and filled where the action is not (a pixel inside each button's left padding). */
    private fun assertCancelFirstAndFilled(actionTag: String) {
        val cancel = rule.onNodeWithTag("question-cancel").fetchSemanticsNode().boundsInRoot
        val action = rule.onNodeWithTag(actionTag).fetchSemanticsNode().boundsInRoot
        assertTrue("Cancel $cancel isn't left of the action $action", cancel.right <= action.left)
        fun edge(tag: String) = rule.onNodeWithTag(tag).captureToImage().toPixelMap().let { it[6, it.height / 2] }
        assertNotEquals("Cancel isn't filled: it looks like the action", edge(actionTag), edge("question-cancel"))
    }

    @Test fun aQuestionPutsCancelFirstAndCancelKeepsEverything() {
        val id = addDirect("$L/small.bin", start = false)
        ask(Ask.Restart(listOf(id)))
        assertCancelFirstAndFilled("question-action")
        rule.onNodeWithTag("question-cancel").performClick()
        rule.waitForIdle()
        assertEquals(null, Ui.last!!.ask)
        assertEquals(listOf(id), model.rows.value.map { it.id })
    }

    @Test fun deletePutsCancelFirstAndCancelKeepsTheDownload() {
        val id = addDirect("$L/small.bin", start = false)
        ask(Ask.Delete(listOf(id)))
        assertCancelFirstAndFilled("question-action")
        rule.onNodeWithTag("question-cancel").performClick()
        rule.waitForIdle()
        assertEquals(null, Ui.last!!.ask)
        assertEquals(listOf(id), model.rows.value.map { it.id })
    }

    /** The two questions that draw their own buttons, Clear history and Clear browsing data, read the same way. */
    @Test fun clearHistoryPutsCancelFirstAndCancelKeepsTheHistory() {
        model.places.visit("https://example.com/", "Example", System.currentTimeMillis())
        rule.runOnUiThread { Ui.last!!.go(Screen.History) }
        rule.onNodeWithText("Clear history…").performClick()
        assertCancelFirstAndFilled("question-action")
        rule.onNodeWithTag("question-cancel").performClick()
        rule.waitForIdle()
        assertEquals(1, model.places.history.value.size)
    }

    @Test fun clearBrowsingDataPutsCancelFirst() {
        rule.runOnUiThread { Ui.last!!.go(Screen.Settings) }
        rule.onNodeWithText("Clear browsing data…").inSight().performClick()
        assertCancelFirstAndFilled("question-action")
        rule.onNodeWithTag("question-cancel").performClick()
        rule.waitForIdle()
        assertEquals(0, rule.onAllNodes(androidx.compose.ui.test.hasTestTag("question-cancel")).fetchSemanticsNodes().size)
    }
}
