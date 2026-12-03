package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.ui.platform.testTag
import androidx.compose.material.icons.outlined.Close
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Key
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.LockOpen
import androidx.compose.material.icons.outlined.PersonAdd
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.core.Settings
import com.herbertcisneros.herbsdownloadmanager.core.WhenFileExists
import com.herbertcisneros.herbsdownloadmanager.core.connectionChoices
import com.herbertcisneros.herbsdownloadmanager.core.hostLimitsText
import com.herbertcisneros.herbsdownloadmanager.core.soundLanguageChoices
import com.herbertcisneros.herbsdownloadmanager.core.speedText
import com.herbertcisneros.herbsdownloadmanager.core.streamQualityChoices

/** A choice to make from a list, for a Settings row. */
private data class Pick(val title: String, val options: List<String>, val chosen: Int, val apply: (Int) -> Unit)

/** Settings (layout.md): one scrolling list in groups; each row shows its value, and a change applies at once. */
@Composable
fun SettingsScreen(ui: Ui) {
    val model = ui.model
    val s by model.settings.collectAsState()
    val checkVpn by model.checkVpn.collectAsState()
    val thumbnails by model.showThumbnails.collectAsState()
    val onlyWifi by model.onlyWifi.collectAsState()
    var pick by remember { mutableStateOf<Pick?>(null) }
    var limit by remember { mutableStateOf(false) }
    var time by remember { mutableStateOf<Pair<String, (UInt?) -> Unit>?>(null) }
    var days by remember { mutableStateOf(false) }
    var hosts by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    fun set(f: Settings.() -> Settings) = model.setSettings(s.f())
    val folder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        val path = uri?.let { treeUriToPath(it) } ?: return@rememberLauncherForActivityResult
        if (canWriteIn(path)) set { copy(saveTo = path) }
        else problem = "Android lets Herb's DM save in Download and Documents, and folders in them, but not in “${folderName(path)}”."
    }
    val conn = connectionChoices().map { it.toString() }
    val qualities = streamQualityChoices()
    val languages = soundLanguageChoices()

    TabScaffold(ui, "Settings") { pad ->
        Column(Modifier.padding(pad).fillMaxSize().verticalScroll(rememberScrollState())) {
            Group("Downloads")
            Item("Save to", folderName(s.saveTo ?: model.downloadsDir.path)) { folder.launch(null) }
            Item("Connections per download", "${s.connections}") {
                pick = Pick("Connections per download", conn, conn.indexOf("${s.connections}")) { set { copy(connections = conn[it].toUInt()) } }
            }
            Item("Connections per server", "${s.connectionsPerServer}") {
                pick = Pick("Connections per server", conn, conn.indexOf("${s.connectionsPerServer}")) { set { copy(connectionsPerServer = conn[it].toUInt()) } }
            }
            val atOnce = (1..10).map { "$it" }
            Item("Downloads at once", "${s.downloadsAtOnce}") {
                pick = Pick("Downloads at once", atOnce, s.downloadsAtOnce.toInt() - 1) { set { copy(downloadsAtOnce = (it + 1).toUInt()) } }
            }
            Item("Speed limit, all downloads", s.speedLimit?.let { speedText(it) } ?: "None") { limit = true }
            val retries = (0..10).map { "$it" }
            Item("Retries per source", "${s.retries}") {
                pick = Pick("Retries per source", retries, s.retries.toInt()) { set { copy(retries = it.toUInt()) } }
            }
            val exists = listOf(WhenFileExists.ASK to "Ask", WhenFileExists.KEEP_BOTH to "Keep Both", WhenFileExists.SKIP to "Skip", WhenFileExists.REPLACE to "Replace")
            Item("When a file exists", exists.first { it.first == s.whenFileExists }.second) {
                pick = Pick("When a file exists", exists.map { it.second }, exists.indexOfFirst { it.first == s.whenFileExists }) { set { copy(whenFileExists = exists[it].first) } }
            }
            Group("Files")
            Toggle("Look for checksum files", "Checks a download against a .sha256 or .md5 file beside it on the server", s.lookForChecksumFiles) { set { copy(lookForChecksumFiles = it) } }
            Toggle("Keep the server's date", "A finished file keeps the date the server gives it", s.keepServerDate) { set { copy(keepServerDate = it) } }
            Toggle("Show Thumbnails", "Pictures, video frames and album covers in the list", thumbnails) { model.setShowThumbnails(it) }
            Group("Notifications")
            Toggle("When a download finishes", "Shows “Finished” with Open", s.notifyWhenFinished) { set { copy(notifyWhenFinished = it) } }
            Toggle("Check for a VPN", "Shows a note when no VPN is on", checkVpn) { model.setCheckVpn(it) }
            Group("Streams")
            val qNames = listOf("Highest") + qualities.map { "${it}p" }
            Item("Video quality", s.streamQuality?.let { "${it}p" } ?: "Highest") {
                pick = Pick("Video quality", qNames, s.streamQuality?.let { qualities.indexOf(it) + 1 } ?: 0) { set { copy(streamQuality = if (it == 0) null else qualities[it - 1]) } }
            }
            val lNames = listOf("The stream's own") + languages.map { it.name }
            Item("Sound language", s.soundLanguages.firstOrNull()?.let { c -> languages.firstOrNull { it.code == c }?.name ?: c } ?: "The stream's own") {
                pick = Pick("Sound language", lNames, s.soundLanguages.firstOrNull()?.let { c -> languages.indexOfFirst { it.code == c } + 1 } ?: 0) {
                    set { copy(soundLanguages = if (it == 0) emptyList() else listOf(languages[it - 1].code)) }
                }
            }
            val subNames = listOf("None", "All") + languages.map { it.name }
            val subNow = when (val f = s.subtitleLanguages.firstOrNull()) { null -> 0; "*" -> 1; else -> languages.indexOfFirst { it.code == f } + 2 }
            Item("Subtitles", subNames.getOrElse(subNow) { "None" }) {
                pick = Pick("Subtitles", subNames, subNow) {
                    set { copy(subtitleLanguages = when (it) { 0 -> emptyList(); 1 -> listOf("*"); else -> listOf(languages[it - 2].code) }) }
                }
            }
            Group("Scheduler")
            Item("Start the queue at", s.scheduleStart?.let { clock(it) } ?: "Off") { time = "Start the queue at" to { v -> set { copy(scheduleStart = v) } } }
            Item("Stop the queue at", s.scheduleStop?.let { clock(it) } ?: "Off") { time = "Stop the queue at" to { v -> set { copy(scheduleStop = v) } } }
            Item("Days", dayText(s.scheduleDays)) { days = true }
            Group("Sign-ins and servers")
            Item("Sign-ins", "Saved user names, passwords and cookies") { ui.go(Screen.SignIns) }
            Item("Server limits", hostLimitsText(model.core.hostLimits()).summary) { hosts = true }
            Group("Network")
            Toggle("Only on Wi-Fi", "On mobile data, downloads wait and go on by themselves over Wi-Fi", onlyWifi) { model.setOnlyWifi(it) }
            BrowserGroup(ui)
        }
    }

    pick?.let { p ->
        TopAlertDialog(
            onDismissRequest = { pick = null }, title = { Text(p.title) },
            text = {
                LazyColumn(Modifier.heightIn(max = 420.dp)) {
                    items(p.options.size) { i -> Choice(p.options[i], null, i == p.chosen) { p.apply(i); pick = null } }
                }
            },
            confirmButton = { TextButton(onClick = { pick = null }) { Text("Cancel") } },
        )
    }
    if (limit) {
        var mb by remember { mutableStateOf(s.speedLimit?.let { (it / 1_000_000uL).toString() } ?: "") }
        TopAlertDialog(
            onDismissRequest = { limit = false }, title = { Text("Speed limit, all downloads") },
            text = {
                OutlinedTextField(mb, { mb = it.filter(Char::isDigit) }, label = { Text("MB/s (blank for none)") }, singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))
            },
            dismissButton = { TextButton(onClick = { limit = false }) { Text("Cancel") } },
            confirmButton = { Button(onClick = { set { copy(speedLimit = mb.toULongOrNull()?.takeIf { it > 0u }?.let { it * 1_000_000uL }) }; limit = false }) { Text("Set") } },
        )
    }
    time?.let { (title, apply) ->
        val state = rememberTimePickerState()
        TopAlertDialog(
            onDismissRequest = { time = null }, title = { Text(title) }, text = { TimePicker(state) },
            dismissButton = { Row { TextButton(onClick = { apply(null); time = null }) { Text("Off") }; TextButton(onClick = { time = null }) { Text("Cancel") } } },
            confirmButton = { Button(onClick = { apply((state.hour * 60 + state.minute).toUInt()); time = null }) { Text("Set") } },
        )
    }
    if (days) {
        val on = remember { mutableStateListOf<Boolean>().apply { addAll(s.scheduleDays.ifEmpty { List(7) { true } }) } }
        TopAlertDialog(
            onDismissRequest = { days = false }, title = { Text("Days") },
            text = {
                Column {
                    DAYS.forEachIndexed { i, d ->
                        Row(Modifier.fillMaxWidth().clickable { on[i] = !on[i] }, verticalAlignment = Alignment.CenterVertically) {
                            Checkbox(on[i], { on[i] = it }, Modifier.semanticsLabel(d)); Text(d)
                        }
                    }
                }
            },
            dismissButton = { TextButton(onClick = { days = false }) { Text("Cancel") } },
            confirmButton = { Button(onClick = { set { copy(scheduleDays = on.toList()) }; days = false }) { Text("Set") } },
        )
    }
    if (hosts) {
        val t = hostLimitsText(model.core.hostLimits())
        Question("Server limits", t.detail.ifEmpty { t.summary }, "Forget", onDismiss = { hosts = false }) { model.core.forgetHostLimits(); hosts = false }
    }
    problem?.let { p -> Question("Can't save there", p, "OK", onDismiss = { problem = null }) { problem = null } }
}

