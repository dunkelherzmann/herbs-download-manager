package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.foundation.layout.height
import androidx.compose.material3.Surface
import android.text.format.DateUtils
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.InsertDriveFile
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.DeleteForever
import androidx.compose.material.icons.outlined.DeleteSweep
import androidx.compose.material.icons.outlined.RestoreFromTrash
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.core.bytesText

/** Herb's DM's own Trash (layout.md, decision 2): Restore, Delete Forever, Empty Trash. */
@Composable
fun TrashScreen(ui: Ui) {
    val model = ui.model
    val items by model.trash.collectAsState()
    val picked = remember { mutableStateListOf<ULong>() }
    var menu by remember { mutableStateOf(false) }
    var ask by remember { mutableStateOf<List<ULong>?>(null) }
    LaunchedEffect(Unit) { model.refreshTrash() }
    LaunchedEffect(items) { picked.retainAll(items.map { it.id }.toSet()) }
    val total = items.sumOf { it.size }
    val count = "${items.size} file${if (items.size == 1) "" else "s"}"
    Scaffold(topBar = {
        Header("Trash", "$count · ${bytesText(total)}", onBack = { ui.back() }, onMenu = { menu = true }) { MainMenu(ui, menu) { menu = false } }
    }, bottomBar = { NoteBar(ui) }) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            CommandRow {
                Command(Icons.Outlined.RestoreFromTrash, "Restore", picked.isNotEmpty()) { model.restoreFromTrash(picked.toList()); picked.clear() }
                Command(Icons.Outlined.DeleteForever, "Delete Forever", picked.isNotEmpty()) { ask = picked.toList() }
                Command(Icons.Outlined.DeleteSweep, "Empty Trash", items.isNotEmpty()) { ask = items.map { it.id } }
            }
            LazyColumn(Modifier.weight(1f, fill = false)) {
                items(items, key = { it.id.toLong() }) { item ->
                    val on = item.id in picked
                    Row(
                        Modifier.fillMaxWidth()
                            .background(if (on) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent)
                            .clickable { if (on) picked.remove(item.id) else picked.add(item.id) }
                            .padding(16.dp, 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            if (on) Icons.Outlined.CheckCircle else Icons.AutoMirrored.Outlined.InsertDriveFile, null,
                            tint = if (on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Spacer(Modifier.width(16.dp))
                        Column {
                            Text(item.name, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            val at = item.deleted.toLong() * 1000
                            val ago = if (System.currentTimeMillis() - at < 60_000) "just now"
                            else DateUtils.getRelativeTimeSpanString(at, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS)
                            Secondary("${bytesText(item.size)} · from ${shortFolder(item.folder)} · deleted $ago")
                        }
                    }
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                }
            }
            Text(
                "Files stay here until you delete them forever or empty the Trash. Restore puts a file back in its folder and its download back in the list.",
                Modifier.padding(16.dp), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
    ask?.let { ids ->
        val all = ids.size == items.size && items.isNotEmpty()
        val bytes = items.filter { it.id in ids }.sumOf { it.size }
        val n = "${ids.size} file${if (ids.size == 1) "" else "s"}"
        Question(
            if (all) "Empty the Trash?" else "Delete forever?",
            "$n (${bytesText(bytes)}) ${if (ids.size == 1) "is" else "are"} deleted for good. This can't be undone.",
            if (all) "Empty Trash" else "Delete Forever", safeFirst = true, onDismiss = { ask = null },
        ) {
            if (all) model.emptyTrash() else model.deleteForever(ids)
            picked.clear()
            ask = null
        }
    }
}

/** The footer's note on screens without the queue footer ("1 restored", "2 removed" with Undo). */
@Composable
fun NoteBar(ui: Ui) {
    val note by ui.model.note.collectAsState()
    LaunchedEffect(note) {
        val n = note ?: return@LaunchedEffect
        kotlinx.coroutines.delay(if (n.action != null) 8000 else 4000)
        ui.model.clearNote(n)
    }
    // As the main screen's footer: the note with its Undo, never a note without the step it offers.
    note?.let { n ->
        // The footer in the header band's neutral grey (a tonal elevation would tint it with the accent).
        Surface(color = bandColor()) {
            Row(Modifier.fillMaxWidth().navigationBarsPadding().padding(start = 16.dp, end = 12.dp).height(64.dp), verticalAlignment = Alignment.CenterVertically) {
                NoteText(n) { ui.model.clearNote(n); n.run?.invoke() }
            }
        }
    }
}
