package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription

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
import androidx.compose.material.icons.outlined.TextFields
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
            Modifier.weight(1f).height(40.dp).background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(20.dp))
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
                        if (text.isEmpty()) Text("Find in page", fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        inner()
                    }
                },
            )
            if (text.isNotEmpty() && r != null) {
                Text(if (r.found) "${r.current} of ${r.total}" else "0 of 0", fontSize = 13.sp, modifier = Modifier.testTag("find-count"),
                     color = if (none) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        TipButton(Icons.Outlined.KeyboardArrowUp, "Previous result", "Previous Result: the one before on the page", enabled = text.isNotEmpty() && !none) { page.find(text, backwards = true) }
        TipButton(Icons.Outlined.KeyboardArrowDown, "Next result", "Next Result: the one after on the page", enabled = text.isNotEmpty() && !none) { page.find(text) }
        TipButton(Icons.Outlined.Close, "Close Find", "Close Find") { page.closeFind() }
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
    val (bg, fg) = when (settings.colors) {
        "Sepia" -> Color(0xFFF4ECD8) to Color(0xFF5B4636)
        "Dark" -> Color(0xFF1C1B1F) to Color(0xFFE6E1E5)
        else -> Color(0xFFFFFFFF) to Color(0xFF1C1B1F)
    }
    val family = if (settings.serif) FontFamily.Serif else FontFamily.SansSerif
    val body = remember(article.html) { AnnotatedString.fromHtml(readableHtml(article.html)) }
    Column(Modifier.fillMaxSize().background(bg).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 16.dp).testTag("reader")) {
        Text(article.title, color = fg, fontFamily = family, fontSize = (24 * settings.size / 100).sp, fontWeight = FontWeight.Bold, lineHeight = (30 * settings.size / 100).sp)
        Text("${article.site} · ${article.minutes} min to read", color = fg.copy(alpha = 0.7f), fontFamily = family, fontSize = 13.sp,
             modifier = Modifier.padding(top = 6.dp, bottom = 16.dp))
        Text(body, color = fg, fontFamily = family, fontSize = (17 * settings.size / 100).sp, lineHeight = (26 * settings.size / 100).sp)
    }
    if (look) ReaderLookSheet(settings, onLookDone)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ReaderLookSheet(settings: ReaderLook, onDone: () -> Unit) {
    ModalBottomSheet(onDismissRequest = { settings.save(); onDone() }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.padding(horizontal = 20.dp).padding(bottom = 16.dp)) {
            Text("Reader View text", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            Text("Font", Modifier.padding(top = 16.dp, bottom = 6.dp), style = MaterialTheme.typography.labelLarge)
            Choice(listOf("Sans serif", "Serif"), if (settings.serif) 1 else 0) { settings.serif = it == 1; settings.save() }
            Text("Text size", Modifier.padding(top = 16.dp, bottom = 6.dp), style = MaterialTheme.typography.labelLarge)
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = { settings.size = (settings.size - 10).coerceAtLeast(50); settings.save() }) { Text("−", fontSize = 20.sp) }
                Text("${settings.size}%", Modifier.weight(1f), textAlign = androidx.compose.ui.text.style.TextAlign.Center)
                TextButton(onClick = { settings.size = (settings.size + 10).coerceAtMost(200); settings.save() }) { Text("+", fontSize = 20.sp) }
            }
            Text("Colours", Modifier.padding(top = 16.dp, bottom = 6.dp), style = MaterialTheme.typography.labelLarge)
            val colors = listOf("Light", "Sepia", "Dark")
            Choice(colors, colors.indexOf(settings.colors).coerceAtLeast(0)) { settings.colors = colors[it]; settings.save() }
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
@Composable
fun ModeStrips(page: Page, onLook: () -> Unit) {
    if (page.reader != null) ModeStrip(Icons.AutoMirrored.Outlined.Article, "Reader View", Modifier.testTag("reader-strip")) {
        TipButton(Icons.Outlined.TextFields, "Text settings", "Reader View text: font, size and colours", modifier = Modifier.size(36.dp), onClick = onLook)
        StripButton("Close") { page.readerView(false) }
    }
    val t = page.translation ?: return
    when (t.state) {
        Translation.State.Working -> Column {
            ModeStrip(Icons.Outlined.Translate, "Translating from ${languageName(t.from)}…", Modifier.testTag("translate-strip")) {
                StripButton("Cancel") { page.showOriginal() }
            }
            LinearProgressIndicator(Modifier.fillMaxWidth())
        }
        Translation.State.Done -> ModeStrip(Icons.Outlined.Translate, "Translated from ${languageName(t.from)}", Modifier.testTag("translate-strip")) {
            StripButton("Show Original") { page.showOriginal() }
        }
        Translation.State.Failed -> ModeStrip(Icons.Outlined.Translate, "Couldn't translate: ${t.error ?: "no reason given"}", Modifier.testTag("translate-strip")) {
            StripButton("Close") { page.translation = null }
        }
    }
}

private fun languageName(code: String): String = java.util.Locale.forLanguageTag(code).getDisplayLanguage(java.util.Locale.getDefault()).ifEmpty { code }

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
            Text("Translate this page?", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(16.dp))
            LanguageField("From", from, if (from == page.pageLanguage) "the page's language" else null, languages) { from = it }
            Spacer(Modifier.height(12.dp))
            LanguageField("To", to, if (to == java.util.Locale.getDefault().language) "the phone's language" else null, languages) { to = it }
            val mb = size?.let { (it + 500_000) / 1_000_000 }
            Text(
                when {
                    from == to -> "The page is already in ${languageName(to)}: choose another language to translate into."
                    mb == null || mb == 0L -> "Translating happens on the phone; a language not on it yet is downloaded once from Mozilla (free, no account)."
                    else -> "${languageName(from)} needs a one-time download of about $mb MB from Mozilla (free, no account); after that it translates on the phone."
                },
                Modifier.padding(top = 16.dp), fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(Modifier.fillMaxWidth().padding(top = 20.dp), horizontalArrangement = Arrangement.End) {
                TextButton(onClick = { page.askTranslate = false }) { Text("Not Now") }
                Spacer(Modifier.width(8.dp))
                Button(onClick = { page.askTranslate = false; page.translate(from, to) }, enabled = from.isNotEmpty() && from != to) { Text("Translate") }
            }
        }
    }
}

