package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** About shows the app's real version (android-bugs.md: About showed 0.1.0 on Linux and Windows). */
class AboutTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    /** scripts/version.sh's answer when the test was built, worked out again from VERSION and git. */
    private val expected = InstrumentationRegistry.getArguments().getString("expectedVersion")!!

    @Test fun aboutShowsTheBuildsVersionForTheAppAndTheCore() {
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("About Herb's Download Manager").performClick()
        rule.onNodeWithText("Version $expected", substring = true).assertIsDisplayed()
        rule.onNodeWithText("core $expected", substring = true).assertIsDisplayed()
        // Published since 2026-12-09: the note that called it a local build is gone.
        rule.onNodeWithText("local build", substring = true).assertDoesNotExist()
        rule.onNodeWithText("OK").performClick()
    }

    /** FDK AAC's licence asks for its full text with every binary: the APK carries the third-party notices. */
    @Test fun theApkCarriesTheThirdPartyNotices() {
        val app = androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().targetContext
        val notices = app.assets.open("THIRD-PARTY-NOTICES.md").bufferedReader().use { it.readText() }
        assertTrue(notices.contains("Software License for The Fraunhofer FDK AAC Codec Library for Android"))
    }

    /** The "as is" notice (enhancements.md): About shows its short form, and Licence the full notice and LICENSE. */
    @Test fun aboutShowsTheAsIsNoticeAndLicenceOpensTheFullTextAndLicense() {
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("About Herb's Download Manager").performClick()
        rule.onNodeWithText(
            "Provided as is, without warranty. You're responsible for what you download and for using it lawfully; " +
                "the author isn't responsible for misuse.",
        ).inSight().assertIsDisplayed()
        rule.onNodeWithText("Licence").inSight().performClick()
        rule.onNodeWithText("You alone are responsible for what you download with it", substring = true).assertIsDisplayed()
        rule.onNodeWithText("The author is not responsible for any unlawful use.", substring = true).assertIsDisplayed()
        rule.onNodeWithText("The MIT licence").assertIsDisplayed()
        // LICENSE word for word, its 80-column lines joined: the first paragraph and the warranty's start.
        rule.onNodeWithText("MIT License\n\nCopyright (c) 2026 Herbert Cisneros\n\nPermission is hereby granted", substring = true).assertExists()
        rule.onNodeWithText("THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,", substring = true)
            .inSight().assertIsDisplayed()
        // OK goes back to About, whose OK closes it.
        rule.onNodeWithText("OK").performClick()
        rule.onNodeWithText("By dunkelherzmann").assertIsDisplayed()
        rule.onNodeWithText("OK").performClick()
        rule.onNodeWithText("By dunkelherzmann").assertDoesNotExist()
    }

    @Test fun thePackagesVersionIsTheBuilds() {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val info = ctx.packageManager.getPackageInfo(ctx.packageName, 0)
        assertEquals(expected, info.versionName)
        val n = expected.substringBefore('+').split('.').map { it.toLong() }
        assertEquals(n[0] * 10_000_000 + n[1] * 100_000 + n[2], info.longVersionCode)
    }
}
