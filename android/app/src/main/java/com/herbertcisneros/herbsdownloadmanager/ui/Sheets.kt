package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.material3.ListItemDefaults
import androidx.compose.ui.graphics.Color
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.border
import android.content.ClipData
import android.content.ClipboardManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.FolderOpen
import androidx.compose.material.icons.outlined.Remove
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.browser.Hidden
import com.herbertcisneros.herbsdownloadmanager.browser.YouTube
import com.herbertcisneros.herbsdownloadmanager.core.AddPlan
import com.herbertcisneros.herbsdownloadmanager.core.CoreException
import com.herbertcisneros.herbsdownloadmanager.core.DownloadRow
import com.herbertcisneros.herbsdownloadmanager.core.bytesText
import com.herbertcisneros.herbsdownloadmanager.core.findLinks
import com.herbertcisneros.herbsdownloadmanager.core.isStreamLink
import com.herbertcisneros.herbsdownloadmanager.core.spaceProblem
import com.herbertcisneros.herbsdownloadmanager.isFinished
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What adding a link whose name is taken asks (§5.6). */
private data class Clash(val plan: AddPlan.Clash, val start: Boolean)

/**
 * New Download (layout.md): a bottom sheet over the list or the app that shared the link. The link is checked half a
 * second after typing stops; a resumable file starts downloading at once, so no time is lost while the rest is chosen.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NewDownloadSheet(ui: Ui, request: NewRequest) {
    val model = ui.model
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val clipLink = remember { if (request.url.isEmpty()) findLinks(clipboardText(ctx)).firstOrNull().orEmpty() else request.url }
    var link by remember { mutableStateOf(clipLink) }
    var name by remember { mutableStateOf(request.name.orEmpty()) }
    var nameTyped by remember { mutableStateOf(request.name != null) }
    val mirrors = remember { mutableStateListOf<String>() }
    var folder by remember { mutableStateOf(model.saveFolder()) }
    var connections by remember { mutableStateOf(model.settings.value.connections) }
    var sizeLine by remember { mutableStateOf("") }
    var size by remember { mutableStateOf(request.size) }
    var page by remember { mutableStateOf(false) }
    var soundOnly by remember { mutableStateOf(false) }
    var early by remember { mutableStateOf<ULong?>(null) }
    var clash by remember { mutableStateOf<Clash?>(null) }
    var problem by remember { mutableStateOf<String?>(null) }
    // A YouTube link: the video its player says it plays, in a page run out of sight.
    var youtube by remember { mutableStateOf<YouTube.Look.Video?>(null) }
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val stream = isStreamLink(link.trim())

    fun dropEarly() {
        early?.let { t -> scope.launch(Dispatchers.IO) { model.core.cancelEarly(t) } }
        early = null
    }
    fun dropYouTube() {
        youtube?.let { Hidden.close(it.page) }
        youtube = null
    }
    fun close() {
        dropEarly()
        dropYouTube()
        ui.newDownload = null
    }
    DisposableEffect(Unit) {
        onDispose {
            early?.let { t -> model.scope.launch(Dispatchers.IO) { model.core.cancelEarly(t) } }
            youtube?.let { Hidden.close(it.page) }
        }
    }

    // Checks the link half a second after it stops changing: its name (unless typed), size and resume support.
    LaunchedEffect(link, folder) {
        dropEarly()
        dropYouTube()
        page = false
        val url = link.trim()
        if (findLinks(url).isEmpty()) { sizeLine = if (url.isEmpty()) "" else "Enter a web link (http, https or ftp)"; return@LaunchedEffect }
        if (YouTube.isLink(url)) {
            // android-bugs.md: a pasted YouTube link listed the page's pictures. Its player is asked instead.
            sizeLine = "Looking at the YouTube video…"
            delay(500)
            when (val look = YouTube.look(ctx, url)) {
                is YouTube.Look.Video -> {
                    youtube = look
                    val item = look.item
                    if (!nameTyped) name = "${item.optString("title").ifEmpty { "YouTube video" }}.mp4"
                    size = item.optLong("size").toULong()
                    sizeLine = listOf("YouTube video", item.optString("quality"), lengthText(item.optDouble("seconds")), bytesText(item.optLong("size").toULong()))
                        .filter { it.isNotEmpty() }.joinToString(" · ")
                }
                YouTube.Look.Live -> sizeLine = "A live video: it can be downloaded once the broadcast has ended"
                is YouTube.Look.Problem -> sizeLine = look.text
            }
            return@LaunchedEffect
        }
        sizeLine = "Checking…"
        delay(500)
        // A download a page started is checked as the page asked for it: its cookies and address for the link's site.
        val info = withContext(Dispatchers.IO) {
            request.pageFor(url)?.let { model.core.rememberPage(url, it.cookies.orEmpty(), it.referer.orEmpty()) }
            runCatching { model.core.probe(url) }
        }
        info.onFailure { sizeLine = (it as? CoreException)?.text() ?: it.message.orEmpty() }
        val i = info.getOrNull() ?: return@LaunchedEffect
        if (i.page) {
            page = true
            sizeLine = "A web page: Download lists the files and media on it"
            return@LaunchedEffect
        }
        size = i.size
        if (!nameTyped) name = i.name
        val total = i.size?.let { bytesText(it) }
        var line = when {
            total != null && i.resumable -> "$total, resumable"
            total != null -> "$total, can't resume"
            else -> "size unknown, can't resume"
        }
        // Said now rather than when the download fails (free space).
        val space = i.size?.let { spaceProblem(folder, it) }
        if (space != null) line += " — $space"
        sizeLine = line
        if (space == null && i.resumable && !isStreamLink(url)) {
            val token = withContext(Dispatchers.IO) { model.core.startEarly(url, emptyList(), folder, i.name) }
            early = token
            while (true) {
                delay(500)
                val p = model.core.earlyProgress(token) ?: break
                if (p.downloaded > 0u) {
                    val whole = p.size?.let { p.downloaded >= it } ?: false
                    sizeLine = line + if (whole) " — already downloaded" else " — ${bytesText(p.downloaded)} downloaded already"
                }
            }
        }
    }

    val pickFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        uri ?: return@rememberLauncherForActivityResult
        val path = treeUriToPath(uri)
        when {
            path == null -> problem = "Herb's DM can save only on the phone's own storage."
            !canWriteIn(path) -> problem = "Android lets Herb's DM save in Download and Documents, and folders in them, but not in “${folderName(path)}”."
            else -> { folder = path; model.rememberFolder(path) }
        }
    }

    fun add(start: Boolean, plan: AddPlan? = null, keptName: String? = null) {
        val url = link.trim()
        if (findLinks(url).isEmpty()) { sizeLine = "Enter a web link (http, https or ftp)"; return }
        youtube?.let { yt ->
            youtube = null
            val chosen = name.trim().ifEmpty { null }.takeIf { nameTyped }
            ui.newDownload = null
            model.scope.launch(Dispatchers.Main) {
                val answer = YouTube.add(yt, start, chosen)
                model.refresh()
                if (answer?.optBoolean("ok") != true) model.showNote(answer?.optString("error")?.ifEmpty { null } ?: "Herb's DM couldn't add the YouTube video")
            }
            ui.onAdded?.invoke(name, start)
            return
        }
        if (page) {
            close()
            ui.go(Screen.AddLinks(listOf(url), url, page = url))
            return
        }
        val chosen = keptName ?: name.trim().ifEmpty { null }
        if (plan == null) {
            val p = model.core.planAdd(url, chosen, folder, size)
            if (p is AddPlan.Clash) { clash = Clash(p, start); return }
        }
        val token = if (soundOnly) null else early
        early = null
        if (soundOnly) dropEarly()
        val mirrorLinks = findLinks(mirrors.joinToString("\n")).filter { it != url }
        val shownName = chosen ?: name.ifEmpty { url }
        ui.adding {
            model.add(url, mirrorLinks, folder, chosen, size, connections, start, token, stream && soundOnly, soundOnly, request)
            ui.newDownload = null
            ui.onAdded?.invoke(shownName, start)
        }
    }

    ModalBottomSheet(onDismissRequest = { close() }, sheetState = sheet) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).imePadding().padding(horizontal = 20.dp)) {
            Text("New Download", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
            if (request.from != null) Secondary("From ${request.from}, with its cookies", Modifier.padding(top = 2.dp))
            Spacer(Modifier.padding(4.dp))
            OutlinedTextField(
                link, { link = it }, label = { Text("Link") }, singleLine = true, modifier = Modifier.fillMaxWidth().testTag("link"),
                trailingIcon = {
                    TipButton(Icons.Outlined.ContentPaste, "Paste link", "Paste: put the clipboard's text in this field") {
                        findLinks(clipboardText(ctx)).firstOrNull()?.let { link = it }
                    }
                },
            )
            // Mirrors: its word over what it is (or how many), and a framed + Add.
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(vertical = 8.dp)) {
                Column(Modifier.weight(1f)) {
                    Text("Mirrors", style = MaterialTheme.typography.bodyLarge)
                    Secondary(
                        when (mirrors.size) {
                            0 -> "none · other servers with the same file"
                            1 -> "1 mirror"
                            else -> "${mirrors.size} mirrors"
                        },
                    )
                }
                OutlinedButton(onClick = { mirrors.add("") }) { Text("+ Add") }
            }
            mirrors.forEachIndexed { i, m ->
                OutlinedTextField(
                    m, { mirrors[i] = it }, singleLine = true, label = { Text("Mirror") }, modifier = Modifier.fillMaxWidth(),
                    trailingIcon = { TipButton(Icons.Outlined.Close, "Remove mirror", "Remove: take this mirror off the list") { mirrors.removeAt(i) } },
                )
            }
            OutlinedTextField(name, { name = it; nameTyped = it.isNotEmpty() }, label = { Text("Name") }, singleLine = true, modifier = Modifier.fillMaxWidth().testTag("name"))
            // Save to: an outlined field showing the folder; its folder button opens Android's folder picker.
            OutlinedTextField(
                folderName(folder), {}, readOnly = true, singleLine = true, label = { Text("Save to") },
                modifier = Modifier.fillMaxWidth().padding(top = 4.dp).testTag("saveTo"),
                trailingIcon = {
                    TipButton(Icons.Outlined.FolderOpen, "Choose folder", "Choose folder: pick where the file is saved") { pickFolder.launch(null) }
                },
            )
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 8.dp)) {
                Text("Connections", Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                Stepper(connections, onChange = { connections = it })
            }
            Secondary(sizeLine, Modifier.padding(vertical = 4.dp).testTag("size"))
            if (stream) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Stream: Only the sound", Modifier.weight(1f))
                    Switch(soundOnly, { soundOnly = it }, Modifier.semanticsLabel("Stream: Only the sound"))
                }
            }
            HorizontalDivider(Modifier.padding(top = 8.dp))
            Row(Modifier.fillMaxWidth().padding(vertical = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton(onClick = { close() }) { Text("Cancel", color = MaterialTheme.colorScheme.onSurface) }
                OutlinedButton(onClick = { add(false) }) { Text("Add to Queue") }
                Button(onClick = { add(true) }) { Text("Download") }
            }
        }
    }

    clash?.let { c ->
        val what = if (c.plan.finished) "file" else "download"
        TopAlertDialog(
            onDismissRequest = { clash = null },
            title = { Text("“${name.ifEmpty { c.plan.keptName }}” is already there") },
            text = { Text("Skip the new link, replace the existing $what (it goes to the Trash), or keep both, the new one as “${c.plan.keptName}”.") },
            confirmButton = { Button(onClick = { clash = null; add(c.start, c.plan, c.plan.keptName) }) { Text("Keep Both") } },
            dismissButton = {
                Row {
                    TextButton(onClick = { clash = null; close() }) { Text("Skip") }
                    TextButton(onClick = {
                        clash = null
                        scope.launch {
                            withContext(Dispatchers.IO) {
                                c.plan.id?.let { model.core.remove(listOf(it), true) }
                                if (c.plan.id == null) c.plan.path?.let { runCatching { model.core.trashFile(it) } }
                            }
                            add(c.start, c.plan)
                        }
                    }) { Text("Replace") }
                }
            },
        )
    }
    problem?.let { p -> Question("Can't save there", p, "OK", onDismiss = { problem = null }) { problem = null } }
}

/** More, in selection mode: the rest of the context menu (spec §4.1), items that don't apply hidden or dimmed. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MoreSheet(ui: Ui, rows: List<DownloadRow>, onClose: () -> Unit) {
    val ctx = LocalContext.current
    val one = rows.singleOrNull()
    val finished = one?.status?.isFinished == true
    val ids = rows.map { it.id }
    // Open all the way: half open, its last command sat on the gesture bar.
    ModalBottomSheet(onDismissRequest = onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        // Its first line says what the commands act on: the download's name, or how many.
        Secondary(
            one?.name ?: "${rows.size} downloads",
            Modifier.padding(start = 16.dp, end = 16.dp, bottom = 8.dp).testTag("moreTitle"),
        )
        @Composable fun item(text: String, enabled: Boolean = true, action: () -> Unit) =
            ListItem(
                // No colour of its own: the sheet is one colour, as New Download is.
                colors = ListItemDefaults.colors(containerColor = Color.Transparent),
                headlineContent = { Text(text, color = if (enabled) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.38f)) },
                modifier = Modifier.then(if (enabled) Modifier.clickableRow { onClose(); action() } else Modifier),
            )
        item("Open", finished) { one?.path?.let { openFile(ctx, it) } }
        item("Rename…", finished) { ui.ask = Ask.Rename(one!!.id) }
        item("Move To…", finished) { ui.ask = Ask.Move(one!!.id) }
        item("Note…", one != null) { ui.ask = Ask.Note(one!!.id) }
        HorizontalDivider()
        // Add Mirror… on a finished download too (spec M3: used when it restarts); connections only while unfinished.
        item("Add Mirror…", one != null) { ui.ask = Ask.AddMirror(one!!.id) }
        if (rows.none { it.status.isFinished }) {
            item("Add Connection") { rows.forEach { ui.model.core.setConnections(it.id, (it.allowedConnections + 1u).coerceAtMost(32u)) }; ui.model.refresh() }
            item("Remove Connection") { rows.forEach { ui.model.core.setConnections(it.id, (it.allowedConnections - 1u).coerceAtLeast(1u)) }; ui.model.refresh() }
        }
        item("Restart") { ui.ask = Ask.Restart(ids) }
        HorizontalDivider()
        item("Copy Link") {
            ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Links", rows.joinToString("\n") { it.url }))
        }
        item("Properties", one != null) { ui.go(Screen.Detail(one!!.id)) }
        // The sheet ends at its last item, with only the gesture bar's room under it.
        Spacer(Modifier.navigationBarsPadding())
    }
}

fun Modifier.clickableRow(onClick: () -> Unit) = this.clickable(onClick = onClick)

/** A framed − N + stepper for connections, from 1 to 32 (New Download, the Download screen's tabs). */
@Composable
fun Stepper(value: UInt, onChange: (UInt) -> Unit) {
    Row(
        Modifier.border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(50)),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TipButton(Icons.Outlined.Remove, "Fewer connections", "Fewer connections: from 1 to 32", enabled = value > 1u) { onChange(value - 1u) }
        Text("$value", Modifier.width(32.dp), style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
        TipButton(Icons.Outlined.Add, "More connections", "More connections: from 1 to 32", enabled = value < 32u) { onChange(value + 1u) }
    }
}
