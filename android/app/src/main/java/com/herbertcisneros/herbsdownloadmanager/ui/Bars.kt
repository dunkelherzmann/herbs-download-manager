package com.herbertcisneros.herbsdownloadmanager.ui

import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.tn
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.ArrowForward
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.MoveToInbox
import androidx.compose.material.icons.outlined.Menu
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import androidx.compose.material3.LocalTextStyle

/**
 * A screen that isn't a web page (design/android/phone/layout.md, the grammar): the top app bar, the content and the
 * screen's own things at its foot (`foot`). Downloads, a home, has the button row under them; a pushed screen has ← in
 * its top app bar and no button row. Notes float just above the foot.
 */
@Composable
fun TabScaffold(
    ui: Ui,
    title: String,
    subtitle: String? = null,
    titleColor: Color = bandColor(),
    titleStart: (@Composable () -> Unit)? = null,
    titleEnd: @Composable RowScope.() -> Unit = {},
    /** Something in the title row's place (Downloads' search field [32]). */
    topBar: (@Composable () -> Unit)? = null,
    foot: @Composable ColumnScope.() -> Unit = {},
    /** A field has the keyboard: the row goes under it, and a field over the row rides on it [32, 63]. */
    typing: Boolean = false,
    /** The bottom row; off while selection mode's commands take its place. */
    bottomRow: Boolean = true,
    content: @Composable (PaddingValues) -> Unit,
) {
    Scaffold(
        topBar = { if (topBar != null) topBar() else TitleRow(title, subtitle, titleColor, titleStart ?: if (ui.pushed) { { NavigateUp(ui) } } else null, titleEnd) },
        bottomBar = {
            Surface(color = bandColor()) {
                Column(Modifier.navigationBarsPadding().imePadding()) {
                    foot()
                    // (Only while the keyboard is up: a field keeps its focus after the keyboard is put away.) Its inset,
                    // the one imePadding places the row by, from the keyboard's first frame: isImeVisible turned true
                    // only after the keyboard was drawn, so pictures caught the row riding on it.
                    val ime = androidx.compose.foundation.layout.WindowInsets.ime
                    val density = androidx.compose.ui.platform.LocalDensity.current
                    val keyboard by androidx.compose.runtime.remember(ime, density) {
                        androidx.compose.runtime.derivedStateOf { ime.getBottom(density) > 0 }
                    }
                    if (bottomRow && !(typing && keyboard) && !ui.pushed) ButtonRow(ui)
                }
            }
        },
        snackbarHost = { NoteSnack(ui, Modifier.padding(horizontal = 4.dp)) },
        content = content,
    )
}

/** A pushed screen's ←: back to the screen it was opened from, named in its tooltip ("back to Downloads"). */
@Composable
fun NavigateUp(ui: Ui) {
    val stack = ui.current.stack
    val tip = when (val under = stack.getOrNull(stack.lastIndex - 1)) {
        is Screen.Detail -> t("bars.navigateUpTip.download")
        is Screen.Web, Screen.Browse, null -> t("bars.navigateUpTip.page")
        else -> t("bars.navigateUpTip", "screen" to screenName(under))
    }
    TipButton(Icons.AutoMirrored.Outlined.ArrowBack, t("bars.navigateUp"), tip, modifier = Modifier.testTag("navigate-up")) { ui.back() }
}

/** The title a screen shows in its top app bar, for ←'s tooltip (Detail and pages have their own words). */
private fun screenName(s: Screen): String = when (s) {
    Screen.Main -> t("main.downloads")
    Screen.Settings -> t("settings.title")
    Screen.Language -> t("languages.title")
    Screen.SitePermissions -> t("settings.sitePermissions")
    Screen.Categories -> t("gd3Ui.categories")
    is Screen.Category -> s.key?.let { com.herbertcisneros.herbsdownloadmanager.core.categoryName(it) } ?: t("gd3Ui.newCategory")
    Screen.Trash -> t("trash.title")
    Screen.History -> t("places.history.title")
    Screen.Favorites -> t("places.favorites.title")
    is Screen.AddLinks -> t("addLinks.title")
    is Screen.Detail, is Screen.Web, Screen.Browse -> ""
}

