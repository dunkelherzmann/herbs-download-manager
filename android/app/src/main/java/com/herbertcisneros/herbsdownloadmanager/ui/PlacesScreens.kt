package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.material3.OutlinedButton
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.BoxWithConstraints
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
import com.herbertcisneros.herbsdownloadmanager.Words
import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.tn
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.browser.Favorite
import com.herbertcisneros.herbsdownloadmanager.browser.Places
import com.herbertcisneros.herbsdownloadmanager.browser.Visit
import kotlinx.coroutines.withTimeoutOrNull
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

private val BACK_TO_BROWSER get() = t("places.backToBrowser")

/**
 * History (layout.md [49, 50]): the pages visited in the browser, newest first, by day; Search; ✕ takes one out with
 * Undo; Clear History… asks how far back. Reached from the browser's ☰; a tap opens the page there.
 */
@Composable
fun HistoryScreen(ui: Ui) {
    val places = ui.model.places
    val visits by places.history.collectAsState()
    var search by rememberSaveable { mutableStateOf("") }
    var clearing by remember { mutableStateOf(false) }
    BackHandler(enabled = search.isNotEmpty()) { search = "" }
    val searching = search.isNotEmpty()
    val shown = if (searching) visits.filter { it.title.contains(search, true) || it.url.contains(search, true) } else visits

    var typing by remember { mutableStateOf(false) }
    TabScaffold(ui, t("places.history.title"), pagesText(visits.size), typing = typing, foot = {
        // Search History beside Clear History… over the button row [49, 50]. At large text the button takes a line of
        // its own: beside it, the field was too narrow for its hint.
        val field: @Composable (Modifier) -> Unit = { m ->
            FieldPill(search, { search = it }, t("places.history.search"), Icons.Outlined.Search, clearLabel = t("places.history.clearSearch.label"),
                      clearTip = t("places.history.clearSearch.tip"), modifier = m.testTag("search")
                          .onFocusChanged { typing = it.isFocused },
                      enabled = visits.isNotEmpty())
        }
        val clear: @Composable () -> Unit = {
            OutlinedButton(onClick = { clearing = true }, enabled = visits.isNotEmpty(), modifier = Modifier.height(fieldButtonHeight()),
                           contentPadding = PaddingValues(horizontal = 14.dp)) {
                Icon(Icons.Outlined.CleaningServices, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp)); Text(t("places.history.clear"), fontWeight = FontWeight.Bold)
            }
        }
        // While typing the row goes under the keyboard: a margin keeps Clear History…'s edge clear of it.
        val edge = Modifier.fillMaxWidth().padding(start = 8.dp, end = 8.dp, top = 4.dp, bottom = if (typing) 4.dp else 0.dp)
        if (largeText()) Column(edge, verticalArrangement = Arrangement.spacedBy(4.dp), horizontalAlignment = Alignment.End) {
            field(Modifier.fillMaxWidth())
            clear()
        } else Row(edge, horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            field(Modifier.weight(1f))
            clear()
        }
    }) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            if (visits.isEmpty()) {
                EmptyPlaces(Icons.Outlined.History, t("places.history.empty.title"), t("places.history.empty.text"))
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
                            TipButton(Icons.Outlined.Close, t("places.history.remove.label", "name" to name), t("places.history.remove.tip")) {
                                val gone = places.removeVisit(v.url) ?: return@TipButton
                                ui.model.showNote(t("places.removed", "name" to name), t("common.undo")) { places.restoreVisit(gone) }
                            }
                        }
                    }
                }
                if (searching) item(key = "count") {
                    Text(tn("places.history.holding", shown.size, "shown" to shown.size, "total" to pagesText(visits.size, t("places.none")), "search" to search), Modifier.fillMaxWidth().padding(16.dp),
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
    val ranges = listOf(t("places.clear.lastHour") to now - 3_600_000L, t("places.clear.today") to startOfDay(now), t("places.clear.everything") to 0L)
    var since by remember { mutableLongStateOf(ranges[0].second) }
    TopAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(t("places.clear.title")) },
        text = {
            Column {
                Text(t("places.clear.text"))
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
            }, enabled = places.countSince(since) > 0) { Text(t("places.clear.go")) }
        },
        confirmButton = { Button(onClick = onDismiss) { Text(t("common.cancel")) } },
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
    var editing by remember { mutableStateOf<Favorite?>(null) }
    TabScaffold(ui, t("places.favorites.title"), pagesText(favorites.size)) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            if (favorites.isEmpty()) {
                EmptyPlaces(Icons.Outlined.StarOutline, t("places.favorites.empty.title"), t("places.favorites.empty.text"))
                return@Column
            }
            LazyColumn(Modifier.fillMaxSize().testTag("favorites"), contentPadding = PaddingValues(top = 8.dp, bottom = 80.dp)) {
                items(favorites, key = { it.url }) { f ->
                    PlaceRow(f.url, f.name, shortAddress(f.url), onOpen = { openInBrowser(ui, f.url) }) {
                        TipButton(Icons.Outlined.Edit, t("places.favorites.edit.label", "name" to f.name), t("places.favorites.edit.tip")) { editing = f }
                    }
                }
                item(key = "hint") {
                    Text(t("places.favorites.hint"), Modifier.padding(16.dp),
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
        title = { Text(t("places.edit.title")) },
        text = {
            Column {
                OutlinedTextField(name, { name = it }, label = { Text(t("places.edit.name")) }, singleLine = true,
                                  modifier = Modifier.fillMaxWidth().focusRequester(focus).testTag("favorite-name")
                                      .onFocusChanged { if (it.isFocused) hadFocus = true }
                                      // Focused once it's laid out in the dialog's window (a request before that is lost).
                                      .onGloballyPositioned { if (!hadFocus) { focus.requestFocus(); keyboard?.show() } })
                Text(shortAddress(f.url), Modifier.padding(top = 12.dp), style = MaterialTheme.typography.bodyMedium,
                     maxLines = 2, overflow = TextOverflow.Ellipsis)
                Secondary(t("places.edit.address"))
            }
        },
        // Remove apart at the left, in the text's colour; Cancel · Save at the right.
        startButton = {
            TextButton(onClick = {
                onDismiss()
                val (at, gone) = places.removeFavorite(f.url) ?: return@TextButton
                ui.model.showNote(t("places.removed", "name" to gone.name), t("common.undo")) { places.restoreFavorite(at, gone) }
            }, colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.onSurface)) { Text(t("common.remove")) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(t("common.cancel")) } },
        confirmButton = {
            Button(onClick = { places.renameFavorite(f.url, name.text.trim()); onDismiss() }, enabled = name.text.isNotBlank()) { Text(t("common.save")) }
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
            // At large text the name takes two lines and a History row's time a line of its own, rather than be cut.
            Text(name, maxLines = if (largeText()) 2 else 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyLarge.copy(letterSpacing = 0.sp))
            if (largeText() && " · " in line) PartsText(line, MaterialTheme.typography.bodySmall, MaterialTheme.colorScheme.onSurfaceVariant)
            else Secondary(line)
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
fun EmptyPlaces(icon: androidx.compose.ui.graphics.vector.ImageVector, title: String, text: String, above: Float = 0.6f) {
    // It scrolls where large text makes it taller than the screen's middle: its end sat behind the commands.
    BoxWithConstraints(Modifier.fillMaxSize()) {
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).heightIn(min = maxHeight).padding(horizontal = 32.dp, vertical = 8.dp),
           horizontalAlignment = Alignment.CenterHorizontally) {
        Spacer(Modifier.weight(above))
        Box(Modifier.size(72.dp).framed(), contentAlignment = Alignment.Center) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(36.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.height(16.dp))
        // Centred over its text where large text wraps it too.
        Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center)
        Spacer(Modifier.height(6.dp))
        Text(text, textAlign = TextAlign.Center, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.testTag("empty-text"))
        Spacer(Modifier.weight(1f))
    }
    }
}

