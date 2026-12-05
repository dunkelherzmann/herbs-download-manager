package com.herbertcisneros.herbsdownloadmanager.ui

import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.tn

import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.List
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.Inbox
import androidx.compose.material.icons.outlined.MoveToInbox
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.isRunning

/**
 * Tabs (layout.md [55, 96]): every tab in order, Downloads first, with a Tabs | Incognito switch at the top, Close All
 * and New Tab (Leave and New Incognito Tab in the Incognito section) over the button row. A tap shows a tab; ✕ closes
 * it with Undo. The page takes the violet tint while the Incognito section has tabs.
 */
@Composable
fun TabsScreen(ui: Ui) {
    val shownIncognito = (ui.screen as? Screen.Web)?.incognito == true
    var incognito by remember { mutableStateOf(shownIncognito) }
    val normal = ui.tabs.filter { (it.root as? Screen.Web)?.incognito != true }
    val private = ui.tabs.filter { (it.root as? Screen.Web)?.incognito == true }
    val tinted = incognito && private.isNotEmpty()
    // The bars take the incognito tint; the list keeps the theme's colours (tabs.png).
    val listScheme = MaterialTheme.colorScheme
    Incognito(tinted) {
        TabScaffoldTabs(ui, incognito, normal.size, private.size, tinted, onSection = { incognito = it }) { pad ->
            val list = if (incognito) private else normal
            MaterialTheme(colorScheme = listScheme) { Surface(Modifier.padding(pad).fillMaxSize(), color = listScheme.surface) {
            // A current tab's card in the first row stands clear of the band.
            LazyColumn(Modifier.fillMaxSize().testTag("tabs"), contentPadding = PaddingValues(top = 8.dp)) {
                items(list, key = { it.id }) { tab -> TabRow(ui, tab) }
                item {
                    Text(
                        if (incognito) t("tabs.hintIncognito")
                        else t("tabs.hint"),
                        Modifier.fillMaxWidth().padding(24.dp), fontSize = 13.sp, fontStyle = FontStyle.Italic, textAlign = TextAlign.Center,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }}}
}

@Composable
private fun TabScaffoldTabs(
    ui: Ui, incognito: Boolean, normal: Int, private: Int, tinted: Boolean, onSection: (Boolean) -> Unit,
    content: @Composable (PaddingValues) -> Unit,
) {
    androidx.compose.material3.Scaffold(
        topBar = {
            Surface(color = if (tinted) MaterialTheme.colorScheme.surface else bandColor()) {
                Box(Modifier.fillMaxWidth().statusBarsPadding().height(52.dp).padding(horizontal = 12.dp), contentAlignment = Alignment.Center) {
                    // Tabs | Incognito as one two-part switch across the title row [96].
                    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                        SegmentedButton(!incognito, { onSection(false) }, SegmentedButtonDefaults.itemShape(0, 2), icon = {},
                                        modifier = Modifier.semantics { contentDescription = t("tabs.tabsDescription", "n" to normal) }) { Text(t("tabs.tabsCount", "n" to normal)) }
                        SegmentedButton(incognito, { onSection(true) }, SegmentedButtonDefaults.itemShape(1, 2), icon = {},
                                        modifier = Modifier.semantics { contentDescription = t("tabs.incognitoDescription", "n" to private) }.testTag("incognito-section")) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Icon(IncognitoIcon, null, Modifier.size(16.dp)); Spacer(Modifier.width(6.dp)); Text(if (private == 0) t("tabs.incognito") else t("tabs.incognitoCount", "n" to private))
                            }
                        }
                    }
                }
            }
        },
        bottomBar = {
            Surface(color = if (tinted) MaterialTheme.colorScheme.surface else bandColor()) {
                Column(Modifier.navigationBarsPadding()) {
                    Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        if (incognito) {
                            OutlinedButton(onClick = { ui.leaveIncognito() }, enabled = private > 0, modifier = Modifier.height(40.dp),
                                           colors = androidx.compose.material3.ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.onSurface),
                                           border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline)) { Icon(IncognitoIcon, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp)); Text(t("tabs.leave"), fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface) }
                            Spacer(Modifier.weight(1f))
                            // In the violet of the strip (tabs.png, third).
                            Button(onClick = { ui.newTab(incognito = true) }, modifier = Modifier.height(40.dp),
                                   colors = androidx.compose.material3.ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.secondaryContainer,
                                                                                                   contentColor = MaterialTheme.colorScheme.onSecondaryContainer)) {
                                Icon(Icons.Outlined.Add, null, Modifier.size(20.dp)); Spacer(Modifier.width(6.dp)); Text(t("tabs.newIncognitoTab"), fontWeight = FontWeight.Bold)
                            }
                        } else {
                            OutlinedButton(onClick = { ui.closeAll() }, enabled = normal > 1, modifier = Modifier.height(40.dp),
                                           colors = androidx.compose.material3.ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.onSurface),
                                           border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline)) { Icon(Icons.Outlined.Close, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp)); Text(t("tabs.closeAll"), fontWeight = FontWeight.Bold) }
                            Spacer(Modifier.weight(1f))
                            Button(onClick = { ui.newTab() }, modifier = Modifier.height(40.dp)) {
                                Icon(Icons.Outlined.Add, null, Modifier.size(20.dp)); Spacer(Modifier.width(6.dp)); Text(t("tabs.newTab"), fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                    ButtonRow(ui, incognito = tinted)
                }
            }
        },
        snackbarHost = { NoteSnack(ui, Modifier.padding(horizontal = 4.dp)) },
        content = content,
    )
}

