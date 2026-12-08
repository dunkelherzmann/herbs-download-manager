package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.runtime.saveable.rememberSaveable
import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.tn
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
import androidx.compose.material.icons.outlined.Edit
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent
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
    // Read again each time Settings shows: the way back from Android's notification settings comes here.
    var notificationsOn by remember { mutableStateOf(true) }
    androidx.lifecycle.compose.LifecycleResumeEffect(Unit) {
        notificationsOn = com.herbertcisneros.herbsdownloadmanager.Background.notificationsOn(model.ctx)
        onPauseOrDispose {}
    }
    fun set(f: Settings.() -> Settings) = model.setSettings(s.f())
    val folder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        val path = uri?.let { treeUriToPath(it) } ?: return@rememberLauncherForActivityResult
        if (canWriteIn(path)) set { copy(saveTo = path) }
        else problem = t("settings.folderNotAllowed", "folder" to folderName(path))
    }
    val conn = connectionChoices().map { it.toString() }
    val qualities = streamQualityChoices()
    val languages = soundLanguageChoices()

    // The group at the middle of the view names the tab's place in Tabs ("Settings" over "Browser", tabs.png [97]).
    val tab = ui.current
    val tops = remember { androidx.compose.runtime.mutableStateMapOf<String, Int>() }
    LaunchedEffect(tab) {
        androidx.compose.runtime.snapshotFlow { tops.entries.sortedBy { it.value }.let { g -> (g.lastOrNull { it.value <= tab.settingsScroll.value + tab.settingsScroll.viewportSize / 2 } ?: g.firstOrNull())?.key.orEmpty() } }
            .collect { tab.settingsGroup = it }
    }
    TabScaffold(ui, t("settings.title")) { pad ->
        androidx.compose.runtime.CompositionLocalProvider(LocalGroupTops provides tops) {
        Column(Modifier.padding(pad).fillMaxSize().verticalScroll(tab.settingsScroll)) {
            Item(t("settings.language"), languageSummary(ui.model.ctx, ui.model.dataDir.path)) { ui.go(Screen.Language) }
            Group(t("settings.group.downloads"))
            Item(t("settings.saveTo"), folderName(s.saveTo ?: model.downloadsDir.path)) { folder.launch(null) }
            Item(t("settings.connections"), "${s.connections}") {
                pick = Pick(t("settings.connections"), conn, conn.indexOf("${s.connections}")) { set { copy(connections = conn[it].toUInt()) } }
            }
            Item(t("settings.connectionsPerServer"), "${s.connectionsPerServer}") {
                pick = Pick(t("settings.connectionsPerServer"), conn, conn.indexOf("${s.connectionsPerServer}")) { set { copy(connectionsPerServer = conn[it].toUInt()) } }
            }
            val atOnce = (1..10).map { "$it" }
            Item(t("settings.atOnce"), "${s.downloadsAtOnce}") {
                pick = Pick(t("settings.atOnce"), atOnce, s.downloadsAtOnce.toInt() - 1) { set { copy(downloadsAtOnce = (it + 1).toUInt()) } }
            }
            Item(t("settings.speedLimit"), s.speedLimit?.let { speedText(it) } ?: t("settings.none")) { limit = true }
            val retries = (0..10).map { "$it" }
            Item(t("settings.retries"), "${s.retries}") {
                pick = Pick(t("settings.retries"), retries, s.retries.toInt()) { set { copy(retries = it.toUInt()) } }
            }
            val exists = listOf(WhenFileExists.ASK to t("settings.ask"), WhenFileExists.KEEP_BOTH to t("settings.keepBoth"), WhenFileExists.SKIP to t("settings.skip"), WhenFileExists.REPLACE to t("settings.replace"))
            Item(t("settings.whenExists"), exists.first { it.first == s.whenFileExists }.second) {
                pick = Pick(t("settings.whenExists"), exists.map { it.second }, exists.indexOfFirst { it.first == s.whenFileExists }) { set { copy(whenFileExists = exists[it].first) } }
            }
            Group(t("settings.group.files"))
            Toggle(t("settings.checksum"), t("settings.checksumLine"), s.lookForChecksumFiles) { set { copy(lookForChecksumFiles = it) } }
            Toggle(t("settings.serverDate"), t("settings.serverDateLine"), s.keepServerDate) { set { copy(keepServerDate = it) } }
            Toggle(t("settings.thumbnails"), t("settings.thumbnailsLine"), thumbnails) { model.setShowThumbnails(it) }
            Group(t("settings.group.notifications"))
            if (!notificationsOn) Item(t("settings.notificationsOff"), t("settings.notificationsOffLine")) {
                model.ctx.startActivity(com.herbertcisneros.herbsdownloadmanager.notificationSettingsIntent(model.ctx))
            }
            Toggle(t("settings.notifyFinished"), t("settings.notifyFinishedLine"), s.notifyWhenFinished) { set { copy(notifyWhenFinished = it) } }
            Toggle(t("settings.vpn"), t("settings.vpnLine"), checkVpn) { model.setCheckVpn(it) }
            Group(t("settings.group.streams"))
            val qNames = listOf(t("settings.highest")) + qualities.map { "${it}p" }
            Item(t("settings.videoQuality"), s.streamQuality?.let { "${it}p" } ?: t("settings.highest")) {
                pick = Pick(t("settings.videoQuality"), qNames, s.streamQuality?.let { qualities.indexOf(it) + 1 } ?: 0) { set { copy(streamQuality = if (it == 0) null else qualities[it - 1]) } }
            }
            val lNames = listOf(t("settings.ownStream")) + languages.map { it.name }
            Item(t("settings.soundLanguage"), s.soundLanguages.firstOrNull()?.let { c -> languages.firstOrNull { it.code == c }?.name ?: c } ?: t("settings.ownStream")) {
                pick = Pick(t("settings.soundLanguage"), lNames, s.soundLanguages.firstOrNull()?.let { c -> languages.indexOfFirst { it.code == c } + 1 } ?: 0) {
                    set { copy(soundLanguages = if (it == 0) emptyList() else listOf(languages[it - 1].code)) }
                }
            }
            val subNames = listOf(t("settings.none"), t("settings.all")) + languages.map { it.name }
            val subNow = when (val f = s.subtitleLanguages.firstOrNull()) { null -> 0; "*" -> 1; else -> languages.indexOfFirst { it.code == f } + 2 }
            Item(t("settings.subtitles"), subNames.getOrElse(subNow) { t("settings.none") }) {
                pick = Pick(t("settings.subtitles"), subNames, subNow) {
                    set { copy(subtitleLanguages = when (it) { 0 -> emptyList(); 1 -> listOf("*"); else -> listOf(languages[it - 2].code) }) }
                }
            }
            Group(t("settings.group.scheduler"))
            Item(t("settings.startQueue"), s.scheduleStart?.let { clock(it) } ?: t("settings.off")) { time = t("settings.startQueue") to { v -> set { copy(scheduleStart = v) } } }
            Item(t("settings.stopQueue"), s.scheduleStop?.let { clock(it) } ?: t("settings.off")) { time = t("settings.stopQueue") to { v -> set { copy(scheduleStop = v) } } }
            Item(t("settings.days"), dayText(s.scheduleDays)) { days = true }
            Group(t("settings.group.signIns"))
            Item(t("settings.signIns"), t("settings.signInsLine")) { ui.go(Screen.SignIns) }
            Item(t("settings.serverLimits"), hostLimitsText(model.core.hostLimits()).summary) { hosts = true }
            Group(t("settings.group.network"))
            Toggle(t("settings.onlyWifi"), t("settings.onlyWifiLine"), onlyWifi) { model.setOnlyWifi(it) }
            BrowserGroup(ui)
        }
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
            confirmButton = { TextButton(colors = mainTextButton(), onClick = { pick = null }) { Text(t("common.cancel")) } },
        )
    }
    if (limit) {
        var mb by remember { mutableStateOf(s.speedLimit?.let { (it / 1_000_000uL).toString() } ?: "") }
        TopAlertDialog(
            onDismissRequest = { limit = false }, title = { Text(t("settings.speedLimit")) },
            text = {
                OutlinedTextField(mb, { mb = it.filter(Char::isDigit) }, label = { Text(t("settings.speedLimitBlank")) }, singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))
            },
            dismissButton = { TextButton(onClick = { limit = false }) { Text(t("common.cancel")) } },
            confirmButton = { Button(onClick = { set { copy(speedLimit = mb.toULongOrNull()?.takeIf { it > 0u }?.let { it * 1_000_000uL }) }; limit = false }) { Text(t("settings.set")) } },
        )
    }
    time?.let { (title, apply) ->
        val state = rememberTimePickerState()
        TopAlertDialog(
            onDismissRequest = { time = null }, title = { Text(title) }, text = { TimePicker(state) },
            dismissButton = { Row { TextButton(onClick = { apply(null); time = null }) { Text(t("settings.off")) }; TextButton(onClick = { time = null }) { Text(t("common.cancel")) } } },
            confirmButton = { Button(onClick = { apply((state.hour * 60 + state.minute).toUInt()); time = null }) { Text(t("settings.set")) } },
        )
    }
    if (days) {
        val on = remember { mutableStateListOf<Boolean>().apply { addAll(s.scheduleDays.ifEmpty { List(7) { true } }) } }
        TopAlertDialog(
            onDismissRequest = { days = false }, title = { Text(t("settings.days")) },
            text = {
                Column {
                    dayNames().forEachIndexed { i, d ->
                        Row(Modifier.fillMaxWidth().clickable { on[i] = !on[i] }, verticalAlignment = Alignment.CenterVertically) {
                            Checkbox(on[i], { on[i] = it }, Modifier.semanticsLabel(d)); Text(d)
                        }
                    }
                }
            },
            dismissButton = { TextButton(onClick = { days = false }) { Text(t("common.cancel")) } },
            confirmButton = { Button(onClick = { set { copy(scheduleDays = on.toList()) }; days = false }) { Text(t("settings.set")) } },
        )
    }
    if (hosts) {
        val limits = hostLimitsText(model.core.hostLimits())
        Question(t("settings.serverLimits"), limits.detail.ifEmpty { limits.summary }, t("settings.forget"), onDismiss = { hosts = false }) { model.core.forgetHostLimits(); hosts = false }
    }
    problem?.let { p -> Notice(t("settings.cantSaveThere"), p) { problem = null } }
}

