package com.herbertcisneros.herbsdownloadmanager.ui

import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.tn
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.InsertDriveFile
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.DeleteForever
import androidx.compose.material.icons.outlined.DeleteSweep
import androidx.compose.material.icons.outlined.Deselect
import androidx.compose.material.icons.outlined.RestoreFromTrash
import androidx.compose.material.icons.outlined.SelectAll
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
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.core.bytesText

/** Herb's DM's own Trash (layout.md, decision 2): Restore, Delete Forever, Empty Trash; Select all and Deselect all as in Downloads. */
@Composable
fun TrashScreen(ui: Ui) {
    val model = ui.model
    val items by model.trash.collectAsState()
    val picked = remember { mutableStateListOf<ULong>() }
    // The files to delete for good, and whether Empty trash asked: its question is its own even when the files
    // picked are all of them (Delete permanently with every file picked asked "Empty the trash?").
    var ask by remember { mutableStateOf<Pair<List<ULong>, Boolean>?>(null) }
    LaunchedEffect(Unit) { model.refreshTrash() }
    LaunchedEffect(items) { picked.retainAll(items.map { it.id }.toSet()) }
    val total = items.sumOf { it.size }
    val count = tn("trash.files", items.size)
    val allPicked = items.isNotEmpty() && picked.containsAll(items.map { it.id })
    TabScaffold(ui, t("trash.title"), "$count · ${bytesText(total)}", titleEnd = {
        // Select all, or Deselect all once every file is picked (Downloads' selection has both).
        if (allPicked) TipButton(Icons.Outlined.Deselect, t("main.deselectAll"), t("trash.deselectAllTip")) { picked.clear() }
        else if (items.isNotEmpty()) TipButton(Icons.Outlined.SelectAll, t("main.selectAll"), t("trash.selectAllTip")) {
            picked.addAll(items.map { it.id }.filter { it !in picked })
        }
    }, foot = {
        CommandRow {
            Command(Icons.Outlined.RestoreFromTrash, t("trash.restore"), picked.isNotEmpty()) { model.restoreFromTrash(picked.toList()); picked.clear() }
            Command(Icons.Outlined.DeleteForever, t("trash.deleteForever"), picked.isNotEmpty()) { ask = picked.toList() to false }
            Command(Icons.Outlined.DeleteSweep, t("trash.empty"), items.isNotEmpty()) { ask = items.map { it.id } to true }
        }
    }) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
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
                            FileName(item.name)
                            val at = item.deleted.toLong() * 1000
                            val ago = agoText(at)
                            Secondary(t("trash.row", "size" to bytesText(item.size), "folder" to shortFolder(item.folder), "ago" to ago), lines = if (largeText()) 2 else 1)
                        }
                    }
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                }
            }
            Text(
                t("trash.note"),
                Modifier.padding(16.dp), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
    ask?.let { (ids, all) ->
        val bytes = items.filter { it.id in ids }.sumOf { it.size }
        Question(
            if (all) t("trash.emptyQuestion") else t("trash.deleteForeverQuestion"),
            tn("trash.deleteForGood", ids.size, "bytes" to bytesText(bytes)),
            if (all) t("trash.empty") else t("trash.deleteForever"), safeFirst = true, onDismiss = { ask = null },
        ) {
            if (all) model.emptyTrash() else model.deleteForever(ids)
            picked.clear()
            ask = null
        }
    }
}

/** "just now", "5 minutes ago", "2 hours ago", "3 days ago", then the date: in the app's language, not the phone's. */
private fun agoText(at: Long): String {
    val minutes = (System.currentTimeMillis() - at) / 60_000
    return when {
        minutes < 1 -> t("trash.justNow")
        minutes < 60 -> com.herbertcisneros.herbsdownloadmanager.tn("trash.minutesAgo", minutes)
        minutes < 24 * 60 -> com.herbertcisneros.herbsdownloadmanager.tn("trash.hoursAgo", minutes / 60)
        minutes < 7 * 24 * 60 -> com.herbertcisneros.herbsdownloadmanager.tn("trash.daysAgo", minutes / (24 * 60))
        else -> java.text.DateFormat.getDateInstance(java.text.DateFormat.MEDIUM, java.util.Locale.forLanguageTag(com.herbertcisneros.herbsdownloadmanager.Words.code)).format(java.util.Date(at))
    }
}