/** A tab's row: its kind's icon, its title, a line, ✕ (none on Downloads); the tab in sight tinted, with a bar. */
@Composable
private fun TabRow(ui: Ui, tab: AppTab) {
    val current = tab.id == ui.currentId
    // An incognito tab in sight: a card in the violet tint, light words on it (tabs.png's incognito colours).
    if (current && (tab.root as? Screen.Web)?.incognito == true) MaterialTheme(colorScheme = incognitoScheme()) {
        androidx.compose.runtime.CompositionLocalProvider(androidx.compose.material3.LocalContentColor provides MaterialTheme.colorScheme.onSurface) {
            // The stripe in the card's light words, so it stands out of the violet.
            TabRowContent(ui, tab, current, card = MaterialTheme.colorScheme.secondaryContainer, bar = MaterialTheme.colorScheme.onSecondaryContainer)
        }
    }
    else TabRowContent(ui, tab, current, card = MaterialTheme.colorScheme.secondaryContainer, bar = MaterialTheme.colorScheme.primary)
}

@Composable
private fun TabRowContent(ui: Ui, tab: AppTab, current: Boolean, card: Color, bar: Color) {
    val (icon, title, line) = describe(ui, tab)
    Row(
        Modifier.fillMaxWidth().height(64.dp).padding(horizontal = 12.dp, vertical = 2.dp)
            .background(if (current) card else Color.Transparent, RoundedCornerShape(12.dp))
            .clickable { ui.switchTo(tab.id) }
            .semantics { if (current) stateDescription = t("tabs.currentTab") }
            .testTag("tab:$title"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(4.dp).fillMaxHeight().padding(vertical = 10.dp).background(if (current) bar else Color.Transparent, RoundedCornerShape(2.dp)))
        Spacer(Modifier.width(10.dp))
        // On a grey tile (tabs.svg): a page its site's letter, incognito too; other tabs their kind's icon.
        val site = (tab.root as? Screen.Web)?.let { w ->
            Uri.parse(Browser.pages[w.page]?.url ?: tab.savedUrl).host?.removePrefix("www.")?.takeIf { it.isNotEmpty() }
        }
        Box(Modifier.size(28.dp).background(MaterialTheme.colorScheme.surfaceContainerHighest, RoundedCornerShape(8.dp)), contentAlignment = Alignment.Center) {
            if (site != null) Text(site.take(1).uppercase(), fontSize = 13.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurfaceVariant)
            else Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(title, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (line.isNotEmpty()) Text(line, fontSize = 12.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (tab.id != 0L) TipButton(Icons.Outlined.Close, t("tabs.close.label", "title" to title), t("tabs.close.tip", "title" to title)) { ui.close(tab.id) }
        else Spacer(Modifier.width(48.dp))
    }
}

/** A tab's icon, title and line in Tabs [97]. */
@Composable
private fun describe(ui: Ui, tab: AppTab): Triple<ImageVector, String, String> {
    val rows by ui.model.rows.collectAsState()
    return when (val r = tab.root) {
        Screen.Main -> Triple(Icons.Outlined.MoveToInbox, t("tabs.downloads"),
            tn("tabs.downloadCount", rows.size) + rows.count { it.status.isRunning }.let { if (it > 0) " · " + t("tabs.running", "n" to it) else "" })
        Screen.Settings -> Triple(Icons.Outlined.Settings, t("tabs.settings"), when (tab.stack.last()) { Screen.SignIns -> t("tabs.signIns"); Screen.SitePermissions -> t("tabs.sitePermissions"); Screen.Language -> t("languages.title"); else -> tab.settingsGroup })
        Screen.Trash -> Triple(Icons.Outlined.Delete, t("tabs.trash"), "")
        Screen.History -> Triple(Icons.Outlined.History, t("tabs.history"), "")
        Screen.Favorites -> Triple(Icons.Outlined.StarOutline, t("tabs.favorites"), "")
        is Screen.AddLinks -> Triple(Icons.AutoMirrored.Outlined.List, t("tabs.addLinks"), r.from)
        is Screen.Detail -> {
            val row = rows.firstOrNull { it.id == r.id }
            Triple(row?.let { kindIcon(it.kind) } ?: Icons.Outlined.Inbox, row?.name ?: t("tabs.download"),
                   t("tabs.download") + (row?.fraction?.let { " · ${(it * 100).toInt()}%" } ?: ""))
        }
        is Screen.Web -> {
            val page = Browser.pages[r.page]
            val url = page?.url ?: tab.savedUrl
            val host = Uri.parse(url).host.orEmpty()
            val title = (page?.title ?: tab.savedTitle).ifEmpty { host.ifEmpty { t("tabs.newTabTitle") } }
            val found = page?.let { foundCount(it) } ?: 0
            Triple(if (r.incognito) IncognitoIcon else Icons.Outlined.Public, title,
                   listOf(host, if (found > 0) t("tabs.found", "n" to found) else "").filter { it.isNotEmpty() }.joinToString(" · "))
        }
        Screen.SignIns, Screen.SitePermissions, Screen.Language, Screen.Browse -> Triple(Icons.Outlined.Settings, t("tabs.settings"), "")
    }
}