/**
 * The note after an action ("“Blender 4.3” removed" with Undo) floating at the foot of every screen
 * (every tab, the browser and Found on this page) [53]: a few seconds, longer with an Undo.
 */
@Composable
fun NoteSnack(ui: Ui, modifier: Modifier = Modifier) {
    val snack = remember { SnackbarHostState() }
    val note by ui.model.note.collectAsState()
    LaunchedEffect(note) {
        val n = note ?: return@LaunchedEffect
        // A note lives its few seconds from when it was made, wherever it shows: one left on a
        // screen you went away from doesn't start again on the next (bugs.md 2026-12-02).
        val left = (if (n.action != null) 8000L else 4000L) - (System.nanoTime() - n.stamp) / 1_000_000
        val answer = if (left > 0) withTimeoutOrNull(left) { snack.showSnackbar(n.text, n.action, duration = SnackbarDuration.Indefinite) } else null
        ui.model.clearNote(n)
        if (answer == SnackbarResult.ActionPerformed) n.run?.invoke()
    }
    SnackbarHost(snack, modifier)
}

/** A tap in History or Favorites: the page opens in the web tab that opened this one, or in a new tab. */
private fun openInBrowser(ui: Ui, url: String) {
    ui.back()
    ui.openPage(url, newTab = ui.screen !is Screen.Web)
}

/** "7 pages", "1 page", or `none` for none ("none yet" in a header). */
fun pagesText(n: Int, none: String = t("places.noneYet")) = if (n == 0) none else tn("places.pages", n)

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
        today -> t("places.today")
        yesterday -> t("places.yesterday")
        else -> SimpleDateFormat(if (sameYear) t("places.dayFormat") else t("places.dayYearFormat"), Locale.forLanguageTag(Words.code)).format(Date(day))
    }
}
