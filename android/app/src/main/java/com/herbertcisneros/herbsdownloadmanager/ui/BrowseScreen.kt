package com.herbertcisneros.herbsdownloadmanager.ui

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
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
import androidx.compose.material3.SnackbarHost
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
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.browser.Gecko
import com.herbertcisneros.herbsdownloadmanager.browser.Page
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import org.mozilla.geckoview.GeckoView

/**
 * Browse (layout.md, In-app browser [41–45]): Herb's DM's own browser. The address row (← → the address with the ad
 * blocker's shield ⟳ ☰), the page, and the bottom bar (Downloads, Found on this page). A download the page starts
 * opens New Download with the page's cookies, address and User-Agent; Back goes back a page, and from the first page
 * to the list. Leaving keeps the page for the next Browse; after a restart it opens the last page.
 */
@Composable
fun BrowseScreen(ui: Ui) {
    val ctx = LocalContext.current
    val page = remember { Browser.page(ctx) }
    val problem by Gecko.problem.collectAsState()
    var menu by remember { mutableStateOf(false) }
    var shield by remember { mutableStateOf(false) }
    var found by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    var editing by remember { mutableStateOf(false) }
    val snack = remember { SnackbarHostState() }
    val note by ui.model.note.collectAsState()

    DisposableEffect(page) {
        page.onDownload = { ui.newDownload = it }
        onDispose { page.onDownload = null }
    }
    // The first Browse: the last page, or a blank one with the address field ready to type in. uBlock Origin is let
    // start first, so the page's ads never load.
    LaunchedEffect(page) {
        if (page.url.isNotEmpty()) return@LaunchedEffect
        val last = Browser.lastPage(ctx)
        if (last == null) {
            focus.requestFocus()
            return@LaunchedEffect
        }
        withTimeoutOrNull(30_000) { Gecko.ubo.first { it != null } }
        page.go(last)
    }
    LaunchedEffect(note) { note?.let { snack.showSnackbar(it.text) } }
    BackHandler {
        when {
            editing -> editing = false
            page.canBack -> page.session.goBack()
            else -> ui.back()
        }
    }

    // A Surface, so the address row's icons take the theme's colour (light and dark).
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
    Column(Modifier.fillMaxSize().statusBarsPadding().imePadding()) {
        AddressRow(page, focus, editing = { editing = it }, onList = { ui.back() }, onShield = { shield = true }, onMenu = { menu = true })
        Box(Modifier.weight(1f).fillMaxWidth()) {
            AndroidView(
                factory = { c -> GeckoView(c).apply { setSession(page.session) } },
                onRelease = { it.releaseSession() },
                modifier = Modifier.fillMaxSize().testTag("page"),
            )
            if (page.loading) LinearProgressIndicator(Modifier.fillMaxWidth().align(Alignment.TopCenter))
            problem?.let { Text(it, Modifier.align(Alignment.Center).padding(24.dp), color = MaterialTheme.colorScheme.error) }
            SnackbarHost(snack, Modifier.align(Alignment.BottomCenter))
        }
        BottomBar(page, onDownloads = { ui.home() }, onFound = { found = true })
        MainMenu(ui, menu) { menu = false }
    }
    }
    if (shield) ShieldPanel(page) { shield = false }
    if (found) FoundSheet(ui, page) { found = false }
}

