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
import org.junit.Assert.assertEquals
import org.junit.Test

/** The Designer's round-2 findings (design/reviews.md, 2026-12-02): text that fits and the Files app's colours. */
class LookTest : Base() {
    @Test fun theFooterLeavesOutASpeedNotKnownYet() {
        assertEquals("1 active · Queue running", footerText(1, "", 0, true, null))
        assertEquals("2 active · 3.3 MB/s · Queue running, 1 waiting", footerText(2, "3.3 MB/s", 1, true, null))
        assertEquals("Nothing downloading · Queue stopped", footerText(0, "", 0, false, null))
        assertEquals("Queue running, 2 waiting", footerText(0, "", 2, true, null))
    }

    @Test fun rowsNameAFolderByItsOwnName() {
        assertEquals("Download", shortFolder("/storage/emulated/0/Download"))
        assertEquals("Download", shortFolder("/storage/emulated/0/Download/"))
        assertEquals("files", shortFolder("/storage/emulated/0/Android/data/com.herbertcisneros.herbsdownloadmanager/files"))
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

    @Test fun settingsSwitchesCarryTheirNames() {
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("Settings").performClick()
        rule.onNodeWithContentDescription("Check for a VPN").performScrollTo().assertIsDisplayed()
        rule.onNodeWithContentDescription("Only on Wi-Fi").performScrollTo().assertIsDisplayed()
    }
}
