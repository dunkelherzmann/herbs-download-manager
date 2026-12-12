package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.runtime.saveable.rememberSaveable
import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.tn
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.draw.alpha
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
import androidx.compose.material3.Icon
import androidx.compose.material.icons.outlined.FolderOpen
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Add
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
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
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
    var dns by remember { mutableStateOf(false) }
    var customDns by remember { mutableStateOf(false) }
    var thenArchive by remember { mutableStateOf(false) }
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
            // Categories (P10) opens its own screen, as Language does.
            val categories by model.categories.collectAsState()
            Item(t("gd3Ui.categories"), tn(if (categories.moveFinished) "gd3Ui.categoriesOn" else "gd3Ui.categoriesOff", categories.list.size)) { ui.go(Screen.Categories) }
            // S27 and S28 (§20, mdm-features P9); Then the archive is dimmed while S27 is off, as on the desktop.
            Toggle(t("unpackUi.whenFinished"), t("unpackUi.whenFinishedLine"), s.unpackOn) { set { copy(unpackOn = it) } }
            ListItem(
                headlineContent = { Text(t("unpackUi.then")) },
                supportingContent = { Text(t(if (s.unpackTrash) "unpackUi.toTrash" else "unpackUi.stays")) },
                modifier = Modifier.clickable(enabled = s.unpackOn) { thenArchive = true }.alpha(if (s.unpackOn) 1f else 0.38f).testTag("then-archive"),
            )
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
            Group(t("settings.group.servers"))
            Item(t("settings.serverLimits"), hostLimitsText(model.core.hostLimits()).summary) { hosts = true }
            Group(t("settings.group.network"))
            Toggle(t("settings.onlyWifi"), t("settings.onlyWifiLine"), onlyWifi) { model.setOnlyWifi(it) }
            Item(t("settings.secureDns"), dnsName(s.secureDns)) { dns = true }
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
    // Secure DNS (S24, §9.3): its choices, Off's line saying what Android's Private DNS already does.
    if (dns) TopAlertDialog(
        onDismissRequest = { dns = false }, title = { Text(t("settings.secureDns")) },
        text = {
            Column {
                for (key in DNS_KEYS) {
                    val custom = key == "custom"
                    val chosen = if (custom) s.secureDns.startsWith("http") else s.secureDns == key
                    Choice(dnsName(key), if (key == "off") t("settings.dnsOffLine") else null, chosen) {
                        dns = false
                        if (custom) customDns = true else set { copy(secureDns = key) }
                    }
                }
            }
        },
        confirmButton = { TextButton(colors = mainTextButton(), onClick = { dns = false }) { Text(t("common.cancel")) } },
    )
    // Then the archive (S28): Stays, or Goes to the trash with its line.
    if (thenArchive) TopAlertDialog(
        onDismissRequest = { thenArchive = false }, title = { Text(t("unpackUi.then")) },
        text = {
            Column {
                Choice(t("unpackUi.stays"), t("unpackUi.staysLine"), !s.unpackTrash) { thenArchive = false; set { copy(unpackTrash = false) } }
                Choice(t("unpackUi.toTrash"), t("unpackUi.toTrashLine"), s.unpackTrash) { thenArchive = false; set { copy(unpackTrash = true) } }
            }
        },
        confirmButton = { TextButton(colors = mainTextButton(), onClick = { thenArchive = false }) { Text(t("common.cancel")) } },
    )
    if (customDns) CustomDns(s.secureDns.takeIf { it.startsWith("http") } ?: "", onDone = { customDns = false }) { key -> set { copy(secureDns = key) } }
}

/** Secure DNS's choices as kept (`custom` stands for an address). */
private val DNS_KEYS = listOf("off", "cloudflare", "google", "quad9", "custom")

