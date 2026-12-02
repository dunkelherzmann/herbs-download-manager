package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CleaningServices
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.ui.unit.sp
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.browser.Favorite
import com.herbertcisneros.herbsdownloadmanager.browser.Places
import com.herbertcisneros.herbsdownloadmanager.browser.Visit
import kotlinx.coroutines.withTimeoutOrNull
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

private const val BACK_TO_BROWSER = "Back: return to the browser"

/**
 * History (layout.md [49, 50]): the pages visited in the browser, newest first, by day; Search; ✕ takes one out with
 * Undo; Clear History… asks how far back. Reached from the browser's ☰; a tap opens the page there.
 */
@Composable
fun HistoryScreen(ui: Ui) {
    val places = ui.model.places
    val visits by places.history.collectAsState()
    var menu by remember { mutableStateOf(false) }
    var searching by rememberSaveable { mutableStateOf(false) }
    var search by rememberSaveable { mutableStateOf("") }
    var clearing by remember { mutableStateOf(false) }
    BackHandler(enabled = searching) { searching = false; search = "" }
    val shown = if (searching && search.isNotEmpty()) visits.filter { it.title.contains(search, true) || it.url.contains(search, true) } else visits

    Scaffold(
        topBar = {
            if (searching) SearchHeader(
                search, { search = it }, onClose = { searching = false; search = "" }, onMenu = { menu = true },
                placeholder = "Search History", backTip = "Back: close the search and show every page",
                clearTip = "Clear search: empty the field and show every page",
            ) { MainMenu(ui, menu) { menu = false } }
            else Header("History", pagesText(visits.size), onBack = { ui.back() }, onMenu = { menu = true }, backTip = BACK_TO_BROWSER) {
                TipButton(Icons.Outlined.Search, "Search History", "Search History: show only pages whose title or address holds some text",
                          enabled = visits.isNotEmpty()) { searching = true }
                MainMenu(ui, menu) { menu = false }
            }
        },
        snackbarHost = { NoteSnack(ui) },
    ) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            if (!searching) {
                CommandRow { Command(Icons.Outlined.CleaningServices, "Clear History…", visits.isNotEmpty()) { clearing = true } }
                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
            }
            if (visits.isEmpty()) {
                EmptyPlaces(Icons.Outlined.History, "No pages yet", "Pages you visit show here, newest first. Incognito pages don't.")
                return@Column
            }
            val ctx = LocalContext.current
            val now = System.currentTimeMillis()
            LazyColumn(Modifier.fillMaxSize().testTag("history"), contentPadding = PaddingValues(bottom = 80.dp)) {
                shown.groupBy { startOfDay(it.at) }.forEach { (day, list) ->
                    item(key = "day:$day") {
                        Text(dayTitle(day, now), Modifier.padding(start = 16.dp, top = 16.dp, bottom = 4.dp),
                             style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
                    }
                    items(list, key = { it.url }) { v ->
                        val name = v.title.ifBlank { Places.siteOf(v.url) }
                        PlaceRow(v.url, name, "${Places.siteOf(v.url)} · ${android.text.format.DateFormat.getTimeFormat(ctx).format(Date(v.at))}",
                                 onOpen = { openInBrowser(ui, v.url) }) {
                            TipButton(Icons.Outlined.Close, "Remove $name from History", "Remove from History: take this page out (Undo brings it back)") {
                                val gone = places.removeVisit(v.url) ?: return@TipButton
                                ui.model.showNote("“$name” removed", "Undo") { places.restoreVisit(gone) }
                            }
                        }
                    }
                }
                if (searching && search.isNotEmpty()) item(key = "count") {
                    Text("${shown.size} of ${pagesText(visits.size, "none")} hold “$search”", Modifier.fillMaxWidth().padding(16.dp),
                         style = MaterialTheme.typography.bodySmall, fontStyle = FontStyle.Italic,
                         color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
                }
            }
        }
    }
    if (clearing) ClearHistoryQuestion(places) { clearing = false }
}