/** A language as an outlined field with its label and why it's chosen ("the page's language"); a tap lists the others. */
@Composable
private fun LanguageField(label: String, code: String, why: String?, languages: List<TranslationsController.Language>, onPick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val name = languages.firstOrNull { it.code == code }?.localizedDisplayName ?: languageName(code)
    Box {
        androidx.compose.material3.OutlinedTextField(
            value = if (why == null) name else "$name ($why)", onValueChange = {}, readOnly = true, label = { Text(label) },
            trailingIcon = { Icon(Icons.Outlined.ArrowDropDown, null) }, singleLine = true, modifier = Modifier.fillMaxWidth().testTag(label),
        )
        // Over the field, so a tap anywhere on it opens the list.
        Box(Modifier.matchParentSize().clickable(enabled = languages.isNotEmpty()) { open = true }.semantics { contentDescription = "$label: $name" })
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
    val host = Uri.parse(page.url).host ?: "This page"
    when (val q = p.prompt) {
        is PromptDelegate.AlertPrompt -> TextBox(p, host, q.message, confirm = false, page)
        is PromptDelegate.ButtonPrompt -> TextBox(p, host, q.message, confirm = true, page)
        is PromptDelegate.TextPrompt -> TextAsk(p, host, q)
        is PromptDelegate.ChoicePrompt -> ChoiceAsk(p, q)
        is PromptDelegate.AuthPrompt -> AuthAsk(ui, p, host, q, page.incognito)
        is PromptDelegate.FilePrompt -> FileAsk(p, q)
        is PromptDelegate.DateTimePrompt -> DateAsk(p, q)
        is PromptDelegate.ColorPrompt -> ColorAsk(p, q)
        is PromptDelegate.AutocompleteRequest<*> -> {
            val first = q.options.firstOrNull()
            when (first) {
                is Autocomplete.LoginSaveOption -> SavePasswordAsk(ui, p, host, first)
                is Autocomplete.LoginSelectOption -> LoginPick(p, q)
                else -> LaunchedEffect(p) { p.dismiss() }
            }
        }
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
        title = { Text(if (confirm) "$host asks" else "$host says") },
        text = {
            Column {
                Text(message.orEmpty())
                if (page.dialogs >= 2) Row(Modifier.padding(top = 8.dp).clickable { quiet = !quiet }, verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(quiet, { quiet = it })
                    Text("Don't let this page ask again")
                }
            }
        },
        dismissButton = if (confirm) { { Button(onClick = { page.quiet = quiet; p.dismiss() }) { Text("Cancel") } } } else null,
        confirmButton = {
            val ok = { page.quiet = quiet; p.answer(if (q is PromptDelegate.ButtonPrompt) q.confirm(PromptDelegate.ButtonPrompt.Type.POSITIVE) else q.dismiss()) }
            if (confirm) TextButton(onClick = ok) { Text("OK") } else Button(onClick = ok) { Text("OK") }
        },
    )
}

@Composable
private fun TextAsk(p: PagePrompt, host: String, q: PromptDelegate.TextPrompt) {
    var text by remember { mutableStateOf(q.defaultValue.orEmpty()) }
    TopAlertDialog(
        onDismissRequest = { p.dismiss() },
        title = { Text("$host asks") },
        text = { Column { Text(q.message.orEmpty()); OutlinedTextField(text, { text = it }, singleLine = true, modifier = Modifier.fillMaxWidth().padding(top = 8.dp)) } },
        dismissButton = { Button(onClick = { p.dismiss() }) { Text("Cancel") } },
        confirmButton = { TextButton(onClick = { p.answer(q.confirm(text)) }) { Text("OK") } },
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
        // A <select> comes with no label from Gecko: a plain "Choose" then (prompts.png titles it).
        title = { Text(q.title?.takeIf { it.isNotEmpty() } ?: "Choose") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()).testTag("choices")) {
                for (c in flat) {
                    if (c.separator) { HorizontalDivider(); continue }
                    if (c.items != null) { Text(c.label, fontWeight = FontWeight.Bold, modifier = Modifier.padding(vertical = 6.dp)); continue }
                    Row(
                        Modifier.fillMaxWidth().selectable(c.id in picked, enabled = !c.disabled, role = Role.RadioButton) {
                            if (multiple) { if (c.id in picked) picked.remove(c.id) else picked.add(c.id) } else p.answer(q.confirm(c))
                        }.padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (multiple) Checkbox(c.id in picked, null) else RadioButton(c.id in picked, null)
                        Text(c.label, Modifier.padding(start = 8.dp))
                    }
                }
            }
        },
        dismissButton = { TextButton(onClick = { p.dismiss() }) { Text("Cancel") } },
        confirmButton = { if (multiple) Button(onClick = { p.answer(q.confirm(flat.filter { it.id in picked }.toTypedArray())) }) { Text("OK") } },
    )
}

