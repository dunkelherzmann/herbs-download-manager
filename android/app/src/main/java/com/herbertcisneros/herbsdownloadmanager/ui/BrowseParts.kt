package com.herbertcisneros.herbsdownloadmanager.ui

import com.herbertcisneros.herbsdownloadmanager.t

import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.contentType

import androidx.compose.material.icons.outlined.ArrowDropDown

import androidx.compose.foundation.border

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Article
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.KeyboardArrowUp
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Remove
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.PlainTooltip
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.material.icons.outlined.Translate
import androidx.compose.material.icons.outlined.Visibility
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.fromHtml
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.herbertcisneros.herbsdownloadmanager.browser.AppLink
import com.herbertcisneros.herbsdownloadmanager.browser.BrowserSettings
import com.herbertcisneros.herbsdownloadmanager.browser.Page
import com.herbertcisneros.herbsdownloadmanager.browser.PagePrompt
import com.herbertcisneros.herbsdownloadmanager.browser.Translation
import com.herbertcisneros.herbsdownloadmanager.browser.showOriginal
import com.herbertcisneros.herbsdownloadmanager.browser.translate
import org.mozilla.geckoview.Autocomplete
import org.mozilla.geckoview.GeckoSession
import org.mozilla.geckoview.GeckoSession.PromptDelegate
import org.mozilla.geckoview.TranslationsController