/** A Secure DNS setting's name: "Off", "Cloudflare (1.1.1.1)", or a custom address's host. */
private fun dnsName(key: String): String = when (key) {
    "off" -> t("settings.off")
    "cloudflare" -> t("dns.cloudflare")
    "google" -> t("dns.google")
    "quad9" -> t("dns.quad9")
    "custom" -> t("dns.custom")
    else -> runCatching { java.net.URI(key).host }.getOrNull() ?: key
}

/**
 * Custom secure DNS: an address checked with one lookup before it is kept; one that can't be reached turns the field
 * red with why under it, and Secure DNS stays Off.
 */
@Composable
private fun CustomDns(start: String, onDone: () -> Unit, keep: (String) -> Unit) {
    var address by remember { mutableStateOf(start) }
    var error by remember { mutableStateOf<String?>(null) }
    var checking by remember { mutableStateOf(false) }
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    TopAlertDialog(
        onDismissRequest = onDone, title = { Text(t("settings.dnsCustomTitle")) },
        text = {
            OutlinedTextField(
                address, { address = it; error = null }, label = { Text(t("settings.dnsAddress")) },
                isError = error != null, supportingText = error?.let { e -> { Text(e) } }, enabled = !checking,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                modifier = androidx.compose.ui.Modifier.fillMaxWidth(),
            )
        },
        dismissButton = { TextButton(colors = mainTextButton(), onClick = onDone) { Text(t("common.cancel")) } },
        confirmButton = {
            Button(enabled = !checking && address.isNotBlank(), onClick = {
                checking = true
                scope.launch {
                    val result = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                        runCatching { com.herbertcisneros.herbsdownloadmanager.core.checkSecureDns(address.trim()) }
                    }
                    checking = false
                    result.onSuccess { keep(it); onDone() }.onFailure { e ->
                        keep("off")
                        error = (e as? com.herbertcisneros.herbsdownloadmanager.core.CoreException)?.text() ?: e.message
                    }
                }
            }) { Text(t("common.ok")) }
        },
    )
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

/**
 * Settings ▸ Categories (P11): Auto-categorize downloads (S31), each category over its folder (and websites) in the
 * list's order, Other last, and New category at the foot.
 */
@Composable
fun CategoriesScreen(ui: Ui) {
    val model = ui.model
    val c by model.categories.collectAsState()
    TabScaffold(ui, t("gd3Ui.categories"), foot = {
        CommandRow { Command(Icons.Outlined.Add, t("gd3Ui.newCategory")) { ui.go(Screen.Category(null)) } }
    }) { pad ->
        Column(Modifier.padding(pad).fillMaxSize().verticalScroll(rememberScrollState())) {
            Toggle(t("gd3Ui.autoCategorize"), t("gd3Ui.autoCategorizeLine"), c.moveFinished) { model.setAutoCategorize(it) }
            for (cat in c.list) {
                val line = listOf(folderName(cat.folderShown)) + cat.sites.take(2)
                ListItem(
                    headlineContent = { Text(cat.name) },
                    supportingContent = { Text(line.joinToString(" · ")) },
                    modifier = Modifier.testTag("cat:${cat.key}").clickable { ui.go(Screen.Category(cat.key)) },
                )
            }
            ListItem(
                headlineContent = { Text(com.herbertcisneros.herbsdownloadmanager.core.categoryName("other")) },
                supportingContent = { Text(t("gd3Ui.otherLine", "folder" to folderName(model.categoryBase()))) },
                modifier = Modifier.testTag("cat:other"),
            )
        }
    }
}

/**
 * A category's screen (P12): Name, Folder, File types, Websites; each change applies at once, the name once it's done
 * (focus leaves it, Done, or the screen closes), and a name in use is said in red as it's typed. A type another
 * category has turns File types red and stays there (P13). Delete category only for one of one's own.
 */