/**
 * A site's sign-in box [79]: Sign in to SITE, User name, Password (with the eye), Remember in Sign-ins (on; hidden while
 * incognito), Cancel · Sign In. Remembered, it goes into the app's own Sign-ins, which downloads from the site use too.
 */
@Composable
private fun AuthAsk(ui: Ui, p: PagePrompt, host: String, q: PromptDelegate.AuthPrompt, incognito: Boolean) {
    var user by remember { mutableStateOf(q.authOptions.username.orEmpty()) }
    var pass by remember { mutableStateOf(q.authOptions.password.orEmpty()) }
    var remember by remember { mutableStateOf(!incognito) }
    TopAlertDialog(
        onDismissRequest = { p.dismiss() },
        title = { Text("Sign in to $host") },
        text = {
            Column {
                // In plain words (prompts.png); Gecko's own message repeats the address in technical terms.
                Text("The site asks for a user name and password.", Modifier.padding(bottom = 8.dp))
                OutlinedTextField(user, { user = it }, label = { Text("User name") }, singleLine = true, modifier = Modifier.fillMaxWidth().testTag("auth-user"))
                PasswordField(pass, { pass = it }, "Password", Modifier.padding(top = 8.dp).testTag("auth-password"))
                if (!incognito) Row(Modifier.padding(top = 8.dp).clickable { remember = !remember }, verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(remember, { remember = it })
                    Text("Remember in Sign-ins")
                }
            }
        },
        dismissButton = { TextButton(onClick = { p.dismiss() }) { Text("Cancel") } },
        confirmButton = {
            Button(onClick = {
                if (remember && !incognito) saveSignIn(ui, host, user, pass)
                p.answer(q.confirm(user, pass))
            }, enabled = user.isNotEmpty()) { Text("Sign In") }
        },
    )
}