/** Find in Page [67]: the field with "n of m" inside its end, ▲ ▼ ✕, in place of the address field. */
@Composable
fun FindBar(page: Page) {
    var text by remember { mutableStateOf("") }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    val r = page.findResult
    val none = text.isNotEmpty() && r != null && !r.found
    Row(Modifier.fillMaxWidth().padding(start = 8.dp, end = 4.dp, top = 4.dp).height(40.dp).testTag("find-bar"), verticalAlignment = Alignment.CenterVertically) {
        Row(
            // White (the darkest in dark) with a blue outline, as the address field while editing (find-reader.svg).
            Modifier.weight(1f).height(40.dp).background(MaterialTheme.colorScheme.surfaceContainerLowest, RoundedCornerShape(20.dp))
                .border(1.5.dp, MaterialTheme.colorScheme.primary, RoundedCornerShape(20.dp)).padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Icons.Outlined.Search, contentDescription = null, modifier = Modifier.padding(end = 8.dp).size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
            BasicTextField(
                text, { text = it; page.find(it) }, singleLine = true,
                textStyle = MaterialTheme.typography.bodyMedium.copy(color = MaterialTheme.colorScheme.onSurface, fontSize = 14.sp),
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { page.find(text) }),
                modifier = Modifier.weight(1f).focusRequester(focus).testTag("find"),
                decorationBox = { inner ->
                    Box(contentAlignment = Alignment.CenterStart) {
                        if (text.isEmpty()) Text(t("browse.find.placeholder"), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        inner()
                    }
                },
            )
            if (text.isNotEmpty() && r != null) {
                Text(if (r.found) t("browse.find.count", "current" to r.current, "total" to r.total) else t("browse.find.count", "current" to 0, "total" to 0), fontSize = 13.sp, modifier = Modifier.testTag("find-count"),
                     color = if (none) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        TipButton(Icons.Outlined.KeyboardArrowUp, t("browse.find.previous.label"), t("browse.find.previous.tip"), enabled = text.isNotEmpty() && !none) { page.find(text, backwards = true) }
        TipButton(Icons.Outlined.KeyboardArrowDown, t("browse.find.next.label"), t("browse.find.next.tip"), enabled = text.isNotEmpty() && !none) { page.find(text) }
        TipButton(Icons.Outlined.Close, t("browse.find.close"), t("browse.find.close")) { page.closeFind() }
    }
}

/** Reader View's text settings, kept for every reader page [70]. */
private class ReaderLook(ctx: Context) {
    private val prefs = ctx.getSharedPreferences("hdm", Context.MODE_PRIVATE)
    var serif by mutableStateOf(prefs.getBoolean("readerSerif", false))
    var size by mutableIntStateOf(prefs.getInt("readerSize", 100))
    var colors by mutableStateOf(prefs.getString("readerColors", "Light") ?: "Light")
    fun save() = prefs.edit().putBoolean("readerSerif", serif).putInt("readerSize", size).putString("readerColors", colors).apply()
}

/** Reader View [70]: the page's article alone (title, site · minutes to read, text) in its chosen font, size and colours. */
@Composable
fun ReaderView(page: Page, look: Boolean, onLookDone: () -> Unit) {
    val article = page.reader ?: return
    val ctx = LocalContext.current
    val settings = remember { ReaderLook(ctx) }
    val (bg, fg) = readerColors(settings.colors, androidx.compose.foundation.isSystemInDarkTheme())
    val family = if (settings.serif) FontFamily.Serif else FontFamily.SansSerif
    val body = remember(article.html) { AnnotatedString.fromHtml(readableHtml(article.html)) }
    Column(Modifier.fillMaxSize().background(bg).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 16.dp).testTag("reader")) {
        Text(article.title, color = fg, fontFamily = family, fontSize = (24 * settings.size / 100).sp, fontWeight = FontWeight.Bold, lineHeight = (30 * settings.size / 100).sp)
        Text(t("browse.reader.byline", "site" to article.site, "minutes" to article.minutes), color = fg.copy(alpha = 0.7f), fontFamily = family, fontSize = 13.sp,
             modifier = Modifier.padding(top = 6.dp, bottom = 16.dp))
        Text(body, color = fg, fontFamily = family, fontSize = (17 * settings.size / 100).sp, lineHeight = (26 * settings.size / 100).sp)
    }
    if (look) ReaderLookSheet(settings, onLookDone)
}

/** A reader page's background and text: Light follows the app's theme (dark in dark mode, find-reader-dark.svg). */
private fun readerColors(colors: String, dark: Boolean): Pair<Color, Color> = when {
    colors == "Sepia" -> Color(0xFFF4ECD8) to Color(0xFF5B4636)
    colors == "Dark" || dark -> Color(0xFF1C1B22) to Color(0xFFEEEEEE)
    else -> Color(0xFFFFFFFF) to Color(0xFF1C1B1F)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ReaderLookSheet(settings: ReaderLook, onDone: () -> Unit) {
    ModalBottomSheet(onDismissRequest = { settings.save(); onDone() }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.padding(horizontal = 20.dp).padding(bottom = 16.dp)) {
            Text(t("browse.reader.textTitle"), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            Text(t("browse.reader.font"), Modifier.padding(top = 16.dp, bottom = 6.dp), style = MaterialTheme.typography.labelLarge)
            Choice(listOf(t("browse.reader.sansSerif"), t("browse.reader.serif")), if (settings.serif) 1 else 0) { settings.serif = it == 1; settings.save() }
            Text(t("browse.reader.textSize"), Modifier.padding(top = 16.dp, bottom = 6.dp), style = MaterialTheme.typography.labelLarge)
            Row(verticalAlignment = Alignment.CenterVertically) {
                // − and + as round buttons at the row's ends (find-reader.png, third).
                TipButton(Icons.Outlined.Remove, t("browse.reader.smaller.label"), t("browse.reader.smaller.tip"), enabled = settings.size > 50, look = Look.Round) {
                    settings.size = (settings.size - 10).coerceAtLeast(50); settings.save()
                }
                Text("${settings.size}%", Modifier.weight(1f), textAlign = androidx.compose.ui.text.style.TextAlign.Center, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                TipButton(Icons.Outlined.Add, t("browse.reader.larger.label"), t("browse.reader.larger.tip"), enabled = settings.size < 200, look = Look.Round) {
                    settings.size = (settings.size + 10).coerceAtMost(200); settings.save()
                }
            }
            Text(t("browse.reader.colours"), Modifier.padding(top = 16.dp, bottom = 6.dp), style = MaterialTheme.typography.labelLarge)
            val colors = listOf("Light", "Sepia", "Dark") // the saved ids; the words shown come from the language file
            // Each choice filled with its own reading colours (find-reader.svg, third).
            Row(Modifier.fillMaxWidth().selectableGroup(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                val words = listOf(t("browse.reader.light"), t("browse.reader.sepia"), t("browse.reader.dark"))
                colors.forEachIndexed { i, id ->
                    val (bg, fg) = readerColors(id, false)
                    val on = settings.colors == id || (i == 0 && id !in colors)
                    Box(
                        Modifier.weight(1f).height(40.dp).background(bg, RoundedCornerShape(20.dp))
                            .border(if (on) 2.dp else 1.dp, if (on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(20.dp))
                            .selectable(on, role = Role.RadioButton) { settings.colors = id; settings.save() }.testTag("reader-colors:$id"),
                        contentAlignment = Alignment.Center,
                    ) { Text(words[i], color = fg, fontSize = 14.sp, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal) }
                }
            }
        }
    }
}

@Composable
private fun Choice(options: List<String>, chosen: Int, onChoose: (Int) -> Unit) {
    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
        options.forEachIndexed { i, o -> SegmentedButton(i == chosen, { onChoose(i) }, SegmentedButtonDefaults.itemShape(i, options.size)) { Text(o) } }
    }
}

/** The strips over the address field for Reader View and translating [65, 70, 71]. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ModeStrips(page: Page, onLook: () -> Unit) {
    if (page.reader != null) ModeStrip(Icons.AutoMirrored.Outlined.Article, t("browse.reader.strip"), Modifier.testTag("reader-strip"), tinted = !page.incognito) {
        // Aa as a pill like Close beside it (find-reader.png), its name and tooltip "Text settings".
        androidx.compose.material3.TooltipBox(positionProvider = BelowInside, tooltip = { PlainTooltip { Text(t("browse.reader.settings.tip")) } },
                                              state = androidx.compose.material3.rememberTooltipState()) {
            val label = t("browse.reader.settings.label")
            OutlinedButton(onClick = onLook, modifier = Modifier.height(26.dp).semantics { contentDescription = label }, contentPadding = PaddingValues(horizontal = 14.dp), border = stripBorder()) {
                Text("Aa", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.clearAndSetSemantics {})
            }
        }
        Spacer(Modifier.width(6.dp))
        StripButton(t("common.close")) { page.readerView(false) }
    }
    val tr = page.translation ?: return
    when (tr.state) {
        Translation.State.Working -> Column {
            // While the language downloads (translate.png, second): its name and size; Gecko reports no progress to show.
            val words = if (tr.downloadMb > 0) t("browse.translate.downloading", "language" to languageName(tr.from), "mb" to tr.downloadMb)
                        else t("browse.translate.working", "language" to languageName(tr.from))
            ModeStrip(Icons.Outlined.Translate, words, Modifier.testTag("translate-strip"), tinted = !page.incognito) {
                StripButton(t("common.cancel")) { page.showOriginal() }
            }
            LinearProgressIndicator(Modifier.fillMaxWidth())
        }
        Translation.State.Done -> ModeStrip(Icons.Outlined.Translate, t("browse.translate.done", "language" to languageName(tr.from)), Modifier.testTag("translate-strip"), tinted = !page.incognito) {
            StripButton(t("browse.translate.showOriginal")) { page.showOriginal() }
        }
        Translation.State.Failed -> ModeStrip(Icons.Outlined.Translate, t("browse.translate.failed", "reason" to (tr.error ?: t("browse.translate.noReason"))), Modifier.testTag("translate-strip"), tinted = !page.incognito) {
            StripButton(t("common.close")) { page.translation = null }
        }
    }
}

private fun languageName(code: String): String = java.util.Locale.forLanguageTag(code).getDisplayLanguage(java.util.Locale.forLanguageTag(com.herbertcisneros.herbsdownloadmanager.Words.code)).ifEmpty { code }

/**
 * Translate this page? [71]: From (the page's language, found by the engine) and To (the phone's), the note on the
 * one-time download, Not Now · Translate. A pair without English takes two languages.
 */
@Composable
fun TranslateDialog(page: Page) {
    if (!page.askTranslate) return
    var languages by remember { mutableStateOf<List<TranslationsController.Language>>(emptyList()) }
    var from by remember { mutableStateOf(page.pageLanguage ?: "") }
    var to by remember { mutableStateOf(java.util.Locale.getDefault().language) }
    var size by remember { mutableStateOf<Long?>(null) }
    LaunchedEffect(Unit) {
        TranslationsController.RuntimeTranslation.listSupportedLanguages().accept { s ->
            languages = (s?.fromLanguages.orEmpty() + s?.toLanguages.orEmpty()).distinctBy { it.code }.sortedBy { it.localizedDisplayName }
            if (from.isEmpty()) from = s?.fromLanguages?.firstOrNull { it.code != to }?.code ?: "en"
        }
    }
    LaunchedEffect(from, to) {
        size = null
        if (from.isNotEmpty() && from != to) TranslationsController.RuntimeTranslation.checkPairDownloadSize(from, to).accept({ size = it }, { size = null })
    }
    // A sheet over the page (translate.png): From and To as fields, the download's size, Translate the filled default.
    @OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
    androidx.compose.material3.ModalBottomSheet(onDismissRequest = { page.askTranslate = false }, modifier = Modifier.testTag("translate")) {
        Column(Modifier.padding(start = 20.dp, end = 20.dp, bottom = 20.dp)) {
            Text(t("browse.translate.title"), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(16.dp))
            LanguageField("From", t("browse.translate.from"), from, if (from == page.pageLanguage) t("browse.translate.pageLanguage") else null, languages) { from = it }
            Spacer(Modifier.height(12.dp))
            LanguageField("To", t("browse.translate.to"), to, if (to == java.util.Locale.getDefault().language) t("browse.translate.phoneLanguage") else null, languages) { to = it }
            val mb = size?.let { (it + 500_000) / 1_000_000 }
            Text(
                when {
                    from == to -> t("browse.translate.sameLanguage", "language" to languageName(to))
                    mb == null || mb == 0L -> t("browse.translate.onPhone")
                    else -> t("browse.translate.download", "language" to languageName(from), "mb" to mb)
                },
                Modifier.padding(top = 16.dp), fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(Modifier.fillMaxWidth().padding(top = 20.dp), horizontalArrangement = Arrangement.End) {
                TextButton(onClick = { page.askTranslate = false }) { Text(t("browse.translate.notNow")) }
                Spacer(Modifier.width(8.dp))
                Button(onClick = { page.askTranslate = false; page.translate(from, to, mb ?: 0) }, enabled = from.isNotEmpty() && from != to) { Text(t("browse.translate.go")) }
            }
        }
    }
}

/** A language as an outlined field with its label and why it's chosen ("the page's language"); a tap lists the others. */
@Composable
private fun LanguageField(tag: String, label: String, code: String, why: String?, languages: List<TranslationsController.Language>, onPick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val name = languages.firstOrNull { it.code == code }?.localizedDisplayName ?: languageName(code)
    Box {
        androidx.compose.material3.OutlinedTextField(
            value = if (why == null) name else t("browse.translate.withWhy", "name" to name, "why" to why), onValueChange = {}, readOnly = true, label = { Text(label) },
            trailingIcon = { Icon(Icons.Outlined.ArrowDropDown, null) }, singleLine = true, modifier = Modifier.fillMaxWidth().testTag(tag),
        )
        // Over the field, so a tap anywhere on it opens the list.
        Box(Modifier.matchParentSize().clickable(enabled = languages.isNotEmpty()) { open = true }.semantics { contentDescription = t("browse.translate.fieldLabel", "label" to label, "name" to name) })
        androidx.compose.material3.DropdownMenu(open, { open = false }, Modifier.heightIn(max = 360.dp)) {
            languages.forEach { l -> androidx.compose.material3.DropdownMenuItem(text = { Text(l.localizedDisplayName ?: l.code) }, onClick = { open = false; onPick(l.code) }) }
        }
    }
}


/** A field that opens a list to pick from. */

/** The page's own questions [77–80, 89]: each a dialog near the top, or Android's own picker. */
@Composable
fun PagePrompts(ui: Ui, page: Page) {
    val p = page.prompt ?: return
    val host = Uri.parse(page.url).host ?: t("browse.prompt.thisPage")
    when (val q = p.prompt) {
        is PromptDelegate.AlertPrompt -> TextBox(p, host, q.message, confirm = false, page)
        is PromptDelegate.ButtonPrompt -> TextBox(p, host, q.message, confirm = true, page)
        is PromptDelegate.TextPrompt -> TextAsk(p, host, q)
        is PromptDelegate.ChoicePrompt -> ChoiceAsk(p, q)
        // A 401 asks before the page's address moves on: the prompt's own address names the site.
        is PromptDelegate.AuthPrompt -> AuthAsk(p, q.authOptions.uri?.let { Uri.parse(it).host } ?: host, q)
        is PromptDelegate.FilePrompt -> FileAsk(p, q)
        is PromptDelegate.DateTimePrompt -> DateAsk(p, q)
        is PromptDelegate.ColorPrompt -> ColorAsk(p, q)
        else -> LaunchedEffect(p) { p.dismiss() }
    }
}

/** Alert and confirm boxes [78]: "SITE asks", the text, Don't let this page ask again (after its second box). */
@Composable
private fun TextBox(p: PagePrompt, host: String, message: String?, confirm: Boolean, page: Page) {
    var quiet by remember { mutableStateOf(false) }
    val q = p.prompt
    TopAlertDialog(
        onDismissRequest = { p.dismiss() },
        title = { Text(if (confirm) t("browse.prompt.asks", "host" to host) else t("browse.prompt.says", "host" to host)) },
        text = {
            Column {
                Text(message.orEmpty())
                if (page.dialogs >= 2) Row(Modifier.padding(top = 8.dp).clickable { quiet = !quiet }, verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(quiet, { quiet = it })
                    Text(t("browse.prompt.noMore"))
                }
            }
        },
        dismissButton = if (confirm) { { Button(onClick = { page.quiet = quiet; p.dismiss() }) { Text(t("common.cancel")) } } } else null,
        confirmButton = {
            val ok = { page.quiet = quiet; p.answer(if (q is PromptDelegate.ButtonPrompt) q.confirm(PromptDelegate.ButtonPrompt.Type.POSITIVE) else q.dismiss()) }
            if (confirm) TextButton(onClick = ok) { Text(t("common.ok")) } else Button(onClick = ok) { Text(t("common.ok")) }
        },
    )
}

@Composable
private fun TextAsk(p: PagePrompt, host: String, q: PromptDelegate.TextPrompt) {
    var text by remember { mutableStateOf(q.defaultValue.orEmpty()) }
    TopAlertDialog(
        onDismissRequest = { p.dismiss() },
        title = { Text(t("browse.prompt.asks", "host" to host)) },
        text = { Column { Text(q.message.orEmpty()); OutlinedTextField(text, { text = it }, singleLine = true, modifier = Modifier.fillMaxWidth().padding(top = 8.dp)) } },
        dismissButton = { Button(onClick = { p.dismiss() }) { Text(t("common.cancel")) } },
        confirmButton = { TextButton(onClick = { p.answer(q.confirm(text)) }) { Text(t("common.ok")) } },
    )
}

/** A drop-down list [77]: its options as a choice (checkboxes and OK when several may be picked). */
@Composable
private fun ChoiceAsk(p: PagePrompt, q: PromptDelegate.ChoicePrompt) {
    val flat = remember(q) { q.choices.flatMap { c -> if (c.items != null) listOf(c) + c.items!!.toList() else listOf(c) } }
    val multiple = q.type == PromptDelegate.ChoicePrompt.Type.MULTIPLE
    val picked = remember(q) { androidx.compose.runtime.mutableStateListOf<String>().apply { addAll(flat.filter { it.selected }.map { it.id }) } }
    TopAlertDialog(
        onDismissRequest = { p.dismiss() },
        // A <select> comes with no label from Gecko: the page's own label for it (prompts.svg's "Version"), asked of
        // the page, or a plain "Choose" when it has none.
        title = { Text(q.title?.takeIf { it.isNotEmpty() } ?: p.label ?: t("browse.prompt.choose")) },
        // It ends at Cancel's row (prompts.svg).
        bottom = 16.dp,
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()).testTag("choices")) {
                for (c in flat) {
                    if (c.separator) { HorizontalDivider(); continue }
                    if (c.items != null) { Text(c.label, fontWeight = FontWeight.Bold, modifier = Modifier.padding(vertical = 6.dp)); continue }
                    Row(
                        Modifier.fillMaxWidth().selectable(c.id in picked, enabled = !c.disabled, role = Role.RadioButton) {
                            if (multiple) { if (c.id in picked) picked.remove(c.id) else picked.add(c.id) } else p.answer(q.confirm(c))
                        }.heightIn(min = 48.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        // Rows of a list's height, in the dialog's main text colour (prompts.svg).
                        if (multiple) Checkbox(c.id in picked, null) else RadioButton(c.id in picked, null)
                        Text(c.label, Modifier.padding(start = 8.dp), color = MaterialTheme.colorScheme.onSurface)
                    }
                }
            }
        },
        dismissButton = { TextButton(onClick = { p.dismiss() }) { Text(t("common.cancel")) } },
        confirmButton = { if (multiple) Button(onClick = { p.answer(q.confirm(flat.filter { it.id in picked }.toTypedArray())) }) { Text(t("common.ok")) } },
    )
}

/**
 * A site's sign-in box [79]: Sign in to SITE, Username, Password (with the eye), Cancel · Sign In. The app keeps
 * nothing: the phone's password manager fills and saves the fields (bugs.md 2026-12-08).
 */
@Composable
private fun AuthAsk(p: PagePrompt, host: String, q: PromptDelegate.AuthPrompt) {
    var user by remember { mutableStateOf(q.authOptions.username.orEmpty()) }
    var pass by remember { mutableStateOf(q.authOptions.password.orEmpty()) }
    // Sign in tells the phone's password manager the login was sent (it then offers to save it), Cancel that it wasn't:
    // Compose's fields leave both to the app.
    val autofill = androidx.compose.ui.platform.LocalAutofillManager.current
    TopAlertDialog(
        onDismissRequest = { autofill?.cancel(); p.dismiss() },
        title = { Text(t("browse.prompt.signInTo", "host" to host)) },
        text = {
            Column {
                // In plain words (prompts.png); Gecko's own message repeats the address in technical terms.
                Text(t("browse.prompt.siteAsks"), Modifier.padding(bottom = 8.dp))
                UserNameField(user, { user = it }, Modifier.testTag("auth-user"))
                PasswordField(pass, { pass = it }, t("browse.prompt.password"), Modifier.padding(top = 8.dp).testTag("auth-password"))
            }
        },
        dismissButton = { TextButton(onClick = { autofill?.cancel(); p.dismiss() }) { Text(t("common.cancel")) } },
        confirmButton = {
            Button(onClick = { autofill?.commit(); p.answer(q.confirm(user, pass)) }, enabled = user.isNotEmpty()) { Text(t("browse.prompt.signIn")) }
        },
    )
}

/** A field's label on one line, smaller rather than broken inside a word ("Contraseña" at the largest text on a narrow phone). */
@Composable
private fun FieldLabel(text: String) {
    val size = androidx.compose.material3.LocalTextStyle.current.fontSize
    Text(text, maxLines = 1, autoSize = androidx.compose.foundation.text.TextAutoSize.StepBased(
        minFontSize = 10.sp, maxFontSize = size, stepSize = 0.5.sp))
}

/** A user name field the phone's password manager fills (Android's autofill). */
@Composable
fun UserNameField(value: String, onValue: (String) -> Unit, modifier: Modifier = Modifier, isError: Boolean = false) =
    OutlinedTextField(value, onValue, label = { FieldLabel(t("browse.prompt.userName")) }, singleLine = true, isError = isError,
        modifier = modifier.fillMaxWidth().semantics { contentType = androidx.compose.ui.autofill.ContentType.Username })

/**
 * A password field with the eye that shows what's typed, which the phone's password manager fills; with [login] false
 * (an archive's password, no login) password managers are neither asked to fill it nor offered to save it.
 */
@Composable
fun PasswordField(value: String, onValue: (String) -> Unit, label: String, modifier: Modifier = Modifier, error: String? = null, login: Boolean = true) {
    var shown by remember { mutableStateOf(false) }
    OutlinedTextField(
        value, onValue, label = { FieldLabel(label) }, singleLine = true,
        isError = error != null, supportingText = error?.let { { Text(it) } },
        modifier = modifier.fillMaxWidth().then(if (login) Modifier.semantics { contentType = androidx.compose.ui.autofill.ContentType.Password } else Modifier),
        visualTransformation = if (shown) VisualTransformation.None else PasswordVisualTransformation(),
        trailingIcon = {
            TipButton(if (shown) Icons.Outlined.VisibilityOff else Icons.Outlined.Visibility, t("browse.prompt.showPassword.label"), t("browse.prompt.showPassword.tip")) { shown = !shown }
        },
    )
}

/** Choose file [80]: Android's own picker; the page gets only the picked files. */
@Composable
private fun FileAsk(p: PagePrompt, q: PromptDelegate.FilePrompt) {
    val ctx = LocalContext.current
    val many = q.type == PromptDelegate.FilePrompt.Type.MULTIPLE
    val one = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri -> if (uri == null) p.dismiss() else p.answer(q.confirm(ctx, uri)) }
    val several = rememberLauncherForActivityResult(ActivityResultContracts.GetMultipleContents()) { uris ->
        if (uris.isEmpty()) p.dismiss() else p.answer(q.confirm(ctx, uris.toTypedArray()))
    }
    LaunchedEffect(p) {
        val type = q.mimeTypes?.singleOrNull()?.takeIf { it.contains('/') } ?: "*/*"
        runCatching { if (many) several.launch(type) else one.launch(type) }.onFailure { p.dismiss() }
    }
}

/** Dates and times use Android's own pickers [77]. */
@Composable
private fun DateAsk(p: PagePrompt, q: PromptDelegate.DateTimePrompt) {
    val ctx = LocalContext.current
    LaunchedEffect(p) {
        val now = java.util.Calendar.getInstance()
        when (q.type) {
            PromptDelegate.DateTimePrompt.Type.TIME -> android.app.TimePickerDialog(ctx, { _, h, m -> p.answer(q.confirm("%02d:%02d".format(h, m))) },
                now.get(java.util.Calendar.HOUR_OF_DAY), now.get(java.util.Calendar.MINUTE), true).apply { setOnCancelListener { p.dismiss() } }.show()
            else -> android.app.DatePickerDialog(ctx, { _, y, mo, d ->
                val date = "%04d-%02d-%02d".format(y, mo + 1, d)
                p.answer(q.confirm(when (q.type) {
                    PromptDelegate.DateTimePrompt.Type.MONTH -> date.take(7)
                    PromptDelegate.DateTimePrompt.Type.DATETIME_LOCAL -> date + "T%02d:%02d".format(now.get(java.util.Calendar.HOUR_OF_DAY), now.get(java.util.Calendar.MINUTE))
                    else -> date
                }))
            }, now.get(java.util.Calendar.YEAR), now.get(java.util.Calendar.MONTH), now.get(java.util.Calendar.DAY_OF_MONTH)).apply { setOnCancelListener { p.dismiss() } }.show()
        }
    }
}

/** A colour: a few to pick from (Android has no colour picker of its own). */
@Composable
private fun ColorAsk(p: PagePrompt, q: PromptDelegate.ColorPrompt) {
    val colors = (q.predefinedValues?.toList().orEmpty() + listOf("#000000", "#ffffff", "#e53935", "#fb8c00", "#fdd835", "#43a047", "#1e88e5", "#8e24aa")).distinct()
    TopAlertDialog(
        onDismissRequest = { p.dismiss() },
        title = { Text(t("browse.prompt.colour")) },
        text = {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceEvenly) {
                for (c in colors.take(8)) Box(Modifier.size(32.dp).background(Color(android.graphics.Color.parseColor(c)), CircleShape)
                    .clickable { p.answer(q.confirm(c)) })
            }
        },
        confirmButton = { TextButton(onClick = { p.dismiss() }) { Text(t("common.cancel")) } },
    )
}

/**
 * Long press on a link or a picture [73, 74]: a sheet whose head names what was pressed, then its items. On an incognito
 * tab, Open in New Tab isn't there (Open in Incognito Tab is the way).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LongPressSheet(ui: Ui, page: Page) {
    val e = page.contextMenu ?: return
    val ctx = LocalContext.current
    val close = { page.contextMenu = null }
    val picture = e.type == GeckoSession.ContentDelegate.ContextElement.TYPE_IMAGE && e.srcUri != null
    ModalBottomSheet(onDismissRequest = close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true), modifier = Modifier.testTag("long-press")) {
        Column(Modifier.padding(bottom = 8.dp)) {
            Column(Modifier.padding(horizontal = 20.dp, vertical = 4.dp)) {
                val head = if (picture) (e.altText ?: e.title ?: Uri.parse(e.srcUri).lastPathSegment) else (e.linkText ?: e.title)
                head?.takeIf { it.isNotBlank() }?.let { Text(it, fontWeight = FontWeight.Bold, maxLines = 2, overflow = TextOverflow.Ellipsis) }
                Text((if (picture) e.srcUri else e.linkUri).orEmpty(), fontSize = 12.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            HorizontalDivider(Modifier.padding(vertical = 4.dp))
            // The tag keeps the English name, whatever language is shown.
            @Composable fun item(tag: String, text: String, action: () -> Unit) =
                Text(text, Modifier.fillMaxWidth().clickable { close(); action() }.padding(horizontal = 20.dp, vertical = 12.dp).testTag("menu:$tag"), fontSize = 15.sp)
            fun download(url: String) {
                ui.newDownload = NewRequest(url, referer = page.url.substringBefore('#').ifEmpty { null }, userAgent = page.userAgent, from = Uri.parse(page.url).host)
            }
            if (picture) {
                val src = e.srcUri!!
                if (!page.incognito) item("Open in New Tab", t("browse.longPress.openNewTab")) { ui.openPage(src, newTab = true, behind = true) }
                item("Download with Herb's DM", t("browse.longPress.download")) { download(src) }
                item("Copy Picture", t("browse.longPress.copyPicture")) { copyPicture(ctx, ui, src) }
                item("Copy Picture Address", t("browse.longPress.copyPictureAddress")) { copy(ctx, src); ui.model.showNote(t("browse.longPress.pictureAddressCopied")) }
                item("Share Picture", t("browse.longPress.sharePicture")) { shareText(ctx, src) }
            }
            e.linkUri?.let { link ->
                if (picture) HorizontalDivider(Modifier.padding(vertical = 4.dp))
                if (!page.incognito) item("Open in New Tab", t("browse.longPress.openNewTab")) { ui.openPage(link, newTab = true, behind = true) }
                item("Open in Incognito Tab", t("browse.longPress.openIncognito")) { ui.openPage(link, newTab = true, incognito = true, behind = true) }
                item("Download with Herb's DM", t("browse.longPress.download")) { download(link) }
                item("Copy Link", t("common.copyLink")) { copy(ctx, link); ui.model.showNote(t("browse.longPress.linkCopied")) }
                e.linkText?.takeIf { it.isNotBlank() }?.let { lt -> item("Copy Link Text", t("browse.longPress.copyLinkText")) { copy(ctx, lt); ui.model.showNote(t("browse.longPress.linkTextCopied")) } }
                item("Share Link", t("browse.longPress.shareLink")) { shareText(ctx, link) }
            }
        }
    }
}

private fun copy(ctx: Context, text: String) =
    ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Link", text))

private fun shareText(ctx: Context, text: String) {
    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
    ctx.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}

/** Copy Picture: the picture itself on the clipboard, through a file of the app's cache shared with Android. */
private fun copyPicture(ctx: Context, ui: Ui, src: String) {
    Thread {
        val ok = runCatching {
            val dir = java.io.File(ctx.cacheDir, "copied").apply { mkdirs() }
            val file = java.io.File(dir, "picture")
            java.net.URL(src).openStream().use { input -> file.outputStream().use { input.copyTo(it) } }
            val uri = androidx.core.content.FileProvider.getUriForFile(ctx, ctx.packageName + ".files", file)
            ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newUri(ctx.contentResolver, "Picture", uri))
        }.isSuccess
        android.os.Handler(android.os.Looper.getMainLooper()).post { ui.model.showNote(if (ok) t("browse.longPress.pictureCopied") else t("browse.longPress.pictureNotCopied")) }
    }.start()
}

/** A link to another app [82]: "Open in APP?", Open · Cancel (the default); no "always". */
@Composable
fun AppLinkAsk(ui: Ui, page: Page) {
    val link = page.appLink ?: return
    val ctx = LocalContext.current
    TopAlertDialog(
        onDismissRequest = { page.appLink = null },
        title = { Text(if (link.app != null) t("browse.appLink.openIn", "app" to link.app) else t("browse.appLink.openInAnother")) },
        text = { Text(t("browse.appLink.text")) },
        dismissButton = { TextButton(onClick = {
            page.appLink = null
            if (!link.open(ctx)) {
                val fallback = AppLink.fallback(link.uri)
                if (fallback != null) page.go(fallback) else ui.model.showNote(t("browse.appLink.noApp"))
            }
        }) { Text(t("common.open")) } },
        confirmButton = { Button(onClick = { page.appLink = null }) { Text(t("common.cancel")) } },
    )
}

/** A site asks for a permission [91]: Remember for this site (on), Allow · Don't Allow (the default). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PermissionSheet(page: Page) {
    val ask = page.permission ?: return
    var remember by remember(ask) { mutableStateOf(true) }
    ModalBottomSheet(onDismissRequest = { ask.answer(false, false) }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.padding(horizontal = 20.dp).padding(bottom = 16.dp).testTag("permission")) {
            Text(t("browse.permission.title", "host" to ask.host, "words" to ask.words), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            if (!page.incognito) Row(Modifier.fillMaxWidth().padding(top = 12.dp).clickable { remember = !remember }, verticalAlignment = Alignment.CenterVertically) {
                Text(t("browse.permission.remember"), Modifier.weight(1f))
                Switch(remember, { remember = it })
            }
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton(onClick = { ask.answer(true, remember) }) { Text(t("browse.permission.allow")) }
                Button(onClick = { ask.answer(false, remember) }) { Text(t("browse.permission.deny")) }
            }
        }
    }
}

/** HTTPS-Only Mode's page [93]: Secure site not available, Go Back (the default) and Continue to HTTP Site. */
@Composable
fun NoSecurePage(page: Page) {
    val url = page.noSecure ?: return
    val host = Uri.parse(url).host.orEmpty()
    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface).padding(32.dp).testTag("no-secure"), horizontalAlignment = Alignment.CenterHorizontally) {
        Icon(Icons.Outlined.Lock, contentDescription = null, modifier = Modifier.size(48.dp).padding(top = 8.dp))
        Text(t("browse.noSecure.title"), Modifier.padding(top = 16.dp), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
        Text(t("browse.noSecure.text", "host" to host), Modifier.padding(top = 12.dp))
        Text(t("browse.noSecure.warning"), Modifier.padding(top = 8.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
        Button(onClick = { page.noSecure = null; if (page.canBack) page.session.goBack() }, Modifier.padding(top = 24.dp)) { Text(t("browse.noSecure.back")) }
        TextButton(onClick = { page.continueInsecure() }) { Text(t("browse.noSecure.continue")) }
    }
}

/**
 * The new tab page [83]: Favorites (the first four) and Most visited (four from History) as tiles with their names.
 */
@Composable
fun NewTabPage(ui: Ui, page: Page) {
    val places = ui.model.places
    val favorites by places.favorites.collectAsState()
    val history by places.history.collectAsState()
    val most = remember(history) {
        history.groupBy { Uri.parse(it.url).host }.entries.sortedByDescending { it.value.size }.mapNotNull { it.value.firstOrNull() }.take(4)
    }
    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface).padding(horizontal = 16.dp, vertical = 24.dp).testTag("new-tab")) {
        if (favorites.isNotEmpty()) {
            Text(t("browse.newTab.favorites"), style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
            TileRow(favorites.take(4).map { it.name.ifEmpty { it.url } to it.url }, Icons.Outlined.StarOutline) { page.go(it) }
        }
        if (most.isNotEmpty()) {
            Text(t("browse.newTab.mostVisited"), Modifier.padding(top = 16.dp), style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
            TileRow(most.map { (Uri.parse(it.url).host?.removePrefix("www.") ?: it.url) to it.url }, Icons.Outlined.History) { page.go(it) }
        }
    }
}

@Composable
private fun TileRow(tiles: List<Pair<String, String>>, icon: ImageVector, onOpen: (String) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(top = 8.dp)) {
        for ((name, url) in tiles) Column(
            Modifier.weight(1f).clickable { onOpen(url) }.padding(4.dp).testTag("tile:$name"),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(Modifier.size(48.dp).background(MaterialTheme.colorScheme.surfaceContainerHighest, RoundedCornerShape(14.dp)), contentAlignment = Alignment.Center) {
                // The first letter of the name under it (new-tab.svg), as Favorites and History show it.
                Text(name.removePrefix("www.").take(1).uppercase(), fontWeight = FontWeight.Bold, fontSize = 18.sp)
            }
            // Up to two lines, so a favorite's name shows whole (new-tab.svg).
            Text(name, Modifier.padding(top = 4.dp), fontSize = 11.5.sp, lineHeight = 14.sp, maxLines = 2, overflow = TextOverflow.Ellipsis,
                 textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        }
        repeat(4 - tiles.size) { Spacer(Modifier.weight(1f)) }
    }
}

/**
 * Suggestions while typing [84], nearest the field first (new-tab.svg, second): the search ("TEXT" over "Search with
 * Google"), then Favorites, then History pages holding the text, each with its site and kind under its title.
 */
@Composable
fun Suggestions(ui: Ui, text: String, onPick: (String) -> Unit) {
    if (text.isBlank()) return
    val ctx = LocalContext.current
    val places = ui.model.places
    val favorites by places.favorites.collectAsState()
    val history by places.history.collectAsState()
    fun site(url: String) = (Uri.parse(url).host ?: url.substringAfter("://")).removePrefix("www.")
    val fav = favorites.filter { it.name.contains(text, true) || it.url.contains(text, true) }.take(3)
        .map { Suggestion(Icons.Outlined.StarOutline, it.name.ifEmpty { it.url }, t("browse.suggest.kind", "site" to site(it.url), "kind" to t("browse.suggest.favorite")), it.url) }
    val hist = history.filter { (it.title.contains(text, true) || it.url.contains(text, true)) && fav.none { f -> f.url == it.url } }
        .distinctBy { it.url }.take(4)
        .map { Suggestion(Icons.Outlined.History, it.title.ifEmpty { it.url }, t("browse.suggest.kind", "site" to site(it.url), "kind" to t("browse.suggest.history")), it.url) }
    val search = Suggestion(Icons.Outlined.Search, text, t("browse.suggest.searchWith", "engine" to BrowserSettings.engine(ctx)), text)
    // Drawn top down, so the nearest (the search) comes last, just above the field.
    Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surface).testTag("suggestions")) {
        for (s in (listOf(search) + fav + hist).asReversed()) Row(
            Modifier.fillMaxWidth().clickable { onPick(s.url) }.padding(horizontal = 16.dp, vertical = 8.dp).testTag("suggestion:${s.url}"),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(s.icon, null, Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
            Column(Modifier.padding(start = 16.dp)) {
                Text(s.title, maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 15.sp)
                Text(s.second, maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 12.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}


private class Suggestion(val icon: ImageVector, val title: String, val second: String, val url: String)

/**
 * An article's HTML as Reader View's text shows it: pictures and embedded media left out (the text view would draw
 * each as an object box) with their captions, a table's cells kept apart and its rows on lines of their own.
 */
fun readableHtml(html: String): String = html
    .replace(Regex("(?is)<(svg|picture|video|audio|iframe|object|math|figcaption)\\b.*?</\\1>"), "")
    .replace(Regex("(?i)<(img|source|embed)\\b[^>]*>"), "")
    .replace(Regex("(?i)</t[dh]>")) { " " + it.value }
    .replace(Regex("(?i)</tr>"), "<br></tr>")