@Composable
fun CategoryScreen(ui: Ui, start: String?) {
    val model = ui.model
    val all by model.categories.collectAsState()
    var key by remember { mutableStateOf(start) }
    val cat = all.list.firstOrNull { it.key == key }
    var name by remember { mutableStateOf(cat?.name.orEmpty()) }
    var types by remember { mutableStateOf(cat?.types?.joinToString(" ").orEmpty()) }
    var sites by remember { mutableStateOf(cat?.sites?.joinToString(" ").orEmpty()) }
    var taken by remember { mutableStateOf<String?>(null) }
    var nameTaken by remember { mutableStateOf(false) }
    var delete by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val builtin = cat?.builtin == true
    fun save(folder: String? = cat?.folder) {
        if (key == null && name.isBlank()) return
        val r = model.saveCategory(key, name, folder, types, sites)
        nameTaken = r.nameTaken
        if (r.key.isNotEmpty()) key = r.key
        taken = r.taken.takeIf { it.isNotEmpty() }?.let { list ->
            tn("gd3Ui.typeTaken", list.size, "types" to list.joinToString(", ") { it.fileType }, "category" to list.first().category)
        }
    }
    // The name is saved once it's done, not letter by letter: each letter saved left a stray category ("Musi").
    var nameEdited by remember { mutableStateOf(false) }
    fun commitName() {
        if (!nameEdited) return
        nameEdited = false
        save()
    }
    val latestCommit = rememberUpdatedState { commitName() }
    DisposableEffect(Unit) { onDispose { latestCommit.value() } }
    val folder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        val path = uri?.let { treeUriToPath(it) } ?: return@rememberLauncherForActivityResult
        if (canWriteIn(path)) save(path) else problem = t("settings.folderNotAllowed", "folder" to folderName(path))
    }
    TabScaffold(ui, if (key == null) t("gd3Ui.newCategory") else cat?.name ?: name, foot = {
        if (cat != null && !builtin) CommandRow { Command(Icons.Outlined.Delete, t("gd3Ui.deleteCategory")) { delete = true } }
    }) { pad ->
        Column(Modifier.padding(pad).fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp)) {
            OutlinedTextField(
                name, { name = it; nameEdited = true; nameTaken = model.core.categoryNameTaken(key, it) },
                label = { Text(t("gd3Ui.name")) }, singleLine = true, enabled = !builtin,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { commitName() }),
                isError = nameTaken, supportingText = when {
                    nameTaken -> { { Text(t("gd3Ui.nameTaken", "name" to name.trim())) } }
                    builtin -> { { Text(t("gd3Ui.nameBuiltIn")) } }
                    else -> null
                },
                modifier = Modifier.fillMaxWidth().testTag("cat-name").onFocusChanged { if (!it.isFocused) commitName() },
            )
            // A new one is made once it has a free name: from then on the rest can be filled in.
            val named = key != null || (name.isNotBlank() && !nameTaken)
            ValueRow(t("gd3Ui.folder"), cat?.let { folderName(it.folderShown) } ?: "${folderName(model.categoryBase())}/${name.trim()}",
                Modifier.clickable(enabled = named, role = Role.Button) { folder.launch(null) }.alpha(if (named) 1f else 0.38f).testTag("cat-folder"),
            ) { Icon(Icons.Outlined.FolderOpen, contentDescription = null) }
            OutlinedTextField(
                types, { types = it; save() }, label = { Text(t("gd3Ui.fileTypes")) }, enabled = named,
                isError = taken != null, supportingText = { Text(taken ?: t("gd3Ui.fileTypesLine")) },
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp).testTag("cat-types"),
            )
            OutlinedTextField(
                sites, { sites = it; save() }, label = { Text(t("gd3Ui.websites")) }, enabled = named,
                supportingText = { Text(t("gd3Ui.websitesLine")) },
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp).testTag("cat-sites"),
            )
        }
    }
    if (delete && cat != null) Question(t("gd3Ui.deleteTitle", "name" to cat.name), t("gd3Ui.deleteBody"), t("gd3Ui.delete"), onDismiss = { delete = false }) {
        delete = false
        nameEdited = false
        model.deleteCategory(cat.key)
        ui.back()
    }
    problem?.let { p -> Notice(t("sheets.cantSaveThere"), p) { problem = null } }
}