/** Clear History? [50]: Last hour (the default), Today or Everything, each with how many pages it takes; Cancel the default. */
@Composable
private fun ClearHistoryQuestion(places: Places, onDismiss: () -> Unit) {
    val now = remember { System.currentTimeMillis() }
    val ranges = listOf("Last hour" to now - 3_600_000L, "Today" to startOfDay(now), "Everything" to 0L)
    var since by remember { mutableLongStateOf(ranges[0].second) }
    TopAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Clear History?") },
        text = {
            Column {
                Text("Takes visited pages out of History. Favorites, downloads and sign-ins stay.")
                Column(Modifier.padding(top = 8.dp).selectableGroup()) {
                    for ((title, from) in ranges) Choice(title, pagesText(places.countSince(from)), since == from) { since = from }
                }
            }
        },
        dismissButton = {
            val ctx = LocalContext.current
            TextButton(colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.onSurface), onClick = {
                // The last page goes too when it was in the range: Browse doesn't reopen a page just cleared.
                val last = Browser.lastPage(ctx)
                if (last != null && places.history.value.any { it.url == last && it.at >= since }) Browser.forgetLastPage(ctx)
                places.clearSince(since)
                onDismiss()
            }, enabled = places.countSince(since) > 0) { Text("Clear") }
        },
        confirmButton = { Button(onClick = onDismiss) { Text("Cancel") } },
    )
}

/**
 * Favorites (layout.md [51]): name and address, newest added last; a tap opens the page in the browser, ✎ opens Edit
 * Favorite (rename, Remove with Undo).
 */
@Composable
fun FavoritesScreen(ui: Ui) {
    val places = ui.model.places
    val favorites by places.favorites.collectAsState()
    var menu by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf<Favorite?>(null) }
    Scaffold(
        topBar = {
            Header("Favorites", pagesText(favorites.size), onBack = { ui.back() }, onMenu = { menu = true }, backTip = BACK_TO_BROWSER) {
                MainMenu(ui, menu) { menu = false }
            }
        },
        snackbarHost = { NoteSnack(ui) },
    ) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            if (favorites.isEmpty()) {
                EmptyPlaces(Icons.Outlined.StarOutline, "No favorites yet", "While browsing, choose ☰ ▸ Add to Favorites to keep the page here.")
                return@Column
            }
            LazyColumn(Modifier.fillMaxSize().testTag("favorites"), contentPadding = PaddingValues(top = 8.dp, bottom = 80.dp)) {
                items(favorites, key = { it.url }) { f ->
                    PlaceRow(f.url, f.name, shortAddress(f.url), onOpen = { openInBrowser(ui, f.url) }) {
                        TipButton(Icons.Outlined.Edit, "Edit ${f.name}", "Edit Favorite: rename this favorite or remove it") { editing = f }
                    }
                }
                item(key = "hint") {
                    Text("While browsing, ☰ ▸ Add to Favorites keeps the page you're on here.", Modifier.padding(16.dp),
                         style = MaterialTheme.typography.bodySmall, fontStyle = FontStyle.Italic, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
    editing?.let { f -> EditFavorite(ui, f) { editing = null } }
}

/** Edit Favorite: the Name field (focused), the address it opens, and Remove · Cancel · Save. */
@Composable
private fun EditFavorite(ui: Ui, f: Favorite, onDismiss: () -> Unit) {
    val places = ui.model.places
    var name by remember { mutableStateOf(TextFieldValue(f.name, TextRange(f.name.length))) }
    val focus = remember { FocusRequester() }
    val keyboard = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
    // Asked until the field has had the focus once; then it's the person's to move.
    var hadFocus by remember { mutableStateOf(false) }
    TopAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Edit Favorite") },
        text = {
            Column {
                OutlinedTextField(name, { name = it }, label = { Text("Name") }, singleLine = true,
                                  modifier = Modifier.fillMaxWidth().focusRequester(focus).testTag("favorite-name")
                                      .onFocusChanged { if (it.isFocused) hadFocus = true }
                                      // Focused once it's laid out in the dialog's window (a request before that is lost).
                                      .onGloballyPositioned { if (!hadFocus) { focus.requestFocus(); keyboard?.show() } })
                Text(shortAddress(f.url), Modifier.padding(top = 12.dp), style = MaterialTheme.typography.bodyMedium,
                     maxLines = 2, overflow = TextOverflow.Ellipsis)
                Secondary("The address of the page it opens")
            }
        },
        // Remove apart at the left, in the text's colour; Cancel · Save at the right.
        startButton = {
            TextButton(onClick = {
                onDismiss()
                val (at, gone) = places.removeFavorite(f.url) ?: return@TextButton
                ui.model.showNote("“${gone.name}” removed", "Undo") { places.restoreFavorite(at, gone) }
            }, colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.onSurface)) { Text("Remove") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
        confirmButton = {
            Button(onClick = { places.renameFavorite(f.url, name.text.trim()); onDismiss() }, enabled = name.text.isNotBlank()) { Text("Save") }
        },
    )
}

/** A row of History or Favorites: the site's letter, the name over a line, and the row's own button at its end. */
@Composable
private fun PlaceRow(url: String, name: String, line: String, onOpen: () -> Unit, button: @Composable () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onOpen).padding(start = 16.dp, end = 4.dp, top = 6.dp, bottom = 6.dp).testTag("place:$url"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SiteLetter(url)
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Text(name, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyLarge.copy(letterSpacing = 0.sp))
            Secondary(line)
        }
        button()
    }
}

