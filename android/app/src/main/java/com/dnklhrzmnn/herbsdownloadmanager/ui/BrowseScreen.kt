package com.dnklhrzmnn.herbsdownloadmanager.ui

import com.dnklhrzmnn.herbsdownloadmanager.t
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import kotlin.math.roundToInt

import androidx.compose.material.icons.outlined.FullscreenExit
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.RowScope
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material.icons.outlined.Close
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.combinedClickable
import androidx.compose.material.icons.automirrored.outlined.ManageSearch
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.testTag as semanticsTestTag
import androidx.compose.material3.Badge
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.stateDescription
import com.dnklhrzmnn.herbsdownloadmanager.AppModel
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.material.icons.outlined.Search
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.ArrowForward
import androidx.compose.material.icons.automirrored.outlined.List
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.ColorScheme
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.style.TextAlign
import androidx.core.view.WindowCompat
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.dnklhrzmnn.herbsdownloadmanager.browser.Browser
import com.dnklhrzmnn.herbsdownloadmanager.browser.Gecko
import com.dnklhrzmnn.herbsdownloadmanager.browser.Page
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import org.mozilla.geckoview.GeckoView

/**
 * A web page's tab (layout.md, In-app browser [41–45, 54–65]): the page fills the screen; at the bottom, as in Edge for
 * Android, a strip for the tab's mode (incognito), the address field (the ad blocker's shield and count, the site, ⟳)
 * and the button row. Found on this page floats above the bars. A download the page starts opens New Download with
 * the page's cookies, address and User-Agent; Back goes back a page, and from the first page as every tab's Back.
 * The page is made when its tab is first shown: a tab after a restart loads its page then [61].
 */