private fun dayNames() = listOf(
    t("settings.day.monday"), t("settings.day.tuesday"), t("settings.day.wednesday"), t("settings.day.thursday"),
    t("settings.day.friday"), t("settings.day.saturday"), t("settings.day.sunday"),
)

private fun clock(minutes: UInt) = "%d:%02d".format((minutes / 60u).toInt(), (minutes % 60u).toInt())

private fun dayText(days: List<Boolean>): String = when {
    days.isEmpty() || days.all { it } -> t("settings.everyDay")
    days.none { it } -> t("settings.noDay")
    else -> dayNames().filterIndexed { i, _ -> days.getOrElse(i) { false } }.joinToString { it.take(3) }
}

/** Where each group's title sits in Settings' list (its scrolled content), by title. */
private val LocalGroupTops = androidx.compose.runtime.compositionLocalOf<MutableMap<String, Int>?> { null }

@Composable
private fun Group(title: String) {
    val tops = LocalGroupTops.current
    Text(title, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary,
         modifier = Modifier.onGloballyPositioned { tops?.set(title, it.positionInParent().y.toInt()) }.padding(start = 16.dp, top = 20.dp, bottom = 4.dp))
}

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
    var protect by remember { mutableStateOf(false) }
    val locked = store == com.herbertcisneros.herbsdownloadmanager.core.SignInStore.LOCKED
    val hasPassword = locked || store == com.herbertcisneros.herbsdownloadmanager.core.SignInStore.UNLOCKED
    val subtitle = when {
        locked -> t("settings.locked")
        rows.isEmpty() -> t("settings.noneYet")
        else -> if (rows.all { it.encrypted }) tn("settings.signIns.savedEncrypted", rows.size) else tn("settings.signIns.saved", rows.size)
    }
    TabScaffold(ui, t("settings.signIns"), subtitle, foot = {
        CommandRow {
            // The first login added asks how to keep them (browse-more.png): never a web page's password.
            Command(Icons.Outlined.PersonAdd, t("settings.add"), !locked) {
                if (store == com.herbertcisneros.herbsdownloadmanager.core.SignInStore.NOT_CHOSEN) protect = true
                else edit = com.herbertcisneros.herbsdownloadmanager.core.NewSignIn("", "", "", "", "")
            }
            if (locked) Command(Icons.Outlined.LockOpen, t("settings.unlock")) { unlock = true }
            else Command(Icons.Outlined.Lock, t("settings.lock"), hasPassword) { core.lockSignIns(); version++ }
            Command(Icons.Outlined.Key, if (hasPassword) t("settings.changeAdmin.action") else t("settings.adminPassword")) { password = true }
        }
    }) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            if (!locked && rows.isEmpty()) {
                EmptyPlaces(Icons.Outlined.Key, t("settings.noSignIns"),
                            t("settings.noSignInsLine"))
                return@Column
            }
            // Locking or unlocking starts at the top again: the list would keep its first row there, the explanation above it.
            LazyColumn(Modifier.testTag("sign-ins"), state = rememberSaveable(locked, saver = androidx.compose.foundation.lazy.LazyListState.Saver) { androidx.compose.foundation.lazy.LazyListState() }) {
                // Whole, and scrolling with the sign-ins: above the list, large text left them no room in a short window.
                if (locked) item { Secondary(t("settings.signInsLocked"), Modifier.padding(16.dp), lines = Int.MAX_VALUE) }
                items(rows, key = { it.site }) { r ->
                    ListItem(
                        leadingContent = { LetterTile(r.site.take(1).uppercase()) },
                        // At the largest text on a narrow phone the site's name breaks only after its dots and
                        // dashes ("example.co" / "m" before), and the line under it between its parts, the "·" kept
                        // with the part after it ("someone · for" / "downloads ·" before; the Designer on #147).
                        headlineContent = { FileName(r.site) },
                        supportingContent = {
                            val from = if (r.site in com.herbertcisneros.herbsdownloadmanager.browser.BrowserSettings.fromBrowse(core.let { ui.model.ctx })) t("settings.savedFromBrowse") else t("settings.forDownloads")
                            // A row of parts (ListItem measures intrinsics, which PartsText's BoxWithConstraints
                            // can't give): each "·" goes with the part after it, as in the downloads list.
                            androidx.compose.foundation.layout.FlowRow(horizontalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(4.dp)) {
                                // How they are kept only where the title line doesn't say it ("4 saved, encrypted").
                                val kept = if (rows.all { it.encrypted }) "" else if (r.encrypted) t("settings.encrypted") else t("settings.plainText")
                                listOf(r.user, from, kept).filter { it.isNotEmpty() }
                                    .forEachIndexed { i, part -> Text(if (i == 0) part else "·\u00A0$part") }
                            }
                        },
                        // ✎ edits or deletes it (settings-browser-more.png), as tapping the row does.
                        trailingContent = {
                            TipButton(Icons.Outlined.Edit, t("settings.signIn.editLabel", "site" to r.site), t("settings.signIn.editTip"), enabled = !locked) {
                                edit = com.herbertcisneros.herbsdownloadmanager.core.NewSignIn(r.site, r.user, r.password.orEmpty(), r.cookies.orEmpty(), r.referer)
                            }
                        },
                        modifier = Modifier.clickable(enabled = !locked) {
                            edit = com.herbertcisneros.herbsdownloadmanager.core.NewSignIn(r.site, r.user, r.password.orEmpty(), r.cookies.orEmpty(), r.referer)
                        },
                    )
                }
                item { Secondary(t("settings.signInsHint"), Modifier.padding(16.dp), lines = Int.MAX_VALUE) }
            }
        }
    }
    edit?.let { e ->
        SignInForm(e, onDismiss = { edit = null }, onDelete = if (e.site.isEmpty()) null else ({ edit = null; delete = e.site })) { s ->
            try { core.saveSignIn(s); version++; null } catch (x: com.herbertcisneros.herbsdownloadmanager.core.CoreException) { x.text() }
        }
    }
    delete?.let { site ->
        Question(t("settings.deleteSignIn.title", "site" to site), t("settings.deleteSignIn.text"), t("common.delete"), onDismiss = { delete = null }) {
            runCatching { core.deleteSignIn(site) }; delete = null; version++
        }
    }
    if (unlock) PasswordForm(t("settings.unlockSignIns"), t("settings.enterAdminPassword"), listOf(t("settings.adminPassword")), t("settings.unlock"), { unlock = false }) { (p) ->
        if (core.unlockSignIns(p)) { version++; null } else t("settings.wrongPassword")
    }
    if (password) AdminPasswordForm(core, hasPassword) { password = false; version++ }
    if (protect) {
        val add = { protect = false; version++; edit = com.herbertcisneros.herbsdownloadmanager.core.NewSignIn("", "", "", "", "") }
        PasswordForm(
            t("settings.protect.title"), t("settings.protect.text"), listOf(t("settings.adminPassword"), t("settings.protect.repeat")),
            t("settings.protect.create"), { protect = false },
            // Its words in line with the fields above it.
            extra = {
                TextButton(onClick = { runCatching { core.storeSignInsAsPlainText() }; add() },
                    contentPadding = androidx.compose.foundation.layout.PaddingValues(vertical = 8.dp)) { Text(t("settings.protect.plain")) }
            },
        ) { (new, again) ->
            when {
                new != again -> t("settings.passwordsDontMatch")
                else -> try { core.createAdminPassword(new); add(); null } catch (e: com.herbertcisneros.herbsdownloadmanager.core.CoreException) { e.text() }
            }
        }
    }
}