/** The site's small icon: its first letter on a tile. */
@Composable
private fun SiteLetter(url: String) {
    Box(Modifier.size(32.dp).background(MaterialTheme.colorScheme.surfaceContainerHighest, RoundedCornerShape(8.dp)), contentAlignment = Alignment.Center) {
        Text(Places.letterOf(url), style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.Bold,
             color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/** An empty History or Favorites: a sign, what it is, and how it fills. */
@Composable
private fun EmptyPlaces(icon: androidx.compose.ui.graphics.vector.ImageVector, title: String, text: String) {
    Column(Modifier.fillMaxSize().padding(horizontal = 32.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Spacer(Modifier.weight(0.6f))
        Box(Modifier.size(72.dp).framed(), contentAlignment = Alignment.Center) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(36.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.height(16.dp))
        Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(6.dp))
        Text(text, textAlign = TextAlign.Center, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.weight(1f))
    }
}

/**
 * The note after an action ("“Blender 4.3” removed" with Undo) floating at the foot of a screen without a footer
 * (the browser, History, Favorites) [53]: a few seconds, longer with an Undo.
 */
@Composable
fun NoteSnack(ui: Ui, modifier: Modifier = Modifier) {
    val snack = remember { SnackbarHostState() }
    val note by ui.model.note.collectAsState()
    LaunchedEffect(note) {
        val n = note ?: return@LaunchedEffect
        // A note lives its few seconds from when it was made (as the footer's, NoteBar), wherever it's shown: one
        // left on a screen you went away from doesn't come back on the next.
        val left = (if (n.action != null) 8000L else 4000L) - (System.nanoTime() - n.stamp) / 1_000_000
        val answer = if (left > 0) withTimeoutOrNull(left) { snack.showSnackbar(n.text, n.action, duration = SnackbarDuration.Indefinite) } else null
        ui.model.clearNote(n)
        if (answer == SnackbarResult.ActionPerformed) n.run?.invoke()
    }
    SnackbarHost(snack, modifier)
}

/** A tap in History or Favorites: the page opens in the browser (the incognito page while Incognito is on). */
private fun openInBrowser(ui: Ui, url: String) {
    Browser.shown(ui.model.ctx).go(url)
    ui.back()
    if (ui.screen != Screen.Browse) ui.go(Screen.Browse)
}

/** "7 pages", "1 page", or `none` for none ("none yet" in a header). */
fun pagesText(n: Int, none: String = "none yet") = when (n) {
    0 -> none
    1 -> "1 page"
    else -> "$n pages"
}

/** An address as Favorites shows it: without its scheme, "www." or a closing slash. */
private fun shortAddress(url: String) = url.substringAfter("://").removePrefix("www.").removeSuffix("/")

private fun startOfDay(at: Long): Long = Calendar.getInstance().apply {
    timeInMillis = at
    set(Calendar.HOUR_OF_DAY, 0); set(Calendar.MINUTE, 0); set(Calendar.SECOND, 0); set(Calendar.MILLISECOND, 0)
}.timeInMillis

/** "Today", "Yesterday", then the weekday and date ("Monday, November 30"; with the year when it isn't this one's). */
private fun dayTitle(day: Long, now: Long): String {
    val today = startOfDay(now)
    val yesterday = Calendar.getInstance().apply { timeInMillis = today; add(Calendar.DAY_OF_YEAR, -1) }.timeInMillis
    val sameYear = Calendar.getInstance().apply { timeInMillis = day }.get(Calendar.YEAR) == Calendar.getInstance().apply { timeInMillis = now }.get(Calendar.YEAR)
    return when (day) {
        today -> "Today"
        yesterday -> "Yesterday"
        else -> SimpleDateFormat(if (sameYear) "EEEE, MMMM d" else "EEEE, MMMM d, yyyy", Locale.getDefault()).format(Date(day))
    }
}