/** ← · → · the address, with the shield and its count at its right end · ⟳ · ☰ [42]. */
@Composable
private fun AddressRow(page: Page, focus: FocusRequester, editing: (Boolean) -> Unit, onList: () -> Unit, onShield: () -> Unit, onMenu: () -> Unit) {
    val focusManager = LocalFocusManager.current
    var field by remember { mutableStateOf(TextFieldValue("")) }
    var focused by remember { mutableStateOf(false) }
    LaunchedEffect(page.url, focused) { if (!focused) field = TextFieldValue(shownAddress(page.url)) }
    // A page the app opened (an address typed, the last page): the field shows its address, the keyboard goes. A page
    // that changes its own address while you type leaves the field alone.
    LaunchedEffect(page.opened) { if (page.opened > 0 && focused) focusManager.clearFocus() }
    Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        TipButton(Icons.AutoMirrored.Outlined.ArrowBack, "Back", "Back: the page before (from the first page, the list)") {
            if (page.canBack) page.session.goBack() else onList()
        }
        TipButton(Icons.AutoMirrored.Outlined.ArrowForward, "Forward", "Forward: the page after", enabled = page.canForward) { page.session.goForward() }
        Row(
            Modifier.weight(1f).height(44.dp).background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(22.dp))
                .padding(start = 14.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BasicTextField(
                field, { field = it },
                singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface),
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
                    if (it.isFocused) field = TextFieldValue(page.url, TextRange(0, page.url.length))
                }.semantics { contentDescription = "Address" },
                decorationBox = { inner ->
                    Box(contentAlignment = Alignment.CenterStart) {
                        when {
                            field.text.isEmpty() -> Text("Search or type a web address", color = MaterialTheme.colorScheme.onSurfaceVariant,
                                                         maxLines = 1, overflow = TextOverflow.Ellipsis)
                            // Not editing: the address ends in an ellipsis before the shield, never half under it.
                            !focused -> Text(field.text, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        if (focused || field.text.isEmpty()) inner()
                    }
                },
            )
            ShieldChip(page.blocked, onShield)
        }
        TipButton(Icons.Outlined.Refresh, "Reload", "Reload: load this page again and look through it again") { page.reload() }
        MenuButton(onMenu)
    }
}

/** The address as the row shows it when not editing: without its scheme. */
private fun shownAddress(url: String) = url.removePrefix("https://").removePrefix("http://").removeSuffix("/")

/** The ad blocker's shield and how many it blocked on this page [43]. */
@Composable
private fun ShieldChip(count: Int, onClick: () -> Unit) {
    Row(
        Modifier.height(34.dp).background(MaterialTheme.colorScheme.secondaryContainer, RoundedCornerShape(17.dp))
            .clickable(onClick = onClick).padding(horizontal = 10.dp).testTag("shield")
            .semantics { contentDescription = "Ad blocker, $count blocked" },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Outlined.Shield, contentDescription = null, modifier = Modifier.size(18.dp), tint = MaterialTheme.colorScheme.onSecondaryContainer)
        Spacer(Modifier.width(4.dp))
        Text("$count", style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSecondaryContainer)
    }
}

/** Downloads (back to the list) and Found on this page (N), filled [42, 44]. */
@Composable
private fun BottomBar(page: Page, onDownloads: () -> Unit, onFound: () -> Unit) {
    Surface(color = MaterialTheme.colorScheme.surface) {
        Row(
            Modifier.fillMaxWidth().navigationBarsPadding().padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedButton(onClick = onDownloads, modifier = Modifier.height(48.dp)) {
                Icon(Icons.AutoMirrored.Outlined.List, contentDescription = null)
                Spacer(Modifier.width(8.dp))
                Text("Downloads")
            }
            Button(onClick = onFound, modifier = Modifier.weight(1f).height(48.dp)) {
                Text("Found on this page (${foundCount(page)})", maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

fun foundCount(page: Page) = page.items.size + page.files.count { it.size == null || it.size >= page.minSize.toULong() }

/** The ad blocker's panel near the top [43]: what it blocked here, and its switch for this site. */
@Composable
private fun ShieldPanel(page: Page, onClose: () -> Unit) {
    val ctx = LocalContext.current
    val host = Uri.parse(page.url).host.orEmpty()
    var on by remember { mutableStateOf(Browser.blocksAds(ctx, page.url)) }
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
                            Text("Ad blocker", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                            Secondary("uBlock Origin's filter lists")
                        }
                    }
                    Row(Modifier.padding(vertical = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("${page.blocked}", fontSize = 40.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(end = 16.dp))
                        Column {
                            Text("blocked on this page", style = MaterialTheme.typography.bodyLarge)
                            Secondary("ads, trackers, pop-ups")
                        }
                    }
                    HorizontalDivider()
                    Row(Modifier.padding(top = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(if (host.isEmpty()) "Block ads" else "Block ads on $host", Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                        Switch(on, { now ->
                            on = now
                            Browser.setBlocksAds(ctx, page.url, now)
                            page.reload()
                        }, modifier = Modifier.testTag("block-ads"), enabled = host.isNotEmpty())
                    }
                    Text("Off: this site loads its ads; remembered for this site only.", Modifier.padding(top = 8.dp),
                         style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}