@Composable
fun BrowseScreen(ui: Ui, tab: AppTab, web: Screen.Web) {
    val ctx = LocalContext.current
    val page = remember(web.page) { Browser.page(ctx, web.page, web.incognito) }
    val problem by Gecko.problem.collectAsState()
    var shield by remember { mutableStateOf(false) }
    var found by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    var editing by remember { mutableStateOf(false) }
    var typed by remember { mutableStateOf("") }
    var look by remember { mutableStateOf(false) }
    val keyboard = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
    val imeUp = androidx.compose.runtime.rememberUpdatedState(keyboardUp())
    // A finger down anywhere on the tab: a new tab stops asking for the field's focus, which would take the button
    // row from under a hold on the tab button (the row goes while typing).
    var touched by remember { mutableStateOf(false) }

    LaunchedEffect(page) { Browser.show(page) }
    // A new tab: blank, the address field ready; a restored or opened one: its page, once uBlock Origin runs (so the
    // page's ads never load). A page's new window has no address until Gecko's first word on it: taken for a blank
    // tab, it got the field's focus when that word came late, and Back then only left the field (2026-12-12).
    LaunchedEffect(page) {
        // Browser (the globe) asks for no keyboard, this once: a later New tab or Tabs' switch still asks.
        val quiet = tab.quiet.also { tab.quiet = false }
        if (page.url.isNotEmpty() || page.opened > 0 || page.fromWindow) return@LaunchedEffect
        val state = tab.savedState
        val url = tab.savedUrl
        if (state == null && url.isEmpty()) {
            if (quiet) return@LaunchedEffect
            // After ☰'s sheet has gone (it takes the focus back as it closes).
            androidx.compose.runtime.snapshotFlow { ui.menu }.first { !it }
            // (Unless an address was opened meanwhile: the keyboard would hide the page's bars.) Asked again once the
            // page's view has attached, which can take the focus itself. The focus alone left the keyboard down when
            // the window wasn't yet taking input (new-tab.png has it up [56]): asked for until it shows.
            for (wait in listOf(350L, 600L, 1000L, 1500L)) {
                kotlinx.coroutines.delay(wait)
                if (page.opened > 0 || imeUp.value || touched) break
                if (!editing) runCatching { focus.requestFocus() }
                if (editing) keyboard?.show()
            }
            return@LaunchedEffect
        }
        withTimeoutOrNull(30_000) { Gecko.ubo.first { it != null } }
        // A state Gecko can no longer read (after an update) falls back to the address.
        if (state == null || !page.restore(state)) { if (url.isNotEmpty()) page.go(url) }
        tab.savedState = null
    }
    IncognitoBars(page.incognito)
    FullScreen(page.fullScreen || page.immersive, turn = page.fullScreen)
    BackHandler {
        when {
            page.fullScreen -> page.session.exitFullScreen()
            page.immersive -> page.immersive = false
            page.finding -> page.closeFind()
            page.reader != null -> page.readerView(false)
            editing -> editing = false
            page.canBack -> page.session.goBack()
            else -> ui.back()
        }
    }

    Surface(Modifier.fillMaxSize(), color = if (page.incognito) incognitoScheme().surface else MaterialTheme.colorScheme.surface) {
    Column(Modifier.fillMaxSize().statusBarsPadding().imePadding().pointerInput(Unit) {
        awaitPointerEventScope { while (true) { awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial); touched = true } }
    }) {
        Box(Modifier.weight(1f).fillMaxWidth().background(MaterialTheme.colorScheme.surface)) {
            // Drawn as a TextureView, inside the window: as a SurfaceView, a page loaded while the keyboard was up kept
            // the part the keyboard had covered black after it went down, through reloads and repaints (the
            // drop-down's picture, prompts.png); only a view drawn in the window was painted whole.
            // Important for autofill: made here it has no view id, so Android counted it unimportant and left the
            // page's sign-in fields and web domain out of what the phone's password manager (Bitwarden, Google's…) is
            // given; it got a bare field and could neither match the site nor fill it (bugs.d/P1-android-password-managers.md).
            AndroidView(
                factory = { c -> GeckoView(c).apply {
                    importantForAutofill = android.view.View.IMPORTANT_FOR_AUTOFILL_YES
                    setViewBackend(GeckoView.BACKEND_TEXTURE_VIEW); setSession(page.session); pullToReload(this, page); keepPlaceOnScreen(this)
                } },
                update = { view ->
                    if (view.session !== page.session) { view.releaseSession(); view.setSession(page.session); tellPlaceOnScreen(view) }
                },
                onRelease = { it.releaseSession() },
                modifier = Modifier.fillMaxSize().testTag("page"),
            )
            // Until an address is opened (a new session may report about:blank as its address).
            val blank = page.opened == 0 && !page.url.startsWith("http")
            // While typing, the suggestions take the page and the tiles go (new-tab.svg, second), over the page's colour.
            if (page.incognito && blank) IncognitoWelcome() else if (blank && !(editing && typed.isNotBlank())) NewTabPage(ui, page)
            else if (blank) Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface))
            ReaderView(page, look) { look = false }
            NoSecurePage(page)
            if (page.loading) LinearProgressIndicator(Modifier.fillMaxWidth().align(Alignment.TopCenter))
            problem?.let { Text(it, Modifier.align(Alignment.Center).padding(24.dp), color = MaterialTheme.colorScheme.error) }
            // Found on this page above the bars; at home it rides above a note while one shows [64]. None while Find is
            // open, so the page's matches stay clear (find-reader.svg).
            var noteHeight by remember { mutableStateOf(0) }
            NoteSnack(ui, Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(horizontal = 4.dp).onSizeChanged { noteHeight = it.height })
            if (!editing && !page.finding && !page.fullScreen && !page.immersive && !blank) FoundButton(ui, page, noteHeight) { found = true }
            // A page's download added: a bubble just above Downloads (the row's middle slot), where it went.
            // Above a note when one shows, as the circle rides: never drawn over its Undo.
            AddedBubble(ui, Modifier.align(Alignment.BottomCenter).offset { androidx.compose.ui.unit.IntOffset(0, -noteHeight) }.padding(start = 16.dp, end = 16.dp, bottom = 6.dp))
            // Suggestions while typing, just above the field [84].
            if (editing) Box(Modifier.align(Alignment.BottomCenter)) {
                Suggestions(ui, typed) { page.go(it); typed = "" }
            }
            // Full Screen: one small see-through button brings the bars back; it can be dragged along the right edge.
            if (page.immersive && !page.fullScreen) LeaveFullScreen { page.immersive = false }
        }
        if (!page.fullScreen && !page.immersive) 
        Incognito(page.incognito) {
            Surface(color = if (page.incognito) MaterialTheme.colorScheme.surface else bandColor()) {
                Column(Modifier.navigationBarsPadding()) {
                    if (page.incognito) IncognitoStrip { ui.leaveIncognito() }
                    ModeStrips(page) { look = true }
                    if (page.finding) FindBar(page)
                    else AddressField(page, focus, editing = { editing = it }, onType = { typed = it }, onShield = { shield = true })
                    // While typing, the field rides on the keyboard and the row stays under it [63].
                    if (!editing && !page.finding) ButtonRow(
                        ui, onBack = { if (page.canBack) page.session.goBack() else ui.back() },
                        onForward = { page.session.goForward() }, forwardEnabled = page.canForward, incognito = page.incognito,
                    )
                }
            }
        }
    }
    }
    if (shield) ShieldPanel(page) { shield = false }
    if (found) FoundSheet(ui, page) { found = false }
    PagePrompts(ui, page)
    TranslateDialog(page)
    LongPressSheet(ui, page)
    AppLinkAsk(ui, page)
    PermissionSheet(page)
}

