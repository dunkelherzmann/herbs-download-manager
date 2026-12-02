package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.isDialog
import com.herbertcisneros.herbsdownloadmanager.core.bytesText
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import com.herbertcisneros.herbsdownloadmanager.core.Filter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The main screen (design/android/layout.md): list, chips, search, selection, Delete with Undo, the footer. */
class MainScreenTest : Base() {
    @Test fun anEmptyListSaysHowToAddDownloads() {
        rule.onNodeWithText("No downloads yet").assertIsDisplayed()
        rule.onNodeWithText("Tap + to add a link, Browse to find files on a page, or share a link from another app").assertIsDisplayed()
        rule.onNodeWithText("Browse").assertIsDisplayed()
        rule.onNodeWithContentDescription("Search").assertIsDisplayed()
        rule.onNodeWithContentDescription("New Download").assertIsDisplayed()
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

    @Test fun searchShowsOnlyWhatMatchesAndBackClosesIt() {
        addDirect("$L/small.bin", start = false)
        addDirect("$L/sum.bin", start = false)
        waitFor("sum.bin")
        rule.onNodeWithContentDescription("Search").performClick()
        rule.onNodeWithTag("search").performTextInput("sum")
        waitFor("1 of 2 downloads hold “sum”")
        rule.onNodeWithText("small.bin").assertDoesNotExist()
        rule.onNodeWithContentDescription("Back").performClick()
        rule.onNodeWithText("small.bin").assertIsDisplayed()
    }

    @Test fun deleteRemovesTheEntryAndUndoPutsItBack() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        rule.onNodeWithText("small.bin").performTouchInput { longClick() }
        rule.onNodeWithText("1 selected").assertIsDisplayed()
        rule.onNodeWithText("Delete").performClick()
        rule.onNodeWithText("Delete 1 download?").assertIsDisplayed()
        rule.onNodeWithText("Remove only the entries").assertIsSelected()
        rule.onNode(hasText("Delete") and hasClickAction() and hasAnyAncestor(isDialog())).performClick()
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
        rule.onNodeWithText("small.bin").performTouchInput { longClick() }
        rule.onNodeWithText("Delete").performClick()
        rule.onNodeWithText("Also move the files to the Trash").performClick()
        rule.onNode(hasText("Delete") and hasClickAction() and hasAnyAncestor(isDialog())).performClick()
        waitFor("1 removed")
        assertFalse(File(dl, "small.bin").exists())
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("Trash").performClick()
        waitFor("1 file · ${bytesText(4uL shl 20)}")
        rule.onNodeWithText("small.bin").performClick()
        rule.onNodeWithText("Restore").performClick()
        waitFor("1 restored")
        assertTrue(File(dl, "small.bin").exists())
        rule.onNodeWithContentDescription("Back").performClick()
        rule.onNodeWithText("small.bin").assertIsDisplayed()
    }

    @Test fun selectionDimsWhatDoesntApply() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        rule.onNodeWithText("small.bin").performTouchInput { longClick() }
        rule.onNode(hasText("Pause") and hasClickAction()).assertIsNotEnabled()
        rule.onNodeWithContentDescription("Leave selection").performClick()
        rule.onNodeWithText("Herb's DM").assertIsDisplayed()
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
        rule.onNodeWithText("Pause Anyway").performClick()
        waitUntil { model.rows.value.single().status.isPaused }
    }

    @Test fun theFooterStartsAndStopsTheQueue() {
        assertFalse(model.queueRunning.value)
        rule.onNodeWithText("Queue stopped", substring = true).assertIsDisplayed()
        rule.onNodeWithContentDescription("Start Queue").performClick()
        waitUntil { model.queueRunning.value }
        waitFor("Queue running")
        rule.onNodeWithContentDescription("Stop Queue").performClick()
        waitUntil { !model.queueRunning.value }
    }

    @Test fun quitAsksFirstWhileDownloadsRun() {
        addDirect("$L/slow.bin")
        waitUntil { model.rows.value.single().status.isRunning }
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("Quit Herb's DM").performClick()
        rule.onNodeWithText("Downloads are running.", substring = true).assertIsDisplayed()
        rule.onNodeWithText("Cancel").performClick()
        assertTrue(model.rows.value.single().status.isRunning)
    }

    @Test fun theMenuHasItsSubmenus() {
        model.startQueue()
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("Tasks").performClick()
        rule.onNodeWithText("Delete").performClick()
        rule.onNodeWithText("All Finished…").assertIsDisplayed()
        rule.onNode(hasContentDescription("Back") and hasClickAction()).performClick()
        rule.onNodeWithText("Start Queue").assertIsNotEnabled()
    }
}

fun hasClickAction() = androidx.compose.ui.test.hasClickAction()
