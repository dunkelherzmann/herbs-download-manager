package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import com.herbertcisneros.herbsdownloadmanager.ui.FilesDark
import com.herbertcisneros.herbsdownloadmanager.ui.FilesLight
import com.herbertcisneros.herbsdownloadmanager.ui.connectionCount
import com.herbertcisneros.herbsdownloadmanager.ui.footerText
import com.herbertcisneros.herbsdownloadmanager.ui.shortFolder
import com.herbertcisneros.herbsdownloadmanager.ui.folderName
import com.herbertcisneros.herbsdownloadmanager.ui.stateText
import com.herbertcisneros.herbsdownloadmanager.ui.rowLine
import com.herbertcisneros.herbsdownloadmanager.core.ChecksumAlgorithm
import com.herbertcisneros.herbsdownloadmanager.core.DownloadStatus
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.longClick
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The Designer's round-2 findings (design/reviews.md, 2026-12-02): text that fits and the Files app's colours. */
class LookTest : Base() {
    @Test fun theFooterLeavesOutASpeedNotKnownYet() {
        assertEquals("1 active", footerText(1, "", 0, true, null))
        assertEquals("Nothing downloading · Queue stopped", footerText(0, "", 0, false, null))
    }

    /** phone/README.md: the status line drops "Queue running", which the queue button shows (main.svg). */
    @Test fun theStatusLineLeavesTheRunningQueueToItsButton() {
        assertEquals("2 active · 9.3 MB/s · 2 waiting", footerText(2, "9.3 MB/s", 2, true, "Queue running, 2 waiting"))
        assertEquals("2 waiting", footerText(0, "", 2, true, null))
        assertEquals("Nothing downloading", footerText(0, "", 0, true, "Queue running"))
        assertEquals("1 active · then quits", footerText(1, "", 0, true, "Queue running, then quits"))
        assertEquals("Queue stopped · 3 waiting", footerText(0, "", 3, false, "Queue stopped, 3 waiting"))
        // The core's count a moment older than the rows: still no second "Queue running" (review of #330).
        assertEquals("1 active · 9.3 MB/s · 3 waiting", footerText(1, "9.3 MB/s", 3, true, "Queue running, 2 waiting"))
        assertEquals("Queue stopped · 3 waiting", footerText(0, "", 3, false, "Queue stopped, 2 waiting"))
    }

    @Test fun rowsNameAFolderByItsOwnName() {
        assertEquals("Download", shortFolder("/storage/emulated/0/Download"))
        assertEquals("Download", shortFolder("/storage/emulated/0/Download/"))
        assertEquals("files", shortFolder("/storage/emulated/0/Android/data/com.herbertcisneros.herbsdownloadmanager/files"))
    }

    /** Reviewer: Settings and Info keep the folder's place, so two folders of one name never read the same. */
    @Test fun settingsAndInfoNameAFolderWithItsPlace() {
        val root = android.os.Environment.getExternalStorageDirectory().path
        assertEquals("Download", folderName("$root/Download"))
        assertEquals("Download/Movies", folderName("$root/Download/Movies"))
        assertEquals("Documents/Download", folderName("$root/Documents/Download"))
    }

    @Test fun aMirrorsConnectionsFollowTheirNumber() {
        assertEquals("1 connection", connectionCount(1u))
        assertEquals("3 connections", connectionCount(3u))
    }

    /** layout.md decision 4: measured from files-app-light.png and files-app-dark.png, the same on every phone. */
    @Test fun theColoursAreTheFilesApps() {
        assertEquals(Color.White, FilesLight.surface)
        assertEquals(Color(0xFF1E88E5), FilesLight.primary)
        assertEquals(Color(0xFFE0E0E0), FilesLight.outlineVariant)
        assertEquals(Color(0xFF202124), FilesDark.surface)
        assertEquals(Color(0xFF8AB4F8), FilesDark.primary)
        assertEquals(Color(0xFF5F6368), FilesDark.outlineVariant)
    }

    /** Round 3: the header says the state alone; the percentage is under the bar. */
    @Test fun theDownloadScreensHeaderSaysTheStateAlone() {
        val id = addDirect("$NR/test.bin", start = false)
        waitUntil { model.rows.value.any { it.id == id } }
        val row = model.rows.value.first { it.id == id }
        assertTrue(row.status.isPaused || row.status.isWaiting)
        assertEquals(if (row.status.isPaused) "Paused" else "Waiting", stateText(row))
        // A finished torrent still sending to others says so, as its row does (Part I §19).
        val finished = row.copy(status = DownloadStatus.Finished)
        assertEquals("Finished", stateText(finished))
        assertEquals("Sharing", stateText(finished, sharing = true))
    }