private val DAYS = listOf("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday")

private fun clock(minutes: UInt) = "%d:%02d".format((minutes / 60u).toInt(), (minutes % 60u).toInt())

private fun dayText(days: List<Boolean>): String = when {
    days.isEmpty() || days.all { it } -> "Every day"
    days.none { it } -> "No day"
    else -> DAYS.filterIndexed { i, _ -> days.getOrElse(i) { false } }.joinToString { it.take(3) }
}

@Composable
private fun Group(title: String) =
    Text(title, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(start = 16.dp, top = 20.dp, bottom = 4.dp))

@Composable
private fun Item(title: String, value: String, onClick: () -> Unit) =
    ListItem(headlineContent = { Text(title) }, supportingContent = { Text(value) }, modifier = Modifier.clickable(onClick = onClick))

@Composable
private fun Toggle(title: String, line: String, on: Boolean, onChange: (Boolean) -> Unit) =
    ListItem(
        headlineContent = { Text(title) }, supportingContent = { Text(line) },
        trailingContent = { Switch(on, onChange, Modifier.semanticsLabel(title)) }, modifier = Modifier.clickable { onChange(!on) },
    )

// --- Sign-ins (Settings ▸ Sign-ins and servers) ---------------------------------------------------------------------

/** Saved sign-ins: Add, Edit, Delete, Lock or Unlock, and the Administrator Password that encrypts them. */
@Composable
fun SignInsScreen(ui: Ui) {
    val core = ui.model.core
    var version by remember { mutableStateOf(0) }
    val store = remember(version) { core.signInStore() }
    val rows = remember(version) { core.signIns() }
    var edit by remember { mutableStateOf<com.herbertcisneros.herbsdownloadmanager.core.NewSignIn?>(null) }
    var password by remember { mutableStateOf(false) }
    var unlock by remember { mutableStateOf(false) }
    var delete by remember { mutableStateOf<String?>(null) }
    val locked = store == com.herbertcisneros.herbsdownloadmanager.core.SignInStore.LOCKED
    val hasPassword = locked || store == com.herbertcisneros.herbsdownloadmanager.core.SignInStore.UNLOCKED
    val subtitle = when {
        locked -> "locked"
        rows.isEmpty() -> "none yet"
        else -> "${rows.size} saved" + if (rows.all { it.encrypted }) ", encrypted" else ""
    }
    TabScaffold(ui, "Sign-ins", subtitle, foot = {
        CommandRow {
            Command(Icons.Outlined.PersonAdd, "Add", !locked) { edit = com.herbertcisneros.herbsdownloadmanager.core.NewSignIn("", "", "", "", "") }
            if (locked) Command(Icons.Outlined.LockOpen, "Unlock") { unlock = true }
            else Command(Icons.Outlined.Lock, "Lock", hasPassword) { core.lockSignIns(); version++ }
            Command(Icons.Outlined.Key, "Administrator Password") { password = true }
        }
    }) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            if (locked) Secondary("Saved sign-ins are locked: Unlock with the Administrator Password to see or change them.", Modifier.padding(16.dp))
            else if (rows.isEmpty()) {
                EmptyPlaces(Icons.Outlined.Key, "No sign-ins yet",
                            "Add keeps a site's user name, password or cookies for its downloads; Browse can save the ones you sign in with.")
                return@Column
            }
            LazyColumn {
                items(rows, key = { it.site }) { r ->
                    ListItem(
                        headlineContent = { Text(r.site) },
                        supportingContent = {
                            val from = if (r.site in com.herbertcisneros.herbsdownloadmanager.browser.BrowserSettings.fromBrowse(core.let { ui.model.ctx })) "saved from Browse" else "for downloads"
                            Text(listOf(r.user, from, if (r.encrypted) "encrypted" else "plain text").filter { it.isNotEmpty() }.joinToString(" · "))
                        },
                        trailingContent = { TextButton(onClick = { delete = r.site }) { Text("Delete") } },
                        modifier = Modifier.clickable(enabled = !locked) {
                            edit = com.herbertcisneros.herbsdownloadmanager.core.NewSignIn(r.site, r.user, r.password.orEmpty(), r.cookies.orEmpty(), r.referer)
                        },
                    )
                }
            }
        }
    }
    edit?.let { e ->
        SignInForm(e, onDismiss = { edit = null }) { s ->
            try { core.saveSignIn(s); version++; null } catch (x: com.herbertcisneros.herbsdownloadmanager.core.CoreException) { x.text() }
        }
    }
    delete?.let { site ->
        Question("Delete the sign-in for $site?", "Its user name, password, cookies and referer are removed from the app. This can't be undone.", "Delete", safeFirst = true, onDismiss = { delete = null }) {
            runCatching { core.deleteSignIn(site) }; delete = null; version++
        }
    }
    if (unlock) PasswordForm("Unlock Saved Sign-ins", "Enter the Administrator Password.", listOf("Administrator Password"), "Unlock", { unlock = false }) { (p) ->
        if (core.unlockSignIns(p)) { version++; null } else "The password is wrong."
    }
    if (password) AdminPasswordForm(core, hasPassword) { password = false; version++ }
}

