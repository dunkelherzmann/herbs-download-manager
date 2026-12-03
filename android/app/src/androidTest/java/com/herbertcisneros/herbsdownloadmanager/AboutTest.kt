package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

/** About shows the app's real version (android-bugs.md: About showed 0.1.0 on Linux and Windows). */
class AboutTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    /** scripts/version.sh's answer when the test was built, worked out again from VERSION and git. */
    private val expected = InstrumentationRegistry.getArguments().getString("expectedVersion")!!

    @Test fun aboutShowsTheBuildsVersionForTheAppAndTheCore() {
        rule.onNodeWithContentDescription("Main Menu").performClick()
        rule.onNodeWithText("About Herb's Download Manager").performClick()
        rule.onNodeWithText("Version $expected", substring = true).assertIsDisplayed()
        rule.onNodeWithText("core $expected", substring = true).assertIsDisplayed()
        rule.onNodeWithText("Android version: a local build, not published.").assertIsDisplayed()
        rule.onNodeWithText("OK").performClick()
    }

    @Test fun thePackagesVersionIsTheBuilds() {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val info = ctx.packageManager.getPackageInfo(ctx.packageName, 0)
        assertEquals(expected, info.versionName)
        val n = expected.substringBefore('+').split('.').map { it.toLong() }
        assertEquals(n[0] * 10_000_000 + n[1] * 100_000 + n[2], info.longVersionCode)
    }
}
