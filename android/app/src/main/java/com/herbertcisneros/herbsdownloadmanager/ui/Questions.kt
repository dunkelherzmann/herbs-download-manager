package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.core.CoreException
import com.herbertcisneros.herbsdownloadmanager.core.expandBatch
import com.herbertcisneros.herbsdownloadmanager.core.findLinks

/** The questions and small forms over a screen. Each ends at its last line; Cancel is the safe default. */
@Composable
fun Questions(ui: Ui, ask: Ask) {
    val model = ui.model
    val done = { ui.ask = null }
    fun row(id: ULong) = model.rows.value.firstOrNull { it.id == id }
    when (ask) {
        Ask.About -> AboutDialog(done)
        Ask.Quit -> Question(
            "Quit Herb's DM", "Downloads are running.\nPause them and quit? They go on the next time you open Herb's DM.",
            "Quit", safeFirst = true, onDismiss = done,
        ) { done(); quit(ui) }
        is Ask.Delete -> DeleteQuestion(ui, ask.ids, done)
        is Ask.PauseAnyway -> {
            val names = model.rows.value.filter { it.id in ask.ids && !it.resumable }.joinToString { "“${it.name}”" }
            Question(
                "Pause anyway?", "$names can't resume: the server doesn't allow it, so it will start over when resumed. Pause anyway?",
                "Pause Anyway", safeFirst = true, onDismiss = done,
            ) { done(); model.pause(ask.ids) }
        }
        is Ask.Restart -> Question(
            "Restart?", "The downloaded data is discarded and the download starts again from the beginning.",
            "Restart", safeFirst = true, onDismiss = done,
        ) { done(); model.restart(ask.ids) }
        is Ask.Rename -> row(ask.id)?.let { r ->
            TextQuestion("Rename", "Name", r.name, "Rename", done) { name ->
                try {
                    model.core.renameFile(ask.id, name); model.refresh(); null
                } catch (e: CoreException) { e.text() }
            }
        } ?: done()
        is Ask.Move -> row(ask.id)?.let { r ->
            TextQuestion("Move To", "Folder", r.folder, "Move", done) { folder ->
                try {
                    model.core.moveFile(ask.id, folder); model.refresh(); null
                } catch (e: CoreException) { e.text() }
            }
        } ?: done()
        is Ask.Note -> row(ask.id)?.let { r ->
            TextQuestion("Note", "Note", r.note, "Save", done, allowEmpty = true) { note ->
                model.core.setNote(ask.id, note); model.refresh(); null
            }
        } ?: done()
        is Ask.AddMirror -> TextQuestion("Add Mirror", "Link to the same file on another server", "", "Add", done) { text ->
            val links = findLinks(text)
            if (links.isEmpty()) "That isn't a web link."
            else {
                val n = model.core.addMirrors(ask.id, links)
                model.refresh()
                model.showNote(if (n == 0u) "No new mirror" else "$n mirror${if (n == 1u) "" else "s"} added")
                null
            }
        }
        Ask.Batch -> TextQuestion("Batch Download", "Link with a range, like https://example.com/file[01-20].jpg", "", "Next", done) { text ->
            try {
                val links = expandBatch(text)
                ui.go(Screen.AddLinks(links, "Batch Download")); null
            } catch (e: CoreException) { e.text() }
        }
    }
}

fun CoreException.text(): String = when (this) {
    is CoreException.Io -> text
    is CoreException.Message -> text
}

/** A question with a safe Cancel (the default, filled when `safeFirst`) and the action. */
@Composable
fun Question(title: String, text: String, action: String, safeFirst: Boolean = false, onDismiss: () -> Unit, onAction: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(text) },
        dismissButton = { if (safeFirst) TextButton(onClick = onAction) { Text(action) } else TextButton(onClick = onDismiss) { Text("Cancel") } },
        confirmButton = { if (safeFirst) Button(onClick = onDismiss) { Text("Cancel") } else Button(onClick = onAction) { Text(action) } },
    )
}

/** A one-field form; `apply` returns why it can't, or null when done. */
@Composable
fun TextQuestion(title: String, label: String, initial: String, action: String, onDismiss: () -> Unit, allowEmpty: Boolean = false, apply: (String) -> String?) {
    var text by remember { mutableStateOf(initial) }
    var problem by remember { mutableStateOf<String?>(null) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            OutlinedTextField(
                text, { text = it; problem = null }, label = { Text(label) }, isError = problem != null,
                supportingText = problem?.let { { Text(it) } }, modifier = Modifier.fillMaxWidth(),
            )
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
        confirmButton = {
            Button(onClick = { problem = apply(text.trim()); if (problem == null) onDismiss() }, enabled = allowEmpty || text.isNotBlank()) { Text(action) }
        },
    )
}

/** Delete (layout.md): remove only the entries (the default), or also move the files to Herb's DM's own Trash. */
@Composable
private fun DeleteQuestion(ui: Ui, ids: List<ULong>, onDismiss: () -> Unit) {
    var files by remember { mutableStateOf(false) }
    val n = ids.size
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Delete $n download${if (n == 1) "" else "s"}?") },
        text = {
            Column(Modifier.selectableGroup()) {
                Choice("Remove only the entries", "The files stay in Download", !files) { files = false }
                Choice("Also move the files to the Trash", "Herb's DM's own Trash: ☰ ▸ Trash", files) { files = true }
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
        confirmButton = {
            Button(onClick = { onDismiss(); ui.selection.removeAll(ids); ui.model.delete(ids, files); if (ui.screen is Screen.Detail) ui.back() }) {
                Text("Delete")
            }
        },
    )
}

@Composable
fun Choice(title: String, line: String?, selected: Boolean, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().selectable(selected, onClick = onClick, role = Role.RadioButton).padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RadioButton(selected = selected, onClick = null)
        Column(Modifier.padding(start = 12.dp)) {
            Text(title)
            if (line != null) Text(line, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}