@Composable
private fun SignInForm(
    initial: com.herbertcisneros.herbsdownloadmanager.core.NewSignIn, onDismiss: () -> Unit, onDelete: (() -> Unit)?,
    save: (com.herbertcisneros.herbsdownloadmanager.core.NewSignIn) -> String?,
) {
    var site by remember { mutableStateOf(initial.site) }
    var user by remember { mutableStateOf(initial.user) }
    var pass by remember { mutableStateOf(initial.password) }
    var cookies by remember { mutableStateOf(initial.cookies) }
    var referer by remember { mutableStateOf(initial.referer) }
    var problem by remember { mutableStateOf<String?>(null) }
    TopAlertDialog(
        onDismissRequest = onDismiss, title = { Text(if (initial.site.isEmpty()) t("settings.signIn.add") else t("settings.signIn.edit")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                val wide = Modifier.fillMaxWidth()
                OutlinedTextField(site, { site = it }, label = { Text(t("settings.signIn.site")) }, singleLine = true, modifier = wide)
                OutlinedTextField(user, { user = it }, label = { Text(t("settings.signIn.user")) }, singleLine = true, modifier = wide)
                OutlinedTextField(pass, { pass = it }, label = { Text(t("settings.signIn.password")) }, singleLine = true, visualTransformation = PasswordVisualTransformation(), modifier = wide)
                OutlinedTextField(cookies, { cookies = it }, label = { Text(t("settings.signIn.cookies")) }, modifier = wide)
                OutlinedTextField(referer, { referer = it }, label = { Text(t("settings.signIn.referer")) }, singleLine = true, modifier = wide)
                problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            }
        },
        // Delete · Cancel · Save when editing one (settings-browser-more.png).
        dismissButton = {
            Row {
                onDelete?.let { TextButton(onClick = it) { Text(t("common.delete")) } }
                TextButton(onClick = onDismiss) { Text(t("common.cancel")) }
            }
        },
        confirmButton = {
            Button(onClick = { problem = save(com.herbertcisneros.herbsdownloadmanager.core.NewSignIn(site.trim(), user, pass, cookies, referer)); if (problem == null) onDismiss() }, enabled = site.isNotBlank()) { Text(t("common.save")) }
        },
    )
}

