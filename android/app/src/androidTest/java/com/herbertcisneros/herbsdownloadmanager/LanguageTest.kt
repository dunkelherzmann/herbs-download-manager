package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.platform.app.InstrumentationRegistry
import com.herbertcisneros.herbsdownloadmanager.core.englishLanguageFile
import com.herbertcisneros.herbsdownloadmanager.core.languageImport
import com.herbertcisneros.herbsdownloadmanager.core.languageList
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Settings ▸ Language: Spanish built in, the English file exported and a translation of it imported. */
class LanguageTest : Base() {
    private val dataDir get() = model.dataDir.path

    @After fun english() {
        // Back to the phone's language (English on hdm-test) for the next test class.
        InstrumentationRegistry.getInstrumentation().runOnMainSync { Words.pick(ctx, dataDir, null) }
    }

    private fun openLanguage() {
        rule.onNodeWithContentDescription(t("parts.mainMenu")).performClick()
        rule.onNodeWithText(t("menu.settings")).performClick()
        rule.onNodeWithText(t("settings.language")).performScrollTo().performClick()
    }

    @Test fun spanishTurnsTheWholeAppSpanishAtOnceAndEnglishComesBack() {
        openLanguage()
        rule.onNodeWithTag("language:es").performClick()
        rule.waitForIdle()
        assertEquals("es", Words.code)
        assertEquals("Idioma", t("languages.title"))
        rule.onNodeWithText("Exportar inglés").assertIsDisplayed()
        rule.onNodeWithText("Igual que el teléfono").assertIsDisplayed()
        // The core's texts follow too (a download's status).
        assertEquals("En pausa", com.herbertcisneros.herbsdownloadmanager.core.filterTitle(com.herbertcisneros.herbsdownloadmanager.core.Filter.PAUSED))
        // Kept across a restart of the app.
        restartApp()
        assertEquals("es", Words.code)
        rule.onNodeWithContentDescription(t("parts.mainMenu")).assertIsDisplayed()
        assertEquals("Menú principal", t("parts.mainMenu"))
        // The Settings tab came back with the tabs: go to its Language page.
        InstrumentationRegistry.getInstrumentation().runOnMainSync { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Language) }
        rule.onNodeWithText("Igual que el teléfono").assertIsDisplayed()
        rule.onNodeWithTag("language:en").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Export English").assertIsDisplayed()
    }

    @Test fun theExportedEnglishFileTranslatedAndImportedIsOfferedAndUsed() {
        val english = JSONObject(englishLanguageFile())
        val total = english.length() - 2
        assertTrue("the English file has the app's texts", total > 500)
        // A translator's file: two texts changed, the rest left out.
        val de = JSONObject().put("language.code", "de").put("language.name", "Deutsch")
            .put("languages.title", "Sprache").put("filter.paused", "Angehalten")
        val message = languageImport(dataDir, de.toString()).message
        assertTrue(message, message.contains("2 of $total"))
        assertTrue(languageList(dataDir).any { it.code == "de" && it.imported })
        openLanguage()
        rule.onNodeWithTag("language:de").performScrollTo().performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Sprache").assertIsDisplayed()
        rule.onNodeWithText(english.getString("languages.export")).assertIsDisplayed() // untranslated: English
        rule.onNodeWithContentDescription("Remove Deutsch").performClick()
        rule.onNodeWithText("Remove").performClick()
        rule.waitForIdle()
        assertTrue(languageList(dataDir).none { it.code == "de" })
        rule.onNodeWithText("Language").assertIsDisplayed()
        // The language in use was removed: the page follows the phone again, and says so.
        assertEquals(null, Words.pickedCode)
        rule.onNodeWithTag("language:system").assertIsSelected()
    }
}
