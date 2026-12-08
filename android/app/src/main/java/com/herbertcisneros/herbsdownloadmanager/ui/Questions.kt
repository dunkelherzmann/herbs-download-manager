package com.herbertcisneros.herbsdownloadmanager.ui

import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.tn
import androidx.compose.ui.platform.testTag
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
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

/** The questions and small forms over a screen. Each ends at its last line; Cancel, on the left, is the safe default. */
@Composable
fun Questions(ui: Ui, ask: Ask) {
    val model = ui.model
    val done = { ui.ask = null }
    fun row(id: ULong) = model.rows.value.firstOrNull { it.id == id }
    when (ask) {
        Ask.About -> AboutDialog(done)
        Ask.Quit -> Question(
            t("questions.quit.title"), t("questions.quit.text"),
            t("questions.quit.action"), onDismiss = done,
        ) { done(); quit(ui) }
        is Ask.Delete -> DeleteQuestion(ui, ask.ids, done)
        is Ask.PauseAnyway -> {
            val names = model.rows.value.filter { it.id in ask.ids && !it.resumable }.joinToString { "“${it.name}”" }
            Question(
                t("questions.pauseAnyway.title"), t("questions.pauseAnyway.text", "names" to names),
                t("questions.pauseAnyway.action"), onDismiss = done,
            ) { done(); model.pause(ask.ids) }
        }
        is Ask.Restart -> Question(
            t("questions.restart.title"), t("questions.restart.text"),
            t("questions.restart.action"), onDismiss = done,
        ) { done(); model.restart(ask.ids) }
        is Ask.Rename -> row(ask.id)?.let { r ->
            TextQuestion(t("questions.rename"), t("questions.name"), r.name, t("questions.rename"), done) { name ->
                try {
                    model.core.renameFile(ask.id, name); model.refresh(); null
                } catch (e: CoreException) { e.text() }
            }
        } ?: done()
        is Ask.Move -> row(ask.id)?.let { r ->
            TextQuestion(t("questions.moveTo"), t("questions.folder"), r.folder, t("questions.move"), done) { folder ->
                try {
                    model.core.moveFile(ask.id, folder); model.refresh(); null
                } catch (e: CoreException) { e.text() }
            }
        } ?: done()
        is Ask.Note -> row(ask.id)?.let { r ->
            TextQuestion(t("questions.note"), t("questions.note"), r.note, t("common.save"), done, allowEmpty = true) { note ->
                model.core.setNote(ask.id, note); model.refresh(); null
            }
        } ?: done()
        is Ask.AddMirror -> TextQuestion(t("questions.addMirror"), t("questions.mirrorLink"), "", t("questions.add"), done) { text ->
            val links = findLinks(text)
            if (links.isEmpty()) t("questions.notWebLink")
            else {
                val n = model.core.addMirrors(ask.id, links)
                model.refresh()
                model.showNote(if (n == 0u) t("questions.noNewMirror") else tn("questions.mirrorsAdded", n.toInt()))
                null
            }
        }
        Ask.Batch -> TextQuestion(t("questions.batch.title"), t("questions.batch.label"), "", t("questions.next"), done) { text ->
            try {
                val links = expandBatch(text)
                ui.go(Screen.AddLinks(links, t("questions.batch.title"))); null
            } catch (e: CoreException) { e.text() }
        }
    }
}

fun CoreException.text(): String = when (this) {
    is CoreException.Io -> text
    is CoreException.Message -> text
}

/**
 * A question that reads | Cancel | action |, Cancel the default (filled) on the left (enhancements.md 2026-12-08,
 * Herbert: Cancel left of the action, still the default). `safeFirst` no longer changes anything: every question is
 * safe first (TrashScreen and SettingsScreen still pass it).
 */
@Composable
fun Question(
    title: String, text: String, action: String,
    @Suppress("UNUSED_PARAMETER") safeFirst: Boolean = true,
    onDismiss: () -> Unit, onAction: () -> Unit,
) {
    TopAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(text) },
        dismissButton = { CancelButton(onDismiss) },
        confirmButton = { TextButton(onClick = onAction, modifier = Modifier.testTag("question-action")) { Text(action) } },
    )
}

/** A question's Cancel: the filled default, left of the action (its dialog's `dismissButton`). */
@Composable
fun CancelButton(onClick: () -> Unit) =
    Button(onClick = onClick, modifier = Modifier.testTag("question-cancel")) { Text(t("common.cancel")) }

/** A one-field form; `apply` returns why it can't, or null when done. */
@Composable
fun TextQuestion(title: String, label: String, initial: String, action: String, onDismiss: () -> Unit, allowEmpty: Boolean = false, apply: (String) -> String?) {
    var text by remember { mutableStateOf(initial) }
    var problem by remember { mutableStateOf<String?>(null) }
    TopAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            OutlinedTextField(
                text, { text = it; problem = null }, label = { Text(label) }, isError = problem != null,
                supportingText = problem?.let { { Text(it) } }, modifier = Modifier.fillMaxWidth(),
            )
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(t("common.cancel")) } },
        confirmButton = {
            Button(onClick = { problem = apply(text.trim()); if (problem == null) onDismiss() }, enabled = allowEmpty || text.isNotBlank()) { Text(action) }
        },
    )
}

/**
 * Delete (enhancements.md 2026-12-03, Herbert: "Trash sends the file to the bin, while delete deletes it permanently"):
 * the files deleted for good (the default), or only the entries taken off the list (the files stay, and Undo puts the
 * entries back). Deleting can't be undone, so Cancel is the default; Move to Trash is the way to keep them.
 */
@Composable
private fun DeleteQuestion(ui: Ui, ids: List<ULong>, onDismiss: () -> Unit) {
    var files by remember { mutableStateOf(true) }
    val n = ids.size
    TopAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(tn("questions.deleteDownloads", n)) },
        text = {
            Column(Modifier.selectableGroup()) {
                Choice(t("questions.deleteFiles"), t("questions.deleteFilesLine"), files) { files = true }
                Choice(t("questions.removeEntries"), t("questions.removeEntriesLine"), !files) { files = false }
            }
        },
        dismissButton = { CancelButton(onDismiss) },
        confirmButton = { TextButton(onClick = {
            onDismiss(); ui.selection.removeAll(ids)
            if (files) ui.model.deleteForGood(ids) else ui.model.delete(ids, false)
            if (ui.screen is Screen.Detail) ui.back()
        }, modifier = Modifier.testTag("confirm-delete")) { Text(t("common.delete")) } },
    )
}

@Composable
fun Choice(title: String, line: String?, selected: Boolean, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().selectable(selected, onClick = onClick, role = Role.RadioButton).heightIn(min = 48.dp).padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RadioButton(selected = selected, onClick = null)
        // As a page's drop-down choices: the main text colour, 8 dp from the button.
        Column(Modifier.padding(start = 8.dp)) {
            Text(title, color = MaterialTheme.colorScheme.onSurface)
            if (line != null) Text(line, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}