/** A password field with the eye that shows what's typed. */
@Composable
fun PasswordField(value: String, onValue: (String) -> Unit, label: String, modifier: Modifier = Modifier) {
    var shown by remember { mutableStateOf(false) }
    OutlinedTextField(
        value, onValue, label = { Text(label) }, singleLine = true, modifier = modifier.fillMaxWidth(),
        visualTransformation = if (shown) VisualTransformation.None else PasswordVisualTransformation(),
        trailingIcon = {
            TipButton(if (shown) Icons.Outlined.VisibilityOff else Icons.Outlined.Visibility, "Show password", "Show Password: show what's typed") { shown = !shown }
        },
    )
}

/** Keeps a sign-in in the app's Sign-ins, unless they're locked (then it's let go: they can't be changed). */
private fun saveSignIn(ui: Ui, host: String, user: String, pass: String) {
    val core = ui.model.core
    runCatching { core.saveSignIn(com.herbertcisneros.herbsdownloadmanager.core.NewSignIn(host, user, pass, "", "")) }
        .onSuccess { BrowserSettings.markFromBrowse(ui.model.ctx, host) }
}

/**
 * Save password for SITE? [89]: User name and Password (editable), Never for This Site · Save · Not Now (the default).
 * The first Save, with no protection chosen yet, asks to create the Administrator Password [90].
 */
