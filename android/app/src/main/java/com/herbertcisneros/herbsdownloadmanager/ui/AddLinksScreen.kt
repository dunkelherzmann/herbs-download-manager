package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.material3.Icon
import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.tn
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.Icons
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.core.CoreException
import com.herbertcisneros.herbsdownloadmanager.core.bytesText
import com.herbertcisneros.herbsdownloadmanager.core.isStreamLink
import com.herbertcisneros.herbsdownloadmanager.core.linkName
import com.herbertcisneros.herbsdownloadmanager.core.offlineText
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext

/** One link of Add Links, named from its address until the server answers. */
private class Found(val url: String, name: String, val stream: Boolean = false) {
    var name by mutableStateOf(name)
    var size by mutableStateOf<ULong?>(null)
    var offline by mutableStateOf<String?>(null)
    var checked by mutableStateOf(true)
}

/** Add Links (layout.md): the files found in a shared or pasted text, a page, Import Links or Batch Download. */
@Composable
fun AddLinksScreen(ui: Ui, s: Screen.AddLinks) {
    val model = ui.model
    val found = remember(s) { mutableStateListOf<Found>().apply { addAll(s.links.distinct().map { Found(it, linkName(it), isStreamLink(it)) }) } }
    var filter by remember { mutableStateOf("") }
    var mirrors by remember { mutableStateOf(false) }
    var soundOnly by remember { mutableStateOf(false) }
    var status by remember { mutableStateOf<String?>(if (s.page != null) t("addLinks.looking") else null) }
    val folder = remember { model.saveFolder() }

    LaunchedEffect(s) {
        // A page: its files and media, as the core's scan finds them (each already checked).
        if (s.page != null) {
            val scan = withContext(Dispatchers.IO) { runCatching { model.core.scanPage(s.page) } }
            scan.onFailure { status = (it as? CoreException)?.text() ?: it.message }
            scan.getOrNull()?.let { page ->
                found.clear()
                found.addAll(page.found.map { f -> Found(f.url, f.name, f.stream).also { it.size = f.size } })
                status = if (page.found.isEmpty()) t("addLinks.noMedia") else null
            }
            return@LaunchedEffect
        }
        // Several links: each asked about, a few at a time.
        val gate = Semaphore(6)
        found.toList().map { f ->
            async(Dispatchers.IO) {
                gate.withPermit {
                    runCatching { model.core.probe(f.url) }
                        .onSuccess { f.name = it.name; f.size = it.size }
                        .onFailure { f.offline = offlineText((it as? CoreException)?.text() ?: it.message.orEmpty()); f.checked = false }
                }
            }
        }.awaitAll()
    }

    val shown = found.filter { filter.isEmpty() || it.name.contains(filter, true) || it.url.contains(filter, true) }
    val checked = found.filter { it.checked }
    TabScaffold(
        ui, t("addLinks.title"), s.from,
        foot = {
            run {
                Column(Modifier.padding(16.dp, 8.dp)) {
                    val downloads = if (mirrors && checked.isNotEmpty()) 1 else checked.size
                    val withMirror = if (mirrors && checked.size > 1) t("addLinks.withMirror") else ""
                    Text(t("addLinks.checkedLine", "links" to tn("addLinks.linksChecked", checked.size), "downloads" to tn("addLinks.downloads", downloads),
                            "mirror" to withMirror), style = MaterialTheme.typography.bodyMedium)
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                        TextButton(onClick = { ui.back() }) { Text(t("common.cancel")) }
                        OutlinedButton(onClick = { add(ui, checked, folder, mirrors, soundOnly, start = false) }, enabled = checked.isNotEmpty()) { Text(t("addLinks.addToQueue")) }
                        Button(onClick = { add(ui, checked, folder, mirrors, soundOnly, start = true) }, enabled = checked.isNotEmpty()) { Text(t("addLinks.download")) }
                    }
                }
            }
        },
    ) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            OutlinedTextField(filter, { filter = it }, label = { Text(t("addLinks.filter")) }, singleLine = true,
                leadingIcon = { Icon(Icons.Outlined.Search, contentDescription = null) }, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp).testTag("filter"))
            Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                Secondary(t("addLinks.counts", "found" to found.size, "checked" to checked.size), Modifier.weight(1f))
                TextButton(onClick = { val all = shown.all { it.checked }; shown.forEach { it.checked = !all } }) { Text(t("addLinks.checkAll")) }
            }
            status?.let { Secondary(it, Modifier.padding(horizontal = 16.dp)) }
            LazyColumn(Modifier.weight(1f)) {
                items(shown, key = { it.url }) { f ->
                    Row(Modifier.fillMaxWidth().clickable { f.checked = !f.checked }.padding(end = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(f.checked, { f.checked = it }, Modifier.semanticsLabel(t("addLinks.downloadName", "name" to f.name)))
                        Column {
                            Text(f.name, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            val off = f.offline
                            if (off != null) Secondary(off, color = MaterialTheme.colorScheme.error)
                            else Secondary(listOfNotNull(f.size?.let { bytesText(it) }, shortFolder(folder)).joinToString(" · "))
                        }
                    }
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                }
                // The switches follow the list, right under its last row.
                if (checked.size > 1) item("mirrors") { SwitchLine(t("addLinks.mirrors"), mirrors) { mirrors = it } }
                if (checked.any { it.stream }) item("sound") { SwitchLine(t("addLinks.soundOnly"), soundOnly) { soundOnly = it } }
            }
        }
    }
}

@Composable
private fun SwitchLine(text: String, on: Boolean, onChange: (Boolean) -> Unit) =
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, Modifier.weight(1f))
        Switch(on, onChange, Modifier.semanticsLabel(text))
    }

/** Adds the checked links: one download with mirrors, or one each (a taken name kept under a new one, §5.6). */
private fun add(ui: Ui, links: List<Found>, folder: String, mirrors: Boolean, soundOnly: Boolean, start: Boolean) = ui.adding {
    val model = ui.model
    val c = model.settings.value.connections
    if (mirrors) {
        val first = links.first()
        model.add(first.url, links.drop(1).map { it.url }, folder, null, first.size, c, start, null, false, false, null)
    } else {
        for (f in links) model.add(f.url, emptyList(), folder, null, f.size, c, start, null, f.stream, f.stream && soundOnly, null)
    }
    model.showNote(tn("addLinks.added", if (links.size == 1 || mirrors) 1 else links.size))
    ui.back()
}