/**
 * A page's video in full screen [81] or ☰ ▸ Full Screen: the status and navigation bars hidden (a swipe from the edge
 * shows them for a moment); a video's also turns with the phone. Back leaves.
 */
@Composable
private fun FullScreen(on: Boolean, turn: Boolean) {
    val view = LocalView.current
    LaunchedEffect(on) {
        val activity = view.context as? android.app.Activity ?: return@LaunchedEffect
        val bars = WindowCompat.getInsetsController(activity.window, view)
        if (on) {
            bars.systemBarsBehavior = androidx.core.view.WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            bars.hide(androidx.core.view.WindowInsetsCompat.Type.systemBars())
            if (turn) activity.requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_FULL_USER
        } else {
            bars.show(androidx.core.view.WindowInsetsCompat.Type.systemBars())
            activity.requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
    }
}

/**
 * Full Screen's way back (enhancements.md 2026-12-03): a 40 dp round see-through button at the right edge, a little
 * above the middle, that a finger can drag up or down out of the page's way; a tap brings the bars back.
 */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun androidx.compose.foundation.layout.BoxScope.LeaveFullScreen(onLeave: () -> Unit) {
    var y by remember { mutableStateOf(0f) }
    // Its circle 10 dp from the edge, as full-screen.svg draws it.
    Box(Modifier.align(Alignment.CenterEnd).padding(end = 6.dp)
        .offset { androidx.compose.ui.unit.IntOffset(0, y.toInt()) }
        .pointerInput(Unit) { detectVerticalDragGestures { change, dy -> change.consume(); y += dy } }) {
        // Its tooltip on a long press, as every icon button's (full-screen.svg).
        androidx.compose.material3.TooltipBox(
            positionProvider = BelowInside,
            tooltip = { PlainTooltip { Column { Text(t("browse.fullScreen.leave"), fontWeight = androidx.compose.ui.text.font.FontWeight.Bold); Text(t("browse.fullScreen.leaveTip")) } } },
            state = androidx.compose.material3.rememberTooltipState(),
        ) {
            // A 48 dp touch target around a 40 dp circle: the circle drawn on the button itself spread to 48 dp.
            androidx.compose.material3.IconButton(onClick = onLeave, modifier = Modifier.size(48.dp).testTag("leave-full-screen")) {
                // #2f2f2f at 67%, as full-screen.svg: the white glyph stays clear on a white page.
                Box(Modifier.size(40.dp).background(androidx.compose.ui.graphics.Color(0xAB2F2F2F), CircleShape), contentAlignment = Alignment.Center) {
                    Icon(Icons.Outlined.FullscreenExit, contentDescription = t("browse.fullScreen.leave"), tint = androidx.compose.ui.graphics.Color.White)
                }
            }
        }
    }
}

/**
 * GeckoView tells Gecko where its view is on the screen only from `gatherTransparentRegion`, which the window calls
 * for a SurfaceView's parents and Compose's host of an Android view never passes on: Gecko kept the view at the
 * screen's top, and the page's accessibility places (TalkBack's focus box, a tap at a reported place) were the status
 * bar's height too high (bugs.md 2026-12-03). It is told again after every layout of the window (the bars and the
 * keyboard coming and going move the view) and when the view takes another tab's page.
 */
private fun keepPlaceOnScreen(view: GeckoView) {
    val onLayout = android.view.ViewTreeObserver.OnGlobalLayoutListener { tellPlaceOnScreen(view) }
    view.addOnAttachStateChangeListener(object : android.view.View.OnAttachStateChangeListener {
        override fun onViewAttachedToWindow(v: android.view.View) { v.viewTreeObserver.addOnGlobalLayoutListener(onLayout) }
        override fun onViewDetachedFromWindow(v: android.view.View) { v.viewTreeObserver.removeOnGlobalLayoutListener(onLayout) }
    })
}

/** GeckoView's own update of its place (its display's `onGlobalLayout`), reached through the one public call that makes it. */
private fun tellPlaceOnScreen(view: GeckoView) {
    if (view.isAttachedToWindow) view.gatherTransparentRegion(android.graphics.Region())
}

/**
 * Pull to reload [85]: pulling the page down from its top (its own scroll at 0) by more than a fifth of the screen
 * reloads it. The touches still reach the page.
 */
@android.annotation.SuppressLint("ClickableViewAccessibility")
private fun pullToReload(view: GeckoView, page: Page) {
    var top = 0f
    var atTop = false
    var scrollY = 0
    page.session.scrollDelegate = object : org.mozilla.geckoview.GeckoSession.ScrollDelegate {
        override fun onScrollChanged(session: org.mozilla.geckoview.GeckoSession, x: Int, y: Int) { scrollY = y }
    }
    view.setOnTouchListener { v, e ->
        when (e.actionMasked) {
            android.view.MotionEvent.ACTION_DOWN -> { top = e.y; atTop = scrollY == 0 }
            android.view.MotionEvent.ACTION_UP -> if (atTop && scrollY == 0 && e.y - top > v.height / 5f && e.pointerCount == 1) page.reload()
        }
        false
    }
}

/**
 * The address field [63]: a 40 dp rounded field over the button row, the ad blocker's shield and count at its start,
 * the site (the whole address while editing), ⟳ at its end. It takes an address or words to search for.
 */
@Composable
private fun AddressField(page: Page, focus: FocusRequester, editing: (Boolean) -> Unit, onType: (String) -> Unit, onShield: () -> Unit) {
    val focusManager = LocalFocusManager.current
    var field by remember { mutableStateOf(TextFieldValue("")) }
    var focused by remember { mutableStateOf(false) }
    LaunchedEffect(page.url, focused) { if (!focused) field = TextFieldValue(shownAddress(page.url)) }
    // A page the app opened (an address typed, a restored page): the field shows its address, the keyboard goes. A
    // page that changes its own address while you type leaves the field alone.
    LaunchedEffect(page.opened) { if (page.opened > 0 && focused) focusManager.clearFocus() }
    Row(
        Modifier.fillMaxWidth().padding(start = 8.dp, end = 8.dp, top = 4.dp).height(40.dp)
            // As the search fields (browser.svg): the screen's colour with a thin outline, so it stands apart from the bar in
            // dark too, where the bar's track colour is the bar's own. While editing: the darkest, outlined blue
            // (new-tab.svg). Incognito's tint has a field colour of its own, no outline (incognito.svg).
            .background(when {
                focused -> MaterialTheme.colorScheme.surfaceContainerLowest
                page.incognito -> MaterialTheme.colorScheme.surfaceVariant
                else -> MaterialTheme.colorScheme.surface
            }, RoundedCornerShape(20.dp))
            .let {
                if (focused) it.border(1.5.dp, MaterialTheme.colorScheme.primary, RoundedCornerShape(20.dp))
                else if (page.incognito) it else it.border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(20.dp))
            }
            .padding(start = 7.dp, end = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // A blank tab has no page to block on: the search sign, as while typing.
        if (!focused && page.url.startsWith("http")) ShieldChip(page.blocked, onShield)
        else Icon(androidx.compose.material.icons.Icons.Outlined.Search, contentDescription = null, modifier = Modifier.padding(start = 4.dp).size(20.dp),
                  tint = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.width(8.dp))
        BasicTextField(
            field, { field = it; onType(it.text) },
            singleLine = true,
            textStyle = MaterialTheme.typography.bodyMedium.copy(color = MaterialTheme.colorScheme.onSurface, fontSize = 14.sp),
            cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
            keyboardActions = KeyboardActions(onGo = {
                if (field.text.isNotBlank()) page.go(field.text)
                focusManager.clearFocus()
            }),
            modifier = Modifier.weight(1f).testTag("address").focusRequester(focus).onFocusChanged {
                focused = it.isFocused
                editing(it.isFocused)
                // The whole address to edit, selected, while the field has the focus; the site's address otherwise.
                if (it.isFocused) shownAddress(page.url).let { u -> field = TextFieldValue(if (u.isEmpty()) "" else page.url, TextRange(0, if (u.isEmpty()) 0 else page.url.length)) }
            }.semantics { contentDescription = t("browse.address.description") },
            decorationBox = { inner ->
                Box(contentAlignment = Alignment.CenterStart) {
                    when {
                        field.text.isEmpty() -> Text(t("browse.address.placeholder"), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp,
                                                     maxLines = 1, overflow = TextOverflow.Ellipsis)
                        // The field holds the same text: TalkBack reads it from there, once.
                        !focused -> Text(field.text, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                                         modifier = Modifier.clearAndSetSemantics {})
                    }
                    if (focused || field.text.isEmpty()) inner()
                }
            },
        )
        if (focused && field.text.isNotEmpty()) TipButton(Icons.Outlined.Close, t("browse.address.clear.label"), t("browse.address.clear.tip"), modifier = Modifier.size(36.dp)) {
            field = TextFieldValue("")
        }
        else if (page.url.startsWith("http")) TipButton(Icons.Outlined.Refresh, t("browse.address.reload.label"), t("browse.address.reload.tip"), modifier = Modifier.size(36.dp)) { page.reload() }
    }
}

/** The address as the field shows it when not editing: its site (the host and port). */
private fun shownAddress(url: String) =
    if (url == "about:blank") "" else if (url.startsWith("http")) url.substringAfter("://").substringBefore('/').substringBefore('?').substringBefore('#') else url

/** The ad blocker's shield and how many it blocked on this page [43]: 26 dp tall at the field's start. */
@Composable
private fun ShieldChip(count: Int, onClick: () -> Unit) {
    Row(
        Modifier.height(26.dp).background(MaterialTheme.colorScheme.secondaryContainer, RoundedCornerShape(13.dp))
            .clickable(onClick = onClick).padding(horizontal = 7.dp).testTag("shield")
            .semantics { contentDescription = t("browse.shield.description", "count" to count) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Outlined.Shield, contentDescription = null, modifier = Modifier.size(15.dp), tint = MaterialTheme.colorScheme.onSecondaryContainer)
        Spacer(Modifier.width(3.dp))
        Text("$count", fontSize = 11.5.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSecondaryContainer)
    }
}

/**
 * Found on this page [44, 64] (found-move.svg): a 40 dp circle (48 dp to touch), filled, a list with a magnifier and the
 * count in a badge (99+ past 99); outlined and dimmed with nothing found. A tap opens the sheet. A drag lifts it and
 * carries it anywhere over the page, its home shown as a dashed ring; let go within [FOUND_SNAP] of home it snaps
 * home with a buzz, farther it stays there in every tab ([Ui.foundAway]) until a restart. At home it rides above a
 * note; TalkBack offers Put back while it's away.
 */
@Composable
private fun BoxScope.FoundButton(ui: Ui, page: Page, noteHeight: Int, onFound: () -> Unit) {
    val haptics = LocalHapticFeedback.current
    val density = androidx.compose.ui.platform.LocalDensity.current
    val n = foundCount(page)
    val text = t("browse.found.button", "n" to n)
    val none = n == 0
    val color = if (none) MaterialTheme.colorScheme.surface else MaterialTheme.colorScheme.primary
    val content = if (none) MaterialTheme.colorScheme.onSurface.copy(alpha = 0.38f) else MaterialTheme.colorScheme.onPrimary
    val halo = MaterialTheme.colorScheme.surface
    var drag by remember { mutableStateOf<Offset?>(null) }
    val note by androidx.compose.runtime.rememberUpdatedState(noteHeight)
    var area by remember { mutableStateOf(androidx.compose.ui.unit.IntSize.Zero) }
    val snap = with(density) { FOUND_SNAP.toPx() }
    // Home: 12 dp from the right, 8 dp above the bars; the circle's offset from there stays inside the page.
    fun inside(o: Offset): Offset = with(density) {
        val left = -(area.width - 12.dp.toPx() - 40.dp.toPx()).coerceAtLeast(0f)
        val top = -(area.height - 8.dp.toPx() - 40.dp.toPx()).coerceAtLeast(0f)
        Offset(o.x.coerceIn(left, 12.dp.toPx() - 4.dp.toPx()), o.y.coerceIn(top, 0f))
    }
    val away = ui.foundAway
    // Kept inside the page as drawn too: a spot let go in a taller page (before turning the phone or the keyboard
    // came) stays reachable.
    val at = inside(drag ?: away ?: Offset(0f, -noteHeight.toFloat()))
    Box(Modifier.matchParentSize().clipToBounds().onSizeChanged { area = it }) {
        // While dragged: home as a dashed ring in a faint reach (found-move.svg, second).
        if (drag != null) androidx.compose.foundation.Canvas(
            Modifier.align(Alignment.BottomEnd).offset { androidx.compose.ui.unit.IntOffset(0, -noteHeight) }.padding(end = 12.dp, bottom = 8.dp).size(40.dp).testTag("found-home"),
        ) {
            val accent = color.takeIf { !none } ?: content
            drawCircle(accent.copy(alpha = 0.10f), radius = snap)
            // Under the dashes a solid ring in the theme's surface keeps it 3:1 on a light or a dark page.
            drawCircle(halo, radius = 20.dp.toPx(), style = androidx.compose.ui.graphics.drawscope.Stroke(width = 4.dp.toPx()))
            drawCircle(accent, radius = 20.dp.toPx(), style = androidx.compose.ui.graphics.drawscope.Stroke(
                width = 2.dp.toPx(), pathEffect = androidx.compose.ui.graphics.PathEffect.dashPathEffect(floatArrayOf(6.dp.toPx(), 4.dp.toPx())),
            ))
        }
    }
    Box(
        Modifier.align(Alignment.BottomEnd).padding(end = 12.dp, bottom = 8.dp)
            .offset { androidx.compose.ui.unit.IntOffset(at.x.roundToInt(), at.y.roundToInt()) }
            .graphicsLayer { val lift = if (drag != null) FOUND_LIFT else 1f; scaleX = lift; scaleY = lift }
    ) {
        Box(
            Modifier.size(40.dp)
                .shadow(if (drag != null) 8.dp else 0.dp, CircleShape)
                .clip(CircleShape).background(color, CircleShape)
                .let { if (none) it.border(1.dp, MaterialTheme.colorScheme.outlineVariant, CircleShape) else it }
                .pointerInput(Unit) {
                    detectDragGestures(
                        onDragStart = { drag = ui.foundAway ?: Offset(0f, -note.toFloat()) },
                        // Lifted (FOUND_LIFT), the circle gets the finger's move in its own scaled units: scaled back so it keeps under the finger.
                        onDrag = { change, by -> change.consume(); drag = inside((drag ?: Offset.Zero) + by * FOUND_LIFT) },
                        onDragEnd = {
                            val o = drag ?: Offset.Zero
                            drag = null
                            // Home is where it rides: above a note while one shows.
                            if (o.getDistance() <= snap || (o - Offset(0f, -note.toFloat())).getDistance() <= snap) {
                                ui.foundAway = null
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            } else ui.foundAway = o
                        },
                        onDragCancel = { drag = null },
                    )
                }
                // With nothing found a tap does nothing (dimmed); it still moves. Compose widens its touch to 48 dp.
                .clickable(role = Role.Button) { if (!none) onFound() }
                .testTag("found-button")
                .semantics(mergeDescendants = true) {
                    contentDescription = text
                    if (away != null) customActions = listOf(CustomAccessibilityAction(t("browse.found.putBack")) { ui.foundAway = null; true })
                },
            contentAlignment = Alignment.Center,
        ) {
            Icon(Icons.AutoMirrored.Outlined.ManageSearch, contentDescription = null, tint = content, modifier = Modifier.size(22.dp))
        }
        // The count on the circle's top right corner (nothing with none found). The button's own label already says
        // the count: TalkBack doesn't stop on the badge again.
        if (!none) Box(Modifier.align(Alignment.TopEnd).offset(x = 4.dp, y = (-4).dp).clearAndSetSemantics { semanticsTestTag = "found-badge" }) {
            Badge(containerColor = MaterialTheme.colorScheme.secondaryContainer, contentColor = MaterialTheme.colorScheme.onSecondaryContainer) {
                Text(if (n > 99) "99+" else "$n", Modifier.clearAndSetSemantics {}, fontWeight = FontWeight.Bold)
            }
        }
    }
}

/** How near its home Found on this page must be let go to snap home. */
val FOUND_SNAP = 64.dp

/** How much Found on this page grows while it's held. */
private const val FOUND_LIFT = 1.1f

fun foundCount(page: Page) = page.foundItems.size + page.foundFiles.size

/** The ad blocker's panel near the top [43]: what it blocked here, and its switch for this site. */
@Composable
private fun ShieldPanel(page: Page, onClose: () -> Unit) {
    val ctx = LocalContext.current
    val host = Uri.parse(page.url).host.orEmpty()
    var on by remember { mutableStateOf(Browser.blocksAds(ctx, page.url, page.incognito)) }
    Dialog(onDismissRequest = onClose, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Box(Modifier.fillMaxSize().clickable(onClick = onClose), contentAlignment = Alignment.TopCenter) {
            Card(
                Modifier.padding(start = 16.dp, end = 16.dp, top = 64.dp).fillMaxWidth().clickable(enabled = false) {}.testTag("shield-panel"),
                shape = RoundedCornerShape(20.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
            ) {
                Column(Modifier.padding(20.dp)) {
                    Row(verticalAlignment = Alignment.Top) {
                        Icon(Icons.Outlined.Shield, contentDescription = null, modifier = Modifier.padding(top = 2.dp, end = 12.dp))
                        Column {
                            Text(t("browse.shield.title"), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                            Secondary(t("browse.shield.lists"))
                        }
                    }
                    Row(Modifier.padding(vertical = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("${page.blocked}", fontSize = 40.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(end = 16.dp))
                        Column {
                            Text(t("browse.shield.blocked"), style = MaterialTheme.typography.bodyLarge)
                            Secondary(t("browse.shield.kinds"))
                        }
                    }
                    HorizontalDivider()
                    Row(Modifier.padding(top = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(if (host.isEmpty()) t("browse.shield.block") else t("browse.shield.blockOn", "host" to host), Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                        Switch(on, { now ->
                            on = now
                            Browser.setBlocksAds(ctx, page.url, now, page.incognito)
                            page.reload()
                        }, modifier = Modifier.testTag("block-ads"), enabled = host.isNotEmpty())
                    }
                    Text(if (page.incognito) t("browse.shield.offIncognito") else t("browse.shield.off"), Modifier.padding(top = 8.dp),
                         style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

/** Incognito's colours (layout.md [52], `incognito.png`): a dark violet tint, light text, in light and dark alike. */
@Composable
fun incognitoScheme(): ColorScheme {
    val dark = isSystemInDarkTheme()
    val text = Color(0xFFF1EEFA)
    // 4.5:1 or more on the current tab's violet card in Tabs, too.
    val dim = if (dark) Color(0xFFB9B0D2) else Color(0xFFCCC4E2)
    return FilesDark.copy(
        surface = if (dark) Color(0xFF352C4F) else Color(0xFF3D3358),
        onSurface = text,
        surfaceVariant = if (dark) Color(0xFF211B33) else Color(0xFF2C2542), // the address field
        onSurfaceVariant = dim,
        secondaryContainer = if (dark) Color(0xFF4A3E6C) else Color(0xFF57497F), // the shield
        onSecondaryContainer = text,
        outline = dim,
        primary = FilesLight.primary, // Found on this page, filled
        onPrimary = Color.White,
    )
}

/** The address row, the strip and the bottom bar in the incognito tint while it's on. */
@Composable
fun Incognito(on: Boolean, content: @Composable () -> Unit) {
    if (!on) return content()
    MaterialTheme(colorScheme = incognitoScheme()) {
        Surface(color = MaterialTheme.colorScheme.surface, content = content)
    }
}

/** The status bar's and the navigation bar's light icons on the tint while incognito; the theme's again after. */
@Composable
internal fun IncognitoBars(on: Boolean) {
    val view = LocalView.current
    DisposableEffect(on) {
        val window = (view.context as? android.app.Activity)?.window
        val bars = window?.let { WindowCompat.getInsetsController(it, view) }
        val status = bars?.isAppearanceLightStatusBars
        val navigation = bars?.isAppearanceLightNavigationBars
        if (on && bars != null) {
            bars.isAppearanceLightStatusBars = false
            bars.isAppearanceLightNavigationBars = false
        }
        onDispose {
            if (bars != null && status != null && navigation != null) {
                bars.isAppearanceLightStatusBars = status
                bars.isAppearanceLightNavigationBars = navigation
            }
        }
    }
}

/** Under the address row while incognito: what it means, and Leave, the one way out [52]. */
@Composable
private fun IncognitoStrip(onLeave: () -> Unit) {
    ModeStrip(IncognitoIcon, t("browse.incognito.strip"), Modifier.testTag("incognito-strip")) {
        StripButton(t("browse.incognito.leave"), onLeave)
    }
}

/** The strip over the address field for a tab's mode [65]: 36 dp, its sign, its words, its buttons (26 dp, 13 sp bold). */
@Composable
fun ModeStrip(icon: ImageVector, text: String, modifier: Modifier = Modifier, tinted: Boolean = false, buttons: @Composable RowScope.() -> Unit) {
    // Reader View's and Translate's strips in a blue-grey apart from the address row (find-reader.svg, translate.svg).
    val tint = when {
        !tinted -> Color.Transparent
        androidx.compose.foundation.isSystemInDarkTheme() -> Color(0xFF3A4658)
        else -> Color(0xFFD6DDE8)
    }
    Row(modifier.fillMaxWidth().background(tint).height(36.dp).padding(start = 16.dp, end = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp))
        Spacer(Modifier.width(8.dp))
        Text(text, Modifier.weight(1f), fontSize = 13.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
        buttons()
    }
}

/** A strip's pill outline, clear on the tinted strip too (find-reader.svg's grey outline). */
@Composable
fun stripBorder() = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline)

@Composable
fun StripButton(text: String, onClick: () -> Unit) =
    OutlinedButton(onClick = onClick, modifier = Modifier.height(26.dp), contentPadding = PaddingValues(horizontal = 14.dp), border = stripBorder()) {
        Text(text, fontSize = 13.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
    }

/** A new incognito page, before anything is opened: what incognito means, in plain words [52]. */
@Composable
private fun IncognitoWelcome() {
    Column(
        Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface).padding(horizontal = 32.dp).padding(top = 48.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(80.dp).background(MaterialTheme.colorScheme.surfaceContainerHigh, CircleShape), contentAlignment = Alignment.Center) {
            Icon(IncognitoIcon, contentDescription = null, modifier = Modifier.size(48.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.height(16.dp))
        Text(t("browse.incognito.welcome"), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
        Spacer(Modifier.height(12.dp))
        for (line in listOf(
            t("browse.incognito.line1"),
            t("browse.incognito.line2"),
            t("browse.incognito.line3"),
        )) {
            Text(line, Modifier.padding(vertical = 8.dp), style = MaterialTheme.typography.bodyLarge,
                 color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
        }
    }
}

/** Incognito's sign: a hat's brim over two round lenses (the mockups' "mask"), on Material's 24 grid. */
val IncognitoIcon: ImageVector by lazy {
    ImageVector.Builder("Incognito", 24.dp, 24.dp, 24f, 24f).apply {
        // The hat.
        path(fill = SolidColor(Color.Black)) { moveTo(6f, 9f); lineTo(8f, 3.5f); lineTo(16f, 3.5f); lineTo(18f, 9f); close() }
        // Its brim.
        path(stroke = SolidColor(Color.Black), strokeLineWidth = 1.8f, strokeLineCap = StrokeCap.Round) { moveTo(2.5f, 9.5f); lineTo(21.5f, 9.5f) }
        // The lenses and the bridge.
        path(stroke = SolidColor(Color.Black), strokeLineWidth = 1.7f) {
            moveTo(10.6f, 16f); arcTo(3.6f, 3.6f, 0f, true, true, 3.4f, 16f); arcTo(3.6f, 3.6f, 0f, true, true, 10.6f, 16f); close()
            moveTo(20.6f, 16f); arcTo(3.6f, 3.6f, 0f, true, true, 13.4f, 16f); arcTo(3.6f, 3.6f, 0f, true, true, 20.6f, 16f); close()
        }
        path(stroke = SolidColor(Color.Black), strokeLineWidth = 1.5f) { moveTo(10.6f, 16f); lineTo(13.4f, 16f) }
    }.build()
}