/** Fields of passwords; `apply` gets them in order and returns why it can't, or null when done. */
@Composable
private fun PasswordForm(
    title: String, text: String, labels: List<String>, action: String, onDismiss: () -> Unit,
    extra: (@Composable () -> Unit)? = null, apply: (List<String>) -> String?,
) {
    val values = remember { mutableStateListOf<String>().apply { repeat(labels.size) { add("") } } }
    var problem by remember { mutableStateOf<String?>(null) }
    TopAlertDialog(
        onDismissRequest = onDismiss, title = { Text(title) },
        text = {
            Column {
                Text(text)
                labels.forEachIndexed { i, l ->
                    OutlinedTextField(values[i], { values[i] = it; problem = null }, label = { Text(l) }, singleLine = true, visualTransformation = PasswordVisualTransformation(),
                        modifier = Modifier.fillMaxWidth())
                }
                problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                extra?.invoke()
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(t("common.cancel")) } },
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
            t("settings.removeAdmin.title"),
            t("settings.removeAdmin.text"),
            t("settings.removeAdmin.action"), onDismiss = { removing = false; onDone() },
        ) {
            runCatching { core.changeAdminPassword("") }
            removing = false
            onDone()
        }
        return
    }
    if (modifying) {
        PasswordForm(
            t("settings.changeAdmin.title"),
            t("settings.changeAdmin.text"),
            listOf(t("settings.currentPassword"), t("settings.newPasswordBlank"), t("settings.confirmPassword")), t("settings.changeAdmin.action"), onDone,
        ) { (old, new, confirm) ->
            when {
                new != confirm -> t("settings.passwordsDontMatch")
                !core.unlockSignIns(old) -> t("settings.currentPasswordWrong")
                new.isEmpty() -> { removing = true; "" }
                else -> try { core.changeAdminPassword(new); null } catch (e: com.herbertcisneros.herbsdownloadmanager.core.CoreException) { e.text() }
            }
        }
    } else {
        PasswordForm(
            t("settings.createAdmin.title"),
            t("settings.createAdmin.text"),
            listOf(t("settings.newPassword8"), t("settings.confirmPassword")), t("settings.createAdmin.action"), onDone,
        ) { (new, confirm) ->
            when {
                new != confirm -> t("settings.passwordsDontMatch")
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
    Group(t("settings.group.browser"))
    Item(t("settings.searchEngine"), engine) { pickEngine = true }
    Item(t("settings.textSize"), if (size == 100) t("settings.textSizeDefault") else "$size%") { sizing = true }
    // Passwords on pages are the phone's password manager's (Android's autofill service), never the app's own.
    Item(t("settings.passwords"), t("settings.passwordsLine")) { openAutofillSettings(ctx) }
    // Its value, as every row shows (settings-browser.png): how many sites have answers.
    val answered = remember { com.herbertcisneros.herbsdownloadmanager.browser.SitePermissions.all(ctx).size }
    Item(t("settings.sitePermissions"), if (answered == 0) t("settings.noSiteAsked") else tn("settings.answers", answered)) { ui.go(Screen.SitePermissions) }
    Toggle(t("settings.httpsOnly"), t("settings.httpsOnlyLine"), https) { https = it; B.setHttpsOnly(ctx, it) }
    Item(t("settings.deleteBrowsingData"), t("settings.deleteBrowsingDataLine")) { deleting = true }

    if (pickEngine) TopAlertDialog(
        onDismissRequest = { pickEngine = false }, title = { Text(t("settings.searchEngine")) },
        text = {
            Column {
                Secondary(t("settings.searchEngineLine"), Modifier.padding(bottom = 8.dp), lines = Int.MAX_VALUE)
                for ((name, _) in B.engines) Choice(name, null, name == engine) { engine = name; B.setEngine(ctx, name); pickEngine = false }
            }
        },
        confirmButton = { TextButton(colors = mainTextButton(), onClick = { pickEngine = false }) { Text(t("common.cancel")) } },
    )
    if (sizing) {
        var now by remember { mutableStateOf(size.toFloat()) }
        TopAlertDialog(
            onDismissRequest = { sizing = false }, title = { Text(t("settings.textSize")) },
            text = {
                Column {
                    Text(t("settings.textSizeSample"), fontSize = (16 * now / 100).sp)
                    Text("${now.toInt()}%", Modifier.padding(top = 12.dp), style = MaterialTheme.typography.labelLarge)
                    androidx.compose.material3.Slider(now, { now = (it / 10).roundToInt() * 10f; B.setTextSize(ctx, now.toInt()) }, valueRange = 50f..200f,
                        modifier = Modifier.testTag("text-size"))
                    Text(t("settings.textSizeNote"), style = MaterialTheme.typography.bodySmall)
                }
            },
            dismissButton = { TextButton(onClick = { now = 100f; B.setTextSize(ctx, 100) }) { Text(t("settings.asThePhones")) } },
            confirmButton = { Button(onClick = { size = now.toInt(); B.setTextSize(ctx, size); sizing = false }) { Text(t("common.done")) } },
        )
    }
    if (deleting) DeleteBrowsingData(ui) { deleting = false }
}

/** A choice dialog's Cancel in the main text colour, as Delete's and Clear's (one look for every question). */
@Composable
private fun mainTextButton() = androidx.compose.material3.ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.onSurface)

/** Delete Browsing Data [95]: what to delete, each with what it means; can't be undone, so it asks (Cancel the default). */
@Composable
private fun DeleteBrowsingData(ui: Ui, onDone: () -> Unit) {
    var cookies by remember { mutableStateOf(true) }
    var cache by remember { mutableStateOf(true) }
    var tabs by remember { mutableStateOf(false) }
    var permissions by remember { mutableStateOf(false) }
    var languages by remember { mutableStateOf(false) }
    val open = ui.tabs.count { it.root is Screen.Web && (it.root as Screen.Web).incognito.not() }
    // The sizes [95]: what the cache frees and the languages kept (each line as before until it's known, or when 0).
    val ctx = ui.model.ctx
    var cacheBytes by remember { mutableStateOf(0L) }
    var kept by remember { mutableStateOf<List<org.mozilla.geckoview.TranslationsController.RuntimeTranslation.LanguageModel>>(emptyList()) }
    LaunchedEffect(Unit) {
        cacheBytes = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { runCatching { browserCacheSize(ctx) }.getOrDefault(0L) }
        // Gecko answers only on a thread with a Handler: the main one (the effect may resume on another).
        kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Main) {
            runCatching {
                com.herbertcisneros.herbsdownloadmanager.browser.Gecko.start(ctx)
                keptLanguages().accept({ kept = it.orEmpty() }, { kept = emptyList() })
            }.onFailure { android.util.Log.w("HDMBROWSE", "the kept languages' sizes are unknown", it) }
        }
    }
    TopAlertDialog(
        onDismissRequest = onDone, title = { Text(t("settings.deleteBrowsing.title")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                // What stays, under the title (settings-browser.svg), then the choices.
                Text(t("settings.dataStays"), Modifier.padding(bottom = 8.dp))
                // Each box on the text's edge: the checkbox's own 12 dp of touch room hangs out to the left.
                @Composable fun box(on: Boolean, title: String, line: String, set: (Boolean) -> Unit) =
                    Row(Modifier.fillMaxWidth().clickable { set(!on) }.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        androidx.compose.material3.Checkbox(on, set, Modifier.offset(x = (-12).dp))
                        Column(Modifier.offset(x = (-8).dp)) { Text(title); Secondary(line) }
                    }
                box(cookies, t("settings.cookiesAndSiteData"), t("settings.cookiesLine")) { cookies = it }
                box(cache, t("settings.cachedFiles"),
                    if (cacheBytes > 0) t("browserData.frees", "size" to sizeText(cacheBytes)) else t("settings.cachedLine")) { cache = it }
                box(tabs, t("settings.openTabsTitle"), tn("settings.openTabs", open)) { tabs = it }
                box(permissions, t("settings.sitePermissions"), t("settings.permissionsLine")) { permissions = it }
                box(languages, t("settings.translationLanguages"),
                    if (kept.isEmpty()) t("settings.translationLine")
                    else t("browserData.languages", "languages" to kept.joinToString(", ") { it.language?.localizedDisplayName ?: it.language?.code.orEmpty() },
                           "size" to sizeText(kept.sumOf { it.size }))) { languages = it }
            }
        },
        dismissButton = { CancelButton(onDone) },
        // In the main text colour, as Clear History?'s Clear (one look for the two questions).
        confirmButton = { TextButton(modifier = Modifier.testTag("question-action"), colors = androidx.compose.material3.ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.onSurface), onClick = {
            com.herbertcisneros.herbsdownloadmanager.browser.BrowserSettings.deleteData(ui.model.ctx, cookies, cache, permissions, languages)
            if (tabs) ui.closeAll(note = false, webOnly = true)
            ui.model.showNote(t("settings.dataDeleted"))
            onDone()
        }, enabled = cookies || cache || tabs || permissions || languages) { Text(t("browserData.clear")) } },
    )
}

