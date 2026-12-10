package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.test.platform.app.InstrumentationRegistry
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.browser.BrowserSettings
import com.herbertcisneros.herbsdownloadmanager.browser.Gecko
import com.herbertcisneros.herbsdownloadmanager.browser.Hidden
import com.herbertcisneros.herbsdownloadmanager.browser.Translation
import com.herbertcisneros.herbsdownloadmanager.browser.translate
import com.herbertcisneros.herbsdownloadmanager.ui.keptLanguages
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.mozilla.geckoview.TranslationsController.RuntimeTranslation as RT
import java.io.File

/**
 * The translation languages Clear browsing data counts [95]: a language Translate downloaded is listed as kept, with
 * its size, and clearing frees it (bugs.md: after a translation Gecko listed no language as downloaded, so the dialog
 * said "Downloaded again when needed" while German's 44.8 MB sat on the phone). On a real German page, with the
 * language downloaded from Mozilla as a user's would be. Needs the phone's internet.
 */
class TranslationLanguagesTest : Base() {
    companion object {
        /** The same Gecko preferences as BrowseTest's (Gecko reads the file once per test process). */
        @org.junit.BeforeClass @JvmStatic fun geckoPrefs() {
            val ctx = InstrumentationRegistry.getInstrumentation().targetContext
            File(ctx.filesDir, "geckoview-config.yaml").writeText(
                "prefs:\n  network.dns.localDomains: \"www.example.net\"\n  dom.security.https_first: false\n  dom.security.https_first_schemeless: false\n"
            )
        }
    }

    override fun beforeLaunch() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            Browser.reset()
            Hidden.pages.toList().forEach(Hidden::close)
        }
    }

    private val ui get() = com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!

    /** The languages Clear browsing data lists as kept, as "code:bytes". */
    private fun kept(): List<String> {
        var answer: List<String>? = null
        var error: Throwable? = null
        rule.runOnUiThread { keptLanguages().accept({ l -> answer = l.orEmpty().map { "${it.language?.code}:${it.size}" } }, { e -> error = e }) }
        runCatching { waitUntil(20) { answer != null || error != null } }.onFailure { throw AssertionError("Gecko didn't list its languages", it) }
        return answer ?: throw AssertionError("Gecko's languages: $error")
    }

    /** Every language model off the phone (as Clear browsing data's Translation languages does). */
    private fun deleteAllLanguages() {
        var done = false
        rule.runOnUiThread {
            RT.manageLanguageModel(RT.ModelManagementOptions.Builder().operation(RT.DELETE).operationLevel(RT.ALL).build())
                .accept({ done = true }, { done = true })
        }
        waitUntil(60) { done }
    }

    @Test fun aLanguageTranslateDownloadedIsKeptAndClearingFreesIt() {
        rule.onNodeWithTag("browser-button").performClick()
        runCatching { waitUntil(90) { Gecko.ready.value && Browser.shown != null } }
            .onFailure { throw AssertionError("Browser didn't open: ready ${Gecko.ready.value}, page ${Browser.shown}", it) }
        deleteAllLanguages()
        assertFalse("German off the phone before translating: ${kept()}", kept().any { it.startsWith("de:") })

        val url = "https://de.wikipedia.org/wiki/Big_Buck_Bunny"
        rule.runOnUiThread { ui.openPage(url, newTab = true) }
        runCatching { waitUntil(90) { Browser.shown?.url?.contains("de.wikipedia") == true && Browser.shown?.loading == false } }
            .onFailure { throw AssertionError("$url didn't load: at ${Browser.shown?.url}", it) }
        runCatching { waitUntil(30) { Browser.shown?.pageLanguage?.startsWith("de") == true } }
            .onFailure { throw AssertionError("the page's language wasn't found: ${Browser.shown?.pageLanguage}", it) }
        val page = Browser.shown!!
        rule.runOnUiThread { page.translate("de", "en") }
        runCatching { waitUntil(300) { page.translation?.state != Translation.State.Working } }
            .onFailure { throw AssertionError("the translation didn't end: ${page.translation}", it) }
        assertTrue("translated: ${page.translation}", page.translation?.state == Translation.State.Done)

        // Kept once translated (a keep of a language already on the phone answers within a second or two).
        var languages = kept()
        runCatching { waitUntil(30) { kept().also { languages = it }.any { it.startsWith("de:") } } }
            .onFailure { throw AssertionError("German isn't listed as kept after translating: $languages", it) }
        android.util.Log.i("HDMTEST", "kept after translating: $languages")

        // Clear browsing data's Translation languages frees it.
        var cleared = false
        rule.runOnUiThread {
            BrowserSettings.deleteData(ctx, cookies = false, cache = false, permissions = false, languages = true)
                .accept({ cleared = true }, { cleared = true })
        }
        waitUntil(30) { cleared }
        runCatching { waitUntil(60) { kept().also { languages = it }.none { it.startsWith("de:") } } }
            .onFailure { throw AssertionError("German is still kept after clearing: $languages", it) }
    }
}