@Composable
private fun SavePasswordAsk(ui: Ui, p: PagePrompt, host: String, option: Autocomplete.LoginSaveOption) {
    val ctx = LocalContext.current
    var user by remember { mutableStateOf(option.value.username.orEmpty()) }
    var pass by remember { mutableStateOf(option.value.password.orEmpty()) }
    var protect by remember { mutableStateOf(false) }
    val q = p.prompt as PromptDelegate.AutocompleteRequest<*>
    fun save() {
        saveSignIn(ui, host, user, pass)
        p.answer(q.confirm(option))
        ui.model.showNote("Password saved in Sign-ins")
    }
    if (protect) {
        ProtectAsk(ui, onCancel = { protect = false; p.dismiss() }) { save() }
        return
    }
    TopAlertDialog(
        onDismissRequest = { p.dismiss() },
        title = { Text("Save password for $host?") },
        text = {
            Column {
                OutlinedTextField(user, { user = it }, label = { Text("User name") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                PasswordField(pass, { pass = it }, "Password", Modifier.padding(top = 8.dp))
            }
        },
        startButton = { TextButton(onClick = { BrowserSettings.addNeverSave(ctx, host); p.dismiss() }) { Text("Never for This Site") } },
        dismissButton = { TextButton(onClick = {
            if (ui.model.core.signInStore() == com.herbertcisneros.herbsdownloadmanager.core.SignInStore.NOT_CHOSEN) protect = true
            else if (ui.model.core.signInStore() == com.herbertcisneros.herbsdownloadmanager.core.SignInStore.LOCKED) { p.dismiss(); ui.model.showNote("Sign-ins are locked: unlock them in Settings to save passwords") }
            else save()
        }, modifier = Modifier.testTag("save-password")) { Text("Save") } },
        confirmButton = { Button(onClick = { p.dismiss() }) { Text("Not Now") } },
    )
}

/** Protect saved passwords [90]: create the Administrator Password, or store as plain text; Cancel keeps nothing. */
@Composable
private fun ProtectAsk(ui: Ui, onCancel: () -> Unit, onDone: () -> Unit) {
    var first by remember { mutableStateOf("") }
    var second by remember { mutableStateOf("") }
    var problem by remember { mutableStateOf<String?>(null) }
    TopAlertDialog(
        onDismissRequest = onCancel,
        title = { Text("Protect saved passwords") },
        text = {
            Column {
                Text("Saved passwords and sign-ins are encrypted with an Administrator Password. It can't be recovered if you forget it.")
                PasswordField(first, { first = it }, "Administrator Password", Modifier.padding(top = 8.dp))
                PasswordField(second, { second = it }, "Repeat it", Modifier.padding(top = 8.dp))
                problem?.let { Text(it, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(top = 6.dp)) }
                TextButton(onClick = { runCatching { ui.model.core.storeSignInsAsPlainText() }; onDone() }) { Text("Store as Plain Text instead") }
            }
        },
        dismissButton = { TextButton(onClick = {
            problem = when {
                first != second -> "The passwords don't match."
                else -> try { ui.model.core.createAdminPassword(first); null } catch (e: com.herbertcisneros.herbsdownloadmanager.core.CoreException) { e.text() }
            }
            if (problem == null) onDone()
        }) { Text("Create") } },
        confirmButton = { Button(onClick = onCancel) { Text("Cancel") } },
    )
}

@Composable
private fun LoginPick(p: PagePrompt, q: PromptDelegate.AutocompleteRequest<*>) {
    TopAlertDialog(
        onDismissRequest = { p.dismiss() },
        title = { Text("Sign in as") },
        text = {
            Column {
                for (o in q.options) {
                    val login = (o as? Autocomplete.LoginSelectOption)?.value ?: continue
                    Text(login.username, Modifier.fillMaxWidth().clickable { p.answer(q.confirm(o)) }.padding(vertical = 10.dp))
                }
            }
        },
        confirmButton = { TextButton(onClick = { p.dismiss() }) { Text("Cancel") } },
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
        title = { Text("Colour") },
        text = {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceEvenly) {
                for (c in colors.take(8)) Box(Modifier.size(32.dp).background(Color(android.graphics.Color.parseColor(c)), CircleShape)
                    .clickable { p.answer(q.confirm(c)) })
            }
        },
        confirmButton = { TextButton(onClick = { p.dismiss() }) { Text("Cancel") } },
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
            @Composable fun item(text: String, action: () -> Unit) =
                Text(text, Modifier.fillMaxWidth().clickable { close(); action() }.padding(horizontal = 20.dp, vertical = 12.dp).testTag("menu:$text"), fontSize = 15.sp)
            fun download(url: String) {
                ui.newDownload = NewRequest(url, referer = page.url.substringBefore('#').ifEmpty { null }, userAgent = page.userAgent, from = Uri.parse(page.url).host)
            }
            if (picture) {
                val src = e.srcUri!!
                if (!page.incognito) item("Open in New Tab") { ui.openPage(src, newTab = true, behind = true) }
                item("Download with Herb's DM") { download(src) }
                item("Copy Picture") { copyPicture(ctx, ui, src) }
                item("Copy Picture Address") { copy(ctx, src); ui.model.showNote("Picture address copied") }
                item("Share Picture") { shareText(ctx, src) }
            }
            e.linkUri?.let { link ->
                if (picture) HorizontalDivider(Modifier.padding(vertical = 4.dp))
                if (!page.incognito) item("Open in New Tab") { ui.openPage(link, newTab = true, behind = true) }
                item("Open in Incognito Tab") { ui.openPage(link, newTab = true, incognito = true, behind = true) }
                item("Download with Herb's DM") { download(link) }
                item("Copy Link") { copy(ctx, link); ui.model.showNote("Link copied") }
                e.linkText?.takeIf { it.isNotBlank() }?.let { t -> item("Copy Link Text") { copy(ctx, t); ui.model.showNote("Link text copied") } }
                item("Share Link") { shareText(ctx, link) }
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
        android.os.Handler(android.os.Looper.getMainLooper()).post { ui.model.showNote(if (ok) "Picture copied" else "The picture couldn't be copied") }
    }.start()
}

/** A link to another app [82]: "Open in APP?", Open · Cancel (the default); no "always". */
@Composable
fun AppLinkAsk(ui: Ui, page: Page) {
    val link = page.appLink ?: return
    val ctx = LocalContext.current
    TopAlertDialog(
        onDismissRequest = { page.appLink = null },
        title = { Text(if (link.app != null) "Open in ${link.app}?" else "Open in another app?") },
        text = { Text("This link opens another app. You leave Herb's DM's browser.") },
        dismissButton = { TextButton(onClick = {
            page.appLink = null
            if (!link.open(ctx)) {
                val fallback = AppLink.fallback(link.uri)
                if (fallback != null) page.go(fallback) else ui.model.showNote("No app on this phone opens this link")
            }
        }) { Text("Open") } },
        confirmButton = { Button(onClick = { page.appLink = null }) { Text("Cancel") } },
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
            Text("Allow ${ask.host} to use ${ask.words}?", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            if (!page.incognito) Row(Modifier.fillMaxWidth().padding(top = 12.dp).clickable { remember = !remember }, verticalAlignment = Alignment.CenterVertically) {
                Text("Remember for this site", Modifier.weight(1f))
                Switch(remember, { remember = it })
            }
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton(onClick = { ask.answer(true, remember) }) { Text("Allow") }
                Button(onClick = { ask.answer(false, remember) }) { Text("Don't Allow") }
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
        Text("Secure site not available", Modifier.padding(top = 16.dp), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
        Text("$host has no secure (https) version. HTTPS-Only Mode is on in Settings.", Modifier.padding(top = 12.dp))
        Text("Over plain http, what you send and see can be read or changed on the way.", Modifier.padding(top = 8.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
        Button(onClick = { page.noSecure = null; if (page.canBack) page.session.goBack() }, Modifier.padding(top = 24.dp)) { Text("Go Back") }
        TextButton(onClick = { page.continueInsecure() }) { Text("Continue to HTTP Site") }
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
            Text("Favorites", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
            TileRow(favorites.take(4).map { it.name.ifEmpty { it.url } to it.url }, Icons.Outlined.StarOutline) { page.go(it) }
        }
        if (most.isNotEmpty()) {
            Text("Most visited", Modifier.padding(top = 16.dp), style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
            TileRow(most.map { (Uri.parse(it.url).host ?: it.url) to it.url }, Icons.Outlined.History) { page.go(it) }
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
                Text((Uri.parse(url).host ?: name).removePrefix("www.").take(1).uppercase(), fontWeight = FontWeight.Bold, fontSize = 18.sp)
            }
            Text(name, Modifier.padding(top = 4.dp), fontSize = 11.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        repeat(4 - tiles.size) { Spacer(Modifier.weight(1f)) }
    }
}

/** Suggestions while typing [84]: the search first, then Favorites and History pages holding the text. */
@Composable
fun Suggestions(ui: Ui, text: String, onPick: (String) -> Unit) {
    if (text.isBlank()) return
    val ctx = LocalContext.current
    val places = ui.model.places
    val favorites by places.favorites.collectAsState()
    val history by places.history.collectAsState()
    val fav = favorites.filter { it.name.contains(text, true) || it.url.contains(text, true) }.take(3).map { Triple(Icons.Outlined.StarOutline, it.name.ifEmpty { it.url }, it.url) }
    val hist = history.filter { (it.title.contains(text, true) || it.url.contains(text, true)) && fav.none { f -> f.third == it.url } }
        .distinctBy { it.url }.take(4).map { Triple(Icons.Outlined.History, it.title.ifEmpty { it.url }, it.url) }
    Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surface).testTag("suggestions")) {
        Row(Modifier.fillMaxWidth().clickable { onPick(text) }.padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Outlined.Search, null, Modifier.size(20.dp))
            Text("$text · Search with ${BrowserSettings.engine(ctx)}", Modifier.padding(start = 12.dp), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        for ((icon, title, url) in fav + hist) Row(Modifier.fillMaxWidth().clickable { onPick(url) }.padding(horizontal = 16.dp, vertical = 8.dp),
                                                   verticalAlignment = Alignment.CenterVertically) {
            Icon(icon, null, Modifier.size(20.dp))
            Column(Modifier.padding(start = 12.dp)) {
                Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 14.sp)
                Text(url.substringAfter("://"), maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}


/**
 * An article's HTML as Reader View's text shows it: pictures and embedded media left out (the text view would draw
 * each as an object box), a table's cells kept apart and its rows on lines of their own.
 */
fun readableHtml(html: String): String = html
    .replace(Regex("(?is)<(svg|picture|video|audio|iframe|object|math)\\b.*?</\\1>"), "")
    .replace(Regex("(?i)<(img|source|embed)\\b[^>]*>"), "")
    .replace(Regex("(?i)</t[dh]>")) { " " + it.value }
    .replace(Regex("(?i)</tr>"), "<br></tr>")
