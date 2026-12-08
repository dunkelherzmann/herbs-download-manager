package com.herbertcisneros.herbsdownloadmanager.ui

import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.tn

import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.material.icons.automirrored.outlined.Logout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.material3.PlainTooltip
import androidx.compose.ui.graphics.vector.path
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
 * Tabs (layout.md [55, 96, 111–115]): one mode at a time. Your pages, or the incognito ones under the violet strip;
 * Downloads isn't a tab (it's the pages' middle slot), so with no page open the list says so. A hold on the tab button switches the mode. Close All and New Tab (Leave and New
 * Incognito Tab in incognito) are circles floating over the list's end, just above the bars. A tap shows a tab; ✕
 * closes it with Undo.
 */
@Composable
fun TabsScreen(ui: Ui) {
    val incognito = ui.tabsIncognito
    val normal = ui.tabs.filter { (it.root as? Screen.Web)?.incognito == false }
    val private = ui.tabs.filter { (it.root as? Screen.Web)?.incognito == true }
    val list = if (incognito) private else normal
    // The bars take the incognito tint; the list keeps the theme's colours (tabs-modes.png).
    val listScheme = MaterialTheme.colorScheme
    IncognitoBars(incognito)
    Incognito(incognito) {
        androidx.compose.material3.Scaffold(
            topBar = {
                if (incognito) Surface(color = MaterialTheme.colorScheme.surface) {
                    Box(Modifier.statusBarsPadding()) { ModeStrip(IncognitoIcon, t("browse.incognito.strip"), Modifier.testTag("incognito-strip")) {} }
                }
                else Box(Modifier.fillMaxWidth().background(listScheme.surface).statusBarsPadding())
            },
            bottomBar = {
                Surface(color = if (incognito) MaterialTheme.colorScheme.surface else bandColor()) {
                    Box(Modifier.navigationBarsPadding()) { ButtonRow(ui, incognito = incognito) }
                }
            },
            containerColor = listScheme.surface,
        ) { pad ->
            MaterialTheme(colorScheme = listScheme) { Box(Modifier.padding(pad).fillMaxSize().background(listScheme.surface)) {
                if (incognito && private.isEmpty()) NoIncognitoTabs()
                else if (!incognito && normal.isEmpty()) NoOpenTabs()
                // The list ends with room under its hint, so its last row scrolls clear of the circles.
                else LazyColumn(Modifier.fillMaxSize().testTag("tabs"), contentPadding = PaddingValues(top = 8.dp, bottom = 72.dp)) {
                    items(list, key = { it.id }) { tab -> TabRow(ui, tab) }
                    item {
                        Text(
                            t(if (incognito) "tabs.hintIncognito" else "tabs.hint"),
                            Modifier.fillMaxWidth().padding(24.dp), fontSize = 13.sp, fontStyle = FontStyle.Italic, textAlign = TextAlign.Center,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                // The circles float just above the bars; a note comes under them and lifts them.
                Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth()) {
                    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        if (incognito) {
                            Circle(LeaveIcon, t("tabs.leave"), t("tabs.leave.tip"), enabled = private.isNotEmpty(), tag = "tabs-leave") { ui.leaveIncognito() }
                            Spacer(Modifier.weight(1f))
                            Circle(Icons.Outlined.Add, t("tabs.newIncognitoTab"), t("tabs.newIncognitoTab.tip"), fill = incognitoScheme().secondaryContainer, tag = "tabs-new-incognito") { ui.newTab(incognito = true) }
                        } else {
                            Circle(CloseAllIcon, t("tabs.closeAll"), t("tabs.closeAll.tip"), enabled = normal.isNotEmpty(), tag = "tabs-close-all") { ui.closeAll() }
                            Spacer(Modifier.weight(1f))
                            Circle(Icons.Outlined.Add, t("tabs.newTab"), t("tabs.newTab.tip"), fill = MaterialTheme.colorScheme.primary, tag = "tabs-new") { ui.newTab() }
                        }
                    }
                    NoteSnack(ui, Modifier.padding(horizontal = 4.dp))
                }
            }}
        }
    }
}

/** No page open (tabs-more.png), drawn like No incognito tabs: Downloads is the middle slot, and + opens a page. */
@Composable
private fun NoOpenTabs() {
    Column(
        Modifier.fillMaxSize().padding(horizontal = 32.dp).padding(top = 96.dp).testTag("no-open-tabs"),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(80.dp).background(MaterialTheme.colorScheme.surfaceContainerHigh, CircleShape), contentAlignment = Alignment.Center) {
            Icon(TabsIcon, contentDescription = null, modifier = Modifier.size(48.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.height(16.dp))
        Text(t("tabs.noOpenTabs"), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
        Spacer(Modifier.height(12.dp))
        Text(t("tabs.noOpenTabsLine"), style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
    }
}

/** Incognito with none open: what it means, and the way back (tabs-modes.png, fourth). */
@Composable
private fun NoIncognitoTabs() {
    Column(
        Modifier.fillMaxSize().padding(horizontal = 32.dp).padding(top = 96.dp).testTag("no-incognito"),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(80.dp).background(MaterialTheme.colorScheme.surfaceContainerHigh, CircleShape), contentAlignment = Alignment.Center) {
            Icon(IncognitoIcon, contentDescription = null, modifier = Modifier.size(48.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.height(16.dp))
        Text(t("tabs.noIncognito"), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
        Spacer(Modifier.height(12.dp))
        Text(t("tabs.noIncognitoLine"), style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
        Spacer(Modifier.height(20.dp))
        Text(t("tabs.noIncognitoHold"), style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
    }
}

/**
 * A 40 dp round button over the list's end: filled (`fill`) or outlined, its glyph only; a long press shows its
 * tooltip, its name over what it does.
 */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun Circle(icon: ImageVector, label: String, tip: String, enabled: Boolean = true, fill: Color? = null, tag: String, onClick: () -> Unit) {
    androidx.compose.material3.TooltipBox(
        positionProvider = AboveInside, // inside the screen: the circles sit at its edges
        tooltip = { PlainTooltip { Column { Text(label, fontWeight = FontWeight.Bold); Text(tip) } } },
        state = androidx.compose.material3.rememberTooltipState(),
    ) {
        val on = if (fill != null) Color.White else MaterialTheme.colorScheme.onSurface
        Box(
            Modifier.size(40.dp).clip(CircleShape)
                .background(fill ?: MaterialTheme.colorScheme.surface, CircleShape)
                .let { if (fill == null) it.border(1.dp, MaterialTheme.colorScheme.outline, CircleShape) else it }
                .clickable(enabled = enabled, role = Role.Button, onClickLabel = label, onClick = onClick)
                .semantics { contentDescription = label }
                .testTag(tag),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(22.dp), tint = if (enabled) on else on.copy(alpha = 0.38f))
        }
    }
}

/** No open tabs' sign: two stacked tabs, Close All's without its ✕. */
private val TabsIcon: ImageVector by lazy {
    ImageVector.Builder("Tabs", 24.dp, 24.dp, 24f, 24f).apply {
        val ink = androidx.compose.ui.graphics.SolidColor(Color.Black)
        path(stroke = ink, strokeLineWidth = 1.7f, strokeLineJoin = androidx.compose.ui.graphics.StrokeJoin.Round) {
            moveTo(7.5f, 6f); lineTo(7.5f, 4.5f); quadTo(7.5f, 3f, 9f, 3f); lineTo(19.5f, 3f); quadTo(21f, 3f, 21f, 4.5f)
            lineTo(21f, 15f); quadTo(21f, 16.5f, 19.5f, 16.5f); lineTo(18f, 16.5f)
        }
        path(stroke = ink, strokeLineWidth = 1.7f) {
            moveTo(4.5f, 7.5f); lineTo(15f, 7.5f); quadTo(16.5f, 7.5f, 16.5f, 9f); lineTo(16.5f, 19.5f); quadTo(16.5f, 21f, 15f, 21f)
            lineTo(4.5f, 21f); quadTo(3f, 21f, 3f, 19.5f); lineTo(3f, 9f); quadTo(3f, 7.5f, 4.5f, 7.5f); close()
        }
    }.build()
}

/** Close All's sign: two stacked tabs with an ✕ on the front one, apart from a row's plain ✕. */
private val CloseAllIcon: ImageVector by lazy {
    ImageVector.Builder("CloseAll", 24.dp, 24.dp, 24f, 24f).apply {
        val ink = androidx.compose.ui.graphics.SolidColor(Color.Black)
        // The tab behind: its top and right edges show past the front one.
        path(stroke = ink, strokeLineWidth = 1.7f, strokeLineJoin = androidx.compose.ui.graphics.StrokeJoin.Round) {
            moveTo(7.5f, 6f); lineTo(7.5f, 4.5f); quadTo(7.5f, 3f, 9f, 3f); lineTo(19.5f, 3f); quadTo(21f, 3f, 21f, 4.5f)
            lineTo(21f, 15f); quadTo(21f, 16.5f, 19.5f, 16.5f); lineTo(18f, 16.5f)
        }
        // The front tab.
        path(stroke = ink, strokeLineWidth = 1.7f) {
            moveTo(4.5f, 7.5f); lineTo(15f, 7.5f); quadTo(16.5f, 7.5f, 16.5f, 9f); lineTo(16.5f, 19.5f); quadTo(16.5f, 21f, 15f, 21f)
            lineTo(4.5f, 21f); quadTo(3f, 21f, 3f, 19.5f); lineTo(3f, 9f); quadTo(3f, 7.5f, 4.5f, 7.5f); close()
        }
        // Its ✕.
        path(stroke = ink, strokeLineWidth = 1.7f, strokeLineCap = androidx.compose.ui.graphics.StrokeCap.Round) {
            moveTo(7f, 11.5f); lineTo(12.5f, 17f); moveTo(12.5f, 11.5f); lineTo(7f, 17f)
        }
    }.build()
}

/** Leave's sign: an arrow out of a door. */
private val LeaveIcon: ImageVector get() = Icons.AutoMirrored.Outlined.Logout

/** A page's row: its site's letter, its title, its address and finds, ✕; the tab in sight tinted, with a bar. */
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
            // Only the tab in sight in bold (tabs.svg), so it stands out of the others.
            Text(title, fontSize = 15.sp, fontWeight = if (current) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (line.isNotEmpty()) Text(line, fontSize = 12.5.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        TipButton(Icons.Outlined.Close, t("tabs.close.label", "title" to title), t("tabs.close.tip", "title" to title)) { ui.close(tab.id) }
    }
}

/** A page's icon, title and line in Tabs. */
@Composable
private fun describe(ui: Ui, tab: AppTab): Triple<ImageVector, String, String> {
    val r = tab.root as? Screen.Web ?: return Triple(Icons.Outlined.Public, "", "")
    val page = Browser.pages[r.page]
    val url = page?.url ?: tab.savedUrl
    val host = Uri.parse(url).host.orEmpty()
    val title = (page?.title ?: tab.savedTitle).ifEmpty { host.ifEmpty { t("tabs.newTabTitle") } }
    val found = page?.let { foundCount(it) } ?: 0
    return Triple(if (r.incognito) IncognitoIcon else Icons.Outlined.Public, title,
                  listOf(host, if (found > 0) t("tabs.found", "n" to found) else "").filter { it.isNotEmpty() }.joinToString(" · "))
}