/** The top app bar [102]: 52 dp (more when large text needs it) in the bar's colour, the tab's name (20 sp bold) or its name over one line (17 over 12.5 sp). */
@Composable
fun TitleRow(
    title: String,
    subtitle: String? = null,
    color: Color = bandColor(),
    start: (@Composable () -> Unit)? = null,
    end: @Composable RowScope.() -> Unit = {},
) {
    Surface(color = color) {
        Row(
            Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 52.dp)
                .padding(start = if (start == null) 16.dp else 4.dp, end = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            start?.invoke()
            Column(Modifier.weight(1f).padding(vertical = 4.dp)) {
                if (subtitle == null) Text(title, color = MaterialTheme.colorScheme.onSurface, fontSize = 20.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                else {
                    Text(title, color = MaterialTheme.colorScheme.onSurface, fontSize = 17.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis, lineHeight = 20.sp)
                    // More lines at the largest text sizes, where one can't hold it: the row grows with them.
                    val style = LocalTextStyle.current.copy(fontSize = 12.5.sp, lineHeight = 15.sp)
                    val color = MaterialTheme.colorScheme.onSurfaceVariant
                    if (largeText()) PartsText(subtitle, style, color, Modifier.testTag("subtitle"))
                    else Text(subtitle, Modifier.testTag("subtitle"), color = color, style = style, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            end()
        }
    }
}

/**
 * The button row of the two homes, 48 dp, five equal slots of 24 dp icons, each with its tooltip, the tab button and ☰
 * last on both: Downloads (+ New download · Start or Stop queue · Browser · the tab button · ☰), a page (‹ · › ·
 * Downloads · the tab button · ☰). Tabs shows the page row.
 */
@Composable
fun ButtonRow(
    ui: Ui,
    onBack: (() -> Unit)? = null,
    backEnabled: Boolean = true,
    onForward: (() -> Unit)? = null,
    forwardEnabled: Boolean = false,
    incognito: Boolean = false,
) {
    val downloads = ui.current.id == 0L && !ui.showTabs
    Row(Modifier.fillMaxWidth().height(48.dp).testTag("button-row"), verticalAlignment = Alignment.CenterVertically) {
        if (downloads) {
            // Five plain slots like a page's (Herbert, 2026-12-10: "the same size as the ones from the browser tab"):
            // + · Start/Stop queue, a play or a stop by what a tap does · the globe in the middle, where a page has Downloads.
            Slot(Icons.Outlined.Add, t("bars.newDownload"), t("bars.newDownloadTip")) { ui.newDownload = NewRequest() }
            val running by ui.model.queueRunning.collectAsState()
            if (running) Slot(Icons.Filled.Stop, t("main.stopQueue"), t("main.stopQueueTip"), tag = "queue-button") { ui.model.stopQueue() }
            else Slot(Icons.Filled.PlayArrow, t("main.startQueue"), t("main.startQueueTip"), tag = "queue-button") { ui.model.startQueue() }
            Slot(Icons.Outlined.Public, t("bars.browser"), t("bars.browserTip"), tag = "browser-button") { ui.browse() }
        } else {
            Slot(Icons.AutoMirrored.Outlined.ArrowBack, t("common.back"), t("bars.backTip"), if (onBack != null) backEnabled else true, onClick = onBack ?: ui::back)
            Slot(Icons.AutoMirrored.Outlined.ArrowForward, t("bars.forward"), t("bars.forwardTip"), forwardEnabled && onForward != null) { onForward?.invoke() }
            Slot(Icons.Outlined.MoveToInbox, t("bars.downloads"), t("bars.downloadsTip")) { ui.home() }
        }
        val count = if (incognito) ui.tabs.count { (it.root as? Screen.Web)?.incognito == true } else ui.tabs.count { (it.root as? Screen.Web)?.incognito == false }
        val label = if (incognito) tn("bars.tabsIncognito", count) else tn("bars.tabsOpen", count)
        // A tap opens Tabs; a hold switches normal ↔ incognito [111] (no tooltip: the hold is the switch).
        val haptics = androidx.compose.ui.platform.LocalHapticFeedback.current
        Slot(null, label, "", pressed = ui.showTabs, tag = "tabs-button",
             hold = t(if (incognito) "tabs.switchToNormal" else "tabs.switchToIncognito") to {
                 haptics.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.LongPress)
                 ui.switchTabsMode()
             },
             content = { TabCount(count) }) { ui.toggleTabs() }
        Slot(Icons.Outlined.Menu, t("bars.mainMenu"), t("bars.mainMenuTip")) { ui.menu = true }
    }
}

/**
 * One slot of the button row: the whole slot is its touch target, the icon centred; long press shows its tooltip, or
 * does the slot's `hold` (its words for TalkBack's action, and what it does).
 */
@OptIn(ExperimentalMaterial3Api::class, androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
private fun RowScope.Slot(
    icon: ImageVector?,
    label: String,
    tip: String,
    enabled: Boolean = true,
    pressed: Boolean = false,
    tag: String? = null,
    hold: Pair<String, () -> Unit>? = null,
    content: (@Composable () -> Unit)? = null,
    onClick: () -> Unit,
) {
    // (TooltipBox doesn't pass a weight on to the row: the slot's Box holds it.)
    Box(Modifier.weight(1f)) {
    @Composable fun Face() =
        Box(
            Modifier.fillMaxWidth().height(48.dp)
                .let { m ->
                    if (hold == null) m.clickable(enabled = enabled, role = Role.Button, onClickLabel = label, onClick = onClick)
                    else m.combinedClickable(enabled = enabled, role = Role.Button, onClickLabel = label, onClick = onClick,
                                             onLongClickLabel = hold.first, onLongClick = hold.second)
                }
                .semantics {
                    contentDescription = label
                    if (hold != null) customActions = listOf(androidx.compose.ui.semantics.CustomAccessibilityAction(hold.first) { hold.second(); true })
                }
                .let { if (tag != null) it.testTag(tag) else it },
            contentAlignment = Alignment.Center,
        ) {
            val tint = when {
                !enabled -> MaterialTheme.colorScheme.onSurface.copy(alpha = 0.32f)
                else -> LocalContentColor.current
            }
            Box(
                Modifier.let { m ->
                    when {
                        pressed -> m.background(MaterialTheme.colorScheme.secondaryContainer, RoundedCornerShape(18.dp)).padding(horizontal = 14.dp, vertical = 6.dp)
                        else -> m
                    }
                },
                contentAlignment = Alignment.Center,
            ) {
                androidx.compose.runtime.CompositionLocalProvider(LocalContentColor provides tint) {
                    if (content != null) content() else if (icon != null) Icon(icon, contentDescription = null, modifier = Modifier.size(24.dp))
                }
            }
        }
    if (hold != null) Face()
    else TooltipBox(
        positionProvider = AboveInside,
        tooltip = { PlainTooltip { Text(tip) } },
        state = rememberTooltipState(),
        modifier = Modifier.fillMaxWidth(),
    ) { Face() }
    }
}

/** The tab button's square [54]: a 22 dp rounded square with the count (∞ past 99). */
@Composable
fun TabCount(count: Int) {
    val text = if (count > 99) "∞" else "$count"
    Box(
        Modifier.size(22.dp).border(1.9.dp, LocalContentColor.current, RoundedCornerShape(5.dp)),
        contentAlignment = Alignment.Center,
    ) {
        // Sized in dp: the count stays inside its square whatever the phone's text size.
        val (size, line) = with(androidx.compose.ui.platform.LocalDensity.current) { (if (text.length > 1) 10.5.dp else 12.dp).toSp() to 12.dp.toSp() }
        Text(text, fontSize = size, fontWeight = FontWeight.Bold, lineHeight = line)
    }
}

/** Where the row's and Tabs' circles' tooltips go: above the control, inside the screen with a 16 px margin. */
internal object AboveInside : androidx.compose.ui.window.PopupPositionProvider {
    override fun calculatePosition(
        anchorBounds: androidx.compose.ui.unit.IntRect,
        windowSize: androidx.compose.ui.unit.IntSize,
        layoutDirection: androidx.compose.ui.unit.LayoutDirection,
        popupContentSize: androidx.compose.ui.unit.IntSize,
    ): androidx.compose.ui.unit.IntOffset {
        val margin = 16
        val x = (anchorBounds.left + (anchorBounds.width - popupContentSize.width) / 2)
            .coerceIn(margin, (windowSize.width - popupContentSize.width - margin).coerceAtLeast(margin))
        return androidx.compose.ui.unit.IntOffset(x, (anchorBounds.top - popupContentSize.height - 8).coerceAtLeast(0))
    }
}

/** The ✕ that leaves selection mode and similar, at the title row's start. */
@Composable
fun TitleClose(label: String, tip: String, onClick: () -> Unit) =
    TipButton(Icons.Outlined.Close, label, tip, onClick = onClick)

/** Keeps the shown web page in step with the tab in sight (none on a tab that isn't a web page). */
@Composable
fun FollowShownPage(ui: Ui) {
    val web = ui.screen as? Screen.Web
    androidx.compose.runtime.LaunchedEffect(web, ui.showTabs) {
        if (web == null || ui.showTabs) Browser.show(null)
    }
}

/** Whether the keyboard is up. */
@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
fun keyboardUp(): Boolean = androidx.compose.foundation.layout.WindowInsets.isImeVisible
