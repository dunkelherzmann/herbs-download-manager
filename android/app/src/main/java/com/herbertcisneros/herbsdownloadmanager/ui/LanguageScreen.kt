package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.DeleteForever
import androidx.compose.material.icons.outlined.FileDownload
import androidx.compose.material.icons.outlined.FileUpload
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ListItem
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.Words
import com.herbertcisneros.herbsdownloadmanager.core.CoreException
import com.herbertcisneros.herbsdownloadmanager.core.LanguageInfo
import com.herbertcisneros.herbsdownloadmanager.core.englishLanguageFile
import com.herbertcisneros.herbsdownloadmanager.core.languageChoose
import com.herbertcisneros.herbsdownloadmanager.core.languageImport
import com.herbertcisneros.herbsdownloadmanager.core.languageList
import com.herbertcisneros.herbsdownloadmanager.core.languageRemove
import com.herbertcisneros.herbsdownloadmanager.t
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The message dialog's text (an import's result): outside the screen so the picture test can show it. */
internal var languageMessage by mutableStateOf<String?>(null)

/** A language's name in the page's own language ("inglés" in Spanish); its own name when Android doesn't know it. */
private fun nameInPage(code: String, own: String): String =
    java.util.Locale.forLanguageTag(code).getDisplayLanguage(java.util.Locale.forLanguageTag(Words.code))
        .takeIf { it.isNotEmpty() && it != code } ?: own

/** The file name Export suggests. */
const val ENGLISH_FILE_NAME = "Herb's DM - English.json"

/** Settings ▸ Language's line: the language picked, or "Follow the Phone (Español)". */
fun languageSummary(ctx: android.content.Context, dataDir: String): String {
    val all = languageList(dataDir)
    val picked = (Words.pickedCode ?: Words.picked(ctx))?.let { code -> all.firstOrNull { it.code.equals(code, true) } }
    return picked?.name ?: t("languages.followPhone.with", "language" to nameInPage(Words.code, all.firstOrNull { it.code == Words.code }?.name ?: Words.code))
}

/**
 * Settings ▸ Language (enhancements.md, "Translate the app with a language file"): Follow the Phone, the built-in
 * languages and the imported ones; Export English Language File… saves the English file to translate, Import Language
 * File… checks one and keeps it in the data folder's `languages/`, and an imported language can be removed.
 */
@Composable
fun LanguageScreen(ui: Ui) {
    val ctx = LocalContext.current
    val dataDir = ui.model.dataDir.path
    val scope = rememberCoroutineScope()
    var version by remember { mutableIntStateOf(0) }
    val all = remember(version, Words.code, languageMessage) { languageList(dataDir) }
    remember(version) { Words.picked(ctx) }
    val picked = Words.pickedCode
    var remove by remember { mutableStateOf<LanguageInfo?>(null) }
    fun pick(code: String?) {
        Words.pick(ctx, dataDir, code)
        ui.model.refresh()
        version++
    }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        uri ?: return@rememberLauncherForActivityResult
        scope.launch {
            val ok = withContext(Dispatchers.IO) {
                runCatching { ctx.contentResolver.openOutputStream(uri, "wt")!!.use { it.write(englishLanguageFile().toByteArray()) } }.isSuccess
            }
            languageMessage = if (ok) t("languages.exported") else t("languages.exportFailed")
        }
    }
    val import = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri ?: return@rememberLauncherForActivityResult
        scope.launch {
            languageMessage = withContext(Dispatchers.IO) {
                val text = runCatching { ctx.contentResolver.openInputStream(uri)!!.use { it.readBytes().decodeToString() } }
                text.fold(
                    { json ->
                        try {
                            languageImport(dataDir, json).message
                        } catch (e: CoreException) {
                            t("languages.importFailed", "reason" to e.text())
                        }
                    },
                    { t("languages.readFailed") },
                )
            }
            Words.use(ctx, dataDir)
            ui.model.refresh()
            version++
        }
    }
    TabScaffold(ui, t("languages.title"), languageSummary(ctx, dataDir), foot = {
        CommandRow {
            Command(Icons.Outlined.FileUpload, t("languages.export")) { export.launch(ENGLISH_FILE_NAME) }
            Command(Icons.Outlined.FileDownload, t("languages.import")) { import.launch(arrayOf("application/json", "text/plain", "application/octet-stream")) }
        }
    }) { pad ->
        Column(Modifier.padding(pad).fillMaxSize().verticalScroll(rememberScrollState())) {
            @Composable fun row(code: String?, title: String, line: String, info: LanguageInfo? = null) {
                val chosen = picked == code || (code != null && picked != null && picked.equals(code, true))
                ListItem(
                    headlineContent = { Text(title) },
                    supportingContent = { Text(line) },
                    leadingContent = { RadioButton(selected = chosen, onClick = null) },
                    trailingContent = info?.takeIf { it.imported }?.let { lang ->
                        { TipButton(Icons.Outlined.DeleteForever, t("languages.remove.tip", "language" to lang.name), t("languages.remove.tip", "language" to lang.name)) { remove = lang } }
                    },
                    modifier = Modifier.testTag("language:${code ?: "system"}")
                        .selectable(selected = chosen, role = Role.RadioButton) { pick(code) },
                )
            }
            val phone = languageChoose(dataDir, null, systemTags())
            row(null, t("languages.followPhone"), t("languages.followPhone.line", "language" to
                nameInPage(phone, all.firstOrNull { it.code == phone }?.name ?: phone)))
            for (lang in all) {
                val line = when {
                    !lang.imported -> t("languages.builtIn")
                    lang.translated == lang.total -> t("languages.imported.all")
                    else -> t("languages.imported.some", "count" to lang.translated, "total" to lang.total)
                }
                row(lang.code, lang.name, line, lang)
            }
            Text(t("languages.howTo"), Modifier.padding(16.dp), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    languageMessage?.let { text ->
        TopAlertDialog(
            onDismissRequest = { languageMessage = null },
            confirmButton = { Button(onClick = { languageMessage = null }) { Text(t("common.ok")) } },
            title = { Text(t("languages.title")) },
            text = { Text(text) },
        )
    }
    remove?.let { lang ->
        TopAlertDialog(
            onDismissRequest = { remove = null },
            dismissButton = { TextButton(onClick = { remove = null }) { Text(t("common.cancel")) } },
            confirmButton = {
                Button(onClick = {
                    remove = null
                    languageMessage = try {
                        languageRemove(dataDir, lang.code)
                        null
                    } catch (e: CoreException) {
                        e.text()
                    }
                    // The language in use removed: follow the phone again, so a choice stays shown.
                    if (Words.pickedCode.equals(lang.code, true)) Words.pick(ctx, dataDir, null) else Words.use(ctx, dataDir)
                    ui.model.refresh()
                    version++
                }) { Text(t("common.remove")) }
            },
            title = { Text(t("languages.remove.title", "language" to lang.name)) },
            text = { Text(t("languages.remove.body")) },
        )
    }
}

private fun systemTags(): List<String> =
    android.os.LocaleList.getDefault().let { list -> (0 until list.size()).map { list[it].toLanguageTag() } }