@Composable
private fun SignInForm(initial: com.herbertcisneros.herbsdownloadmanager.core.NewSignIn, onDismiss: () -> Unit, save: (com.herbertcisneros.herbsdownloadmanager.core.NewSignIn) -> String?) {
    var site by remember { mutableStateOf(initial.site) }
    var user by remember { mutableStateOf(initial.user) }
    var pass by remember { mutableStateOf(initial.password) }
    var cookies by remember { mutableStateOf(initial.cookies) }
    var referer by remember { mutableStateOf(initial.referer) }
    var problem by remember { mutableStateOf<String?>(null) }
    TopAlertDialog(
        onDismissRequest = onDismiss, title = { Text(if (initial.site.isEmpty()) "Add Sign-in" else "Edit Sign-in") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                OutlinedTextField(site, { site = it }, label = { Text("Site") }, singleLine = true)
                OutlinedTextField(user, { user = it }, label = { Text("User name") }, singleLine = true)
                OutlinedTextField(pass, { pass = it }, label = { Text("Password") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
                OutlinedTextField(cookies, { cookies = it }, label = { Text("Cookies") })
                OutlinedTextField(referer, { referer = it }, label = { Text("Referer") }, singleLine = true)
                problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
        confirmButton = {
            Button(onClick = { problem = save(com.herbertcisneros.herbsdownloadmanager.core.NewSignIn(site.trim(), user, pass, cookies, referer)); if (problem == null) onDismiss() }, enabled = site.isNotBlank()) { Text("Save") }
        },
    )
}

/** Fields of passwords; `apply` gets them in order and returns why it can't, or null when done. */
@Composable
private fun PasswordForm(title: String, text: String, labels: List<String>, action: String, onDismiss: () -> Unit, apply: (List<String>) -> String?) {
    val values = remember { mutableStateListOf<String>().apply { repeat(labels.size) { add("") } } }
    var problem by remember { mutableStateOf<String?>(null) }
    TopAlertDialog(
        onDismissRequest = onDismiss, title = { Text(title) },
        text = {
            Column {
                Text(text)
                labels.forEachIndexed { i, l ->
                    OutlinedTextField(values[i], { values[i] = it; problem = null }, label = { Text(l) }, singleLine = true, visualTransformation = PasswordVisualTransformation())
                }
                problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
        confirmButton = { Button(onClick = { problem = apply(values.toList()); if (problem == null) onDismiss() }) { Text(action) } },
    )
}

/**
 * Create or change the Administrator Password. Leaving both new-password fields blank removes it, and that asks
 * first, Cancel the default (android-bugs.md: Linux removed it without asking).
 */
@Composable
private fun AdminPasswordForm(core: com.herbertcisneros.herbsdownloadmanager.core.DownloadManager, modifying: Boolean, onDone: () -> Unit) {
    var removing by remember { mutableStateOf(false) }
    if (removing) {
        Question(
            "Remove the Administrator Password?",
            "Saved sign-ins, passwords and cookies included, will be stored as plain text: anyone or anything that can read your files could read them.",
            "Remove Password", safeFirst = true, onDismiss = { removing = false; onDone() },
        ) {
            runCatching { core.changeAdminPassword("") }
            removing = false
            onDone()
        }
        return
    }
    if (modifying) {
        PasswordForm(
            "Change Administrator Password",
            "Saved sign-ins are encrypted again with the new password. Leave both new password fields blank to remove the Administrator Password.",
            listOf("Current password", "New password (blank to remove)", "Confirm new password"), "Change Password", onDone,
        ) { (old, new, confirm) ->
            when {
                new != confirm -> "The new passwords don't match."
                !core.unlockSignIns(old) -> "The current password is wrong."
                new.isEmpty() -> { removing = true; "" }
                else -> try { core.changeAdminPassword(new); null } catch (e: com.herbertcisneros.herbsdownloadmanager.core.CoreException) { e.text() }
            }
        }
    } else {
        PasswordForm(
            "Create Administrator Password",
            "Saved sign-ins will be encrypted with this password. It can't be recovered if you forget it.",
            listOf("New password (at least 8 characters)", "Confirm new password"), "Create Password", onDone,
        ) { (new, confirm) ->
            when {
                new != confirm -> "The new passwords don't match."
                else -> try { core.createAdminPassword(new); null } catch (e: com.herbertcisneros.herbsdownloadmanager.core.CoreException) { e.text() }
            }
        }
    }
}

/**
 * Settings ▸ Browser (layout.md [86–95]): Search engine, Text size, Passwords, Site permissions, HTTPS-Only Mode
 * and Delete Browsing Data.
 */
@Composable
private fun BrowserGroup(ui: Ui) {
    val ctx = ui.model.ctx
    val B = com.herbertcisneros.herbsdownloadmanager.browser.BrowserSettings
    var engine by remember { mutableStateOf(B.engine(ctx)) }
    var size by remember { mutableStateOf(B.textSize(ctx)) }
    var https by remember { mutableStateOf(B.httpsOnly(ctx)) }
    var pickEngine by remember { mutableStateOf(false) }
    var sizing by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }
    Group("Browser")
    Item("Search engine", engine) { pickEngine = true }
    Item("Text size", if (size == 100) "As the phone's (100%)" else "$size%") { sizing = true }
    // Passwords on pages are the phone's password manager's (Android's autofill service), never the app's own.
    Item("Passwords", "Filled and saved by the phone's password manager (Google, Bitwarden…)") { openAutofillSettings(ctx) }
    // Its value, as every row shows (settings-browser.png): how many sites have answers.
    val answered = remember { com.herbertcisneros.herbsdownloadmanager.browser.SitePermissions.all(ctx).size }
    Item("Site permissions", if (answered == 0) "No site has asked yet" else "Answers for $answered site${if (answered == 1) "" else "s"}") { ui.go(Screen.SitePermissions) }
    Toggle("HTTPS-Only Mode", "Tries every address over https; says so when a site has no secure version", https) { https = it; B.setHttpsOnly(ctx, it) }
    Item("Delete Browsing Data…", "Cookies and site data, cached files, open tabs, site permissions, translation languages") { deleting = true }

    if (pickEngine) TopAlertDialog(
        onDismissRequest = { pickEngine = false }, title = { Text("Search engine") },
        text = { Column { for ((name, _) in B.engines) Choice(name, null, name == engine) { engine = name; B.setEngine(ctx, name); pickEngine = false } } },
        confirmButton = { TextButton(onClick = { pickEngine = false }) { Text("Cancel") } },
    )
    if (sizing) {
        var now by remember { mutableStateOf(size.toFloat()) }
        TopAlertDialog(
            onDismissRequest = { sizing = false }, title = { Text("Text size") },
            text = {
                Column {
                    Text("Pages in Browse read at this size.", fontSize = (16 * now / 100).sp)
                    Text("${now.toInt()}%", Modifier.padding(top = 12.dp), style = MaterialTheme.typography.labelLarge)
                    androidx.compose.material3.Slider(now, { now = (it / 10).roundToInt() * 10f; B.setTextSize(ctx, now.toInt()) }, valueRange = 50f..200f,
                        modifier = Modifier.testTag("text-size"))
                    Text("100% is the phone's own size.", style = MaterialTheme.typography.bodySmall)
                }
            },
            dismissButton = { TextButton(onClick = { now = 100f; B.setTextSize(ctx, 100) }) { Text("As the Phone's") } },
            confirmButton = { Button(onClick = { size = now.toInt(); B.setTextSize(ctx, size); sizing = false }) { Text("Done") } },
        )
    }
    if (deleting) DeleteBrowsingData(ui) { deleting = false }
}

/** Delete Browsing Data [95]: what to delete, each with what it means; can't be undone, so it asks (Cancel the default). */
@Composable
private fun DeleteBrowsingData(ui: Ui, onDone: () -> Unit) {
    var cookies by remember { mutableStateOf(true) }
    var cache by remember { mutableStateOf(true) }
    var tabs by remember { mutableStateOf(false) }
    var permissions by remember { mutableStateOf(false) }
    var languages by remember { mutableStateOf(false) }
    val open = ui.tabs.count { it.root is Screen.Web && (it.root as Screen.Web).incognito.not() }
    TopAlertDialog(
        onDismissRequest = onDone, title = { Text("Delete browsing data?") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                @Composable fun box(on: Boolean, title: String, line: String, set: (Boolean) -> Unit) =
                    Row(Modifier.fillMaxWidth().clickable { set(!on) }.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        androidx.compose.material3.Checkbox(on, set)
                        Column { Text(title); Secondary(line) }
                    }
                box(cookies, "Cookies and site data", "Signs you out of most sites") { cookies = it }
                box(cache, "Cached pictures and files", "Pages load them again") { cache = it }
                box(tabs, "Open tabs", "$open page tab${if (open == 1) "" else "s"} (not incognito)") { tabs = it }
                box(permissions, "Site permissions", "Sites ask again") { permissions = it }
                box(languages, "Translation languages", "Downloaded again when needed") { languages = it }
                Text("Favorites, sign-ins, History and downloads stay.", Modifier.padding(top = 8.dp), style = MaterialTheme.typography.bodySmall)
            }
        },
        dismissButton = { TextButton(onClick = {
            com.herbertcisneros.herbsdownloadmanager.browser.BrowserSettings.deleteData(ui.model.ctx, cookies, cache, permissions, languages)
            if (tabs) ui.closeAll(note = false, webOnly = true)
            ui.model.showNote("Browsing data deleted")
            onDone()
        }, enabled = cookies || cache || tabs || permissions || languages) { Text("Delete") } },
        confirmButton = { Button(onClick = onDone) { Text("Cancel") } },
    )
}

/** Settings ▸ Site permissions [92]: each site answered, with what it was told, and ✕ to forget it (Undo). */
@Composable
fun SitePermissionsScreen(ui: Ui) {
    val ctx = ui.model.ctx
    val P = com.herbertcisneros.herbsdownloadmanager.browser.SitePermissions
    var version by remember { mutableStateOf(0) }
    val sites = remember(version) { P.all(ctx).toSortedMap() }
    TabScaffold(ui, "Site permissions", if (sites.isEmpty()) "none yet" else "${sites.size} site${if (sites.size == 1) "" else "s"}") { pad ->
        // (Outside the list: the empty state fills the page.)
        if (sites.isEmpty()) Box(Modifier.padding(pad).fillMaxSize()) {
            EmptyPlaces(Icons.Outlined.Shield, "No site has asked yet",
                        "A site that wants your location, camera, microphone or notifications asks first; the answers it keeps show here, and ✕ forgets one.")
        }
        else LazyColumn(Modifier.padding(pad).fillMaxSize()) {
            items(sites.keys.toList(), key = { it }) { host ->
                ListItem(
                    headlineContent = { Text(host) },
                    supportingContent = { Text(sites[host].orEmpty().entries.joinToString(" · ") { (k, v) -> "$k ${if (v) "allowed" else "blocked"}" }) },
                    trailingContent = {
                        TipButton(Icons.Outlined.Close, "Forget $host's answers", "Forget: the site asks again next time (Undo brings it back)") {
                            val saved = P.forget(ctx, host)
                            version++
                            if (saved != null) ui.model.showNote("$host forgotten", "Undo") { P.restore(ctx, host, saved); version++ }
                        }
                    },
                )
            }
        }
    }
}

/**
 * The phone's "Passwords, passkeys & autofill" page (Android 14 and later), where its password manager is chosen; the
 * phone's Settings on older ones. Not ACTION_REQUEST_SET_AUTOFILL_SERVICE: that asks to make this app the service.
 */
private fun openAutofillSettings(ctx: android.content.Context) {
    val pick = android.content.Intent(if (android.os.Build.VERSION.SDK_INT >= 34) android.provider.Settings.ACTION_CREDENTIAL_PROVIDER
        else android.provider.Settings.ACTION_SETTINGS).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
    val anyway = android.content.Intent(android.provider.Settings.ACTION_SETTINGS).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
    runCatching { ctx.startActivity(pick) }.onFailure { runCatching { ctx.startActivity(anyway) } }
}