/** Settings ▸ Site permissions [92]: each site answered, with what it was told, and ✕ to forget it (Undo). */
@Composable
fun SitePermissionsScreen(ui: Ui) {
    val ctx = ui.model.ctx
    val P = com.herbertcisneros.herbsdownloadmanager.browser.SitePermissions
    var version by remember { mutableStateOf(0) }
    val sites = remember(version) { P.all(ctx).toSortedMap() }
    TabScaffold(ui, t("settings.sitePermissions"), if (sites.isEmpty()) t("settings.noneYet") else tn("settings.sites", sites.size)) { pad ->
        // (Outside the list: the empty state fills the page.)
        if (sites.isEmpty()) Box(Modifier.padding(pad).fillMaxSize()) {
            EmptyPlaces(Icons.Outlined.Shield, t("settings.noSiteAsked"),
                        t("settings.sitePermissionsEmpty"))
        }
        else LazyColumn(Modifier.padding(pad).fillMaxSize()) {
            items(sites.keys.toList(), key = { it }) { host ->
                ListItem(
                    headlineContent = { Text(host) },
                    supportingContent = { Text(sites[host].orEmpty().entries.joinToString(" · ") { (k, v) -> if (v) t("settings.permissionAllowed", "permission" to k) else t("settings.permissionBlocked", "permission" to k) }) },
                    trailingContent = {
                        TipButton(Icons.Outlined.Close, t("settings.forgetAnswers", "host" to host), t("settings.forgetTip")) {
                            val saved = P.forget(ctx, host)
                            version++
                            if (saved != null) ui.model.showNote(t("settings.forgotten", "host" to host), t("common.undo")) { P.restore(ctx, host, saved); version++ }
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