    /** Round 3: Options has no Set Checksum button; a whole value applies as it's typed, an empty one clears it. */
    @Test fun aChecksumAppliesAsItsTyped() {
        val id = addDirect("$NR/test.bin", start = false)
        val name = model.rows.value.first { it.id == id }.name
        waitFor(name)
        rule.onNodeWithText(name).performClick()
        rule.onNode(hasText("Options") and hasClickAction()).performClick()
        rule.onNodeWithText("Checksum to verify at the end").assertIsDisplayed()
        rule.onNodeWithText("Set Checksum").assertDoesNotExist()
        rule.onNode(hasText("Expected value") and hasSetTextAction()).performTextInput("a".repeat(64))
        waitUntil { model.core.detail(id)?.checksumAlgorithm == ChecksumAlgorithm.SHA256 }
        // Reviewer: a value of no known length says so and keeps the checksum set before.
        rule.onNode(hasText("Expected value") and hasSetTextAction()).performTextClearance()
        rule.onNode(hasText("Expected value") and hasSetTextAction()).performTextInput("a".repeat(63))
        waitFor("Not a checksum of a known length")
        assertEquals(ChecksumAlgorithm.SHA256, model.core.detail(id)?.checksumAlgorithm)
        // Back to the saved value: the error goes.
        rule.onNode(hasText("Expected value") and hasSetTextAction()).performTextInput("a")
        waitGone("Not a checksum of a known length")
        rule.onNode(hasText("Expected value") and hasSetTextAction()).performTextClearance()
        waitUntil { model.core.detail(id)?.checksumAlgorithm == null }
        // A value typed and the tab left at once still applies.
        rule.onNode(hasText("Expected value") and hasSetTextAction()).performTextInput("b".repeat(32))
        rule.onNodeWithText("Info").performClick()
        waitUntil { model.core.detail(id)?.checksumAlgorithm == ChecksumAlgorithm.MD5 }
    }

    /** Round 3: a row with nothing fetched and no size says only its state, not "0 bytes / Unknown". */
    @Test fun aRowWithNothingFetchedLeavesOutItsSize() {
        val id = addDirect("$L/no-such-file.bin")
        waitUntil { model.rows.value.first { it.id == id }.status.isFailed }
        val row = model.rows.value.first { it.id == id }
        assertEquals(row.statusText, rowLine(row))
    }

    @Test fun settingsSwitchesCarryTheirNames() {
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Settings").performClick()
        rule.onNodeWithContentDescription("Check for a VPN").performScrollTo().assertIsDisplayed()
        rule.onNodeWithContentDescription("Only on Wi-Fi").performScrollTo().assertIsDisplayed()
    }

    /** Designer round 4: a Waiting row's button is Resume, as the mockup draws it, and starts that download now. */
    @Test fun aWaitingRowsButtonResumesIt() {
        addDirect("$L/slow.bin", start = false)
        waitUntil { model.rows.value.single().status.isWaiting }
        rule.onNodeWithContentDescription("Pause slow.bin").assertDoesNotExist()
        rule.onNodeWithContentDescription("Resume slow.bin").performClick()
        waitUntil { !model.rows.value.single().status.isWaiting }
    }

    /** Spec M3: Add Mirror… works on a finished download too (the mirror is used when it restarts). */
    @Test fun aFinishedDownloadTakesAMirror() {
        addDirect("$L/small.bin")
        waitUntil { model.rows.value.single().status.isFinished }
        // Tapping a finished one opens its file: its More sheet has Add Mirror….
        selectRow("small.bin")
        rule.onNodeWithText("More").performClick()
        rule.onNodeWithText("Add mirror…").performClick()
        rule.onNode(hasSetTextAction() and androidx.compose.ui.test.hasAnyAncestor(androidx.compose.ui.test.isDialog())).performTextInput("$M1/small.bin")
        rule.onNodeWithText("Add").performClick()
        waitUntil { model.core.detail(model.rows.value.single().id)?.sources.orEmpty().any { it.url == "$M1/small.bin" } }
    }
}
