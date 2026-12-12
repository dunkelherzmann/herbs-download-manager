package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.foundation.layout.heightIn
import com.herbertcisneros.herbsdownloadmanager.t
import com.herbertcisneros.herbsdownloadmanager.tn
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
import androidx.compose.foundation.layout.FlowRow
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
import com.herbertcisneros.herbsdownloadmanager.core.TorrentFileInfo
import com.herbertcisneros.herbsdownloadmanager.core.ZipListing
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.mutableStateMapOf
import com.herbertcisneros.herbsdownloadmanager.core.bytesText
import com.herbertcisneros.herbsdownloadmanager.core.findLinks
import com.herbertcisneros.herbsdownloadmanager.core.isStreamLink
import com.herbertcisneros.herbsdownloadmanager.core.streamName
import com.herbertcisneros.herbsdownloadmanager.core.spaceProblem
import com.herbertcisneros.herbsdownloadmanager.isFinished
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What adding a link whose name is taken asks (§5.6). */
private data class Clash(val plan: AddPlan.Clash, val start: Boolean)

/** Files inside a zip online (Part I §22): its list being read, its files, or a server that sends it only whole. */
private sealed interface ZipState {
    data object Reading : ZipState
    data object WholeOnly : ZipState
    data class Listed(val listing: ZipListing) : ZipState
}

/** "1,204": a count as the phone's language writes it. */
internal fun countText(n: Int): String = java.text.NumberFormat.getIntegerInstance().format(n)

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
    // A zip on a server that sends parts: its files to pick (P14–P17); `choosing` shows its tree in the sheet.
    var zip by remember { mutableStateOf<ZipState?>(null) }
    var zipChosen by remember { mutableStateOf(emptySet<UInt>()) }
    var choosing by remember { mutableStateOf(false) }
    val zipOpen = remember { mutableStateMapOf<String, Boolean>() }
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

    // A magnet link or a .torrent: New download for a torrent (Part I §19), its files to choose.
    if (isTorrentLink(link)) {
        TorrentSheet(ui, request, link, { link = it }) { close() }
        return
    }

    // Checks the link half a second after it stops changing: its name (unless typed), size and resume support.
    LaunchedEffect(link, folder) {
        dropEarly()
        dropYouTube()
        page = false
        zip = null
        zipChosen = emptySet()
        choosing = false
        val url = link.trim()
        if (findLinks(url).isEmpty()) { sizeLine = if (url.isEmpty()) "" else t("sheets.enterLink"); return@LaunchedEffect }
        if (YouTube.isLink(url)) {
            // android-bugs.md: a pasted YouTube link listed the page's pictures. Its player is asked instead.
            sizeLine = t("sheets.lookingYouTube")
            delay(500)
            when (val look = YouTube.look(ctx, url)) {
                is YouTube.Look.Video -> {
                    youtube = look
                    val item = look.item
                    if (!nameTyped) name = "${item.optString("title").ifEmpty { t("sheets.youtubeVideo") }}.mp4"
                    size = item.optLong("size").toULong()
                    sizeLine = listOf(t("sheets.youtubeVideo"), item.optString("quality"), lengthText(item.optDouble("seconds")), bytesText(item.optLong("size").toULong()))
                        .filter { it.isNotEmpty() }.joinToString(" · ")
                }
                YouTube.Look.Live -> sizeLine = t("sheets.live")
                is YouTube.Look.Problem -> sizeLine = look.text
            }
            return@LaunchedEffect
        }
        sizeLine = t("sheets.checking")
        delay(500)
        // A download a page started is checked as the page asked for it: its cookies and address for the link's site.
        val info = withContext(Dispatchers.IO) {
            request.pageFor(url)?.let { model.core.rememberPage(url, it.cookies.orEmpty(), it.referer.orEmpty()) }
            runCatching { model.core.probe(url) }
        }
        info.onFailure { sizeLine = (it as? CoreException)?.text() ?: it.message.orEmpty() }
        val i = info.getOrNull() ?: return@LaunchedEffect
        if (i.page) {
            // A page another app handed over opens in a new tab of the app's browser (Part III §5.1).
            if (request.openPage && url == request.url) { close(); ui.openPage(url, newTab = true); return@LaunchedEffect }
            page = true
            sizeLine = t("sheets.webPage")
            return@LaunchedEffect
        }
        size = i.size
        // A stream link is named after the stream (`…/clip/index.m3u8` is clip.mp4), not after its playlist.
        if (!nameTyped) name = if (isStreamLink(url)) streamName(url) else i.name
        val total = i.size?.let { bytesText(it) }
        var line = when {
            total != null && i.resumable -> t("sheets.resumable", "total" to total)
            total != null -> t("sheets.cantResume", "total" to total)
            else -> t("sheets.sizeUnknown")
        }
        // Said now rather than when the download fails (free space).
        val space = i.size?.let { spaceProblem(folder, it) }
        if (space != null) line += " — $space"
        sizeLine = line
        // A zip: its list read from its end, beside the early start (which fetches the whole zip's first bytes).
        val zipSize = i.size
        if (i.name.endsWith(".zip", ignoreCase = true) && zipSize != null && !isStreamLink(url)) {
            if (!i.resumable) { zip = ZipState.WholeOnly; connections = 1u }
            else {
                zip = ZipState.Reading
                launch {
                    val read = withContext(Dispatchers.IO) { runCatching { model.core.listZip(url, zipSize) }.getOrNull() }
                    val listing = read?.listing
                    zip = when {
                        listing != null -> { zipChosen = listing.files.map { it.index }.toSet(); ZipState.Listed(listing) }
                        read?.wholeOnly == true -> { connections = 1u; ZipState.WholeOnly }
                        else -> null
                    }
                }
            }
        }
        if (space == null && i.resumable && !isStreamLink(url)) {
            val token = withContext(Dispatchers.IO) { model.core.startEarly(url, emptyList(), folder, i.name) }
            early = token
            while (true) {
                delay(500)
                val p = model.core.earlyProgress(token) ?: break
                if (p.downloaded > 0u) {
                    val whole = p.size?.let { p.downloaded >= it } ?: false
                    sizeLine = line + " — " + if (whole) t("sheets.alreadyDownloaded") else t("sheets.downloadedAlready", "bytes" to bytesText(p.downloaded))
                }
            }
        }
    }

    val pickFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        uri ?: return@rememberLauncherForActivityResult
        val path = treeUriToPath(uri)
        when {
            path == null -> problem = t("sheets.onlyPhoneStorage")
            !canWriteIn(path) -> problem = t("sheets.folderNotAllowed", "folder" to folderName(path))
            else -> { folder = path; model.rememberFolder(path) }
        }
    }

    fun add(start: Boolean, plan: AddPlan? = null, keptName: String? = null) {
        val url = link.trim()
        if (findLinks(url).isEmpty()) { sizeLine = t("sheets.enterLink"); return }
        youtube?.let { yt ->
            youtube = null
            val chosen = name.trim().ifEmpty { null }.takeIf { nameTyped }
            ui.newDownload = null
            model.scope.launch(Dispatchers.Main) {
                val answer = YouTube.add(yt, start, chosen)
                model.refresh()
                if (answer?.optBoolean("ok") != true) model.showNote(answer?.optString("error")?.ifEmpty { null } ?: t("sheets.couldntAddYouTube"))
            }
            return
        }
        if (page) {
            close()
            ui.go(Screen.AddLinks(listOf(url), url, page = url))
            return
        }
        val chosen = keptName ?: name.trim().ifEmpty { null }
        val mirrorLinks = findLinks(mirrors.joinToString("\n")).filter { it != url }
        // Only some of a zip's files: their parts, unpacked into a folder named after the zip.
        val listed = (zip as? ZipState.Listed)?.listing
        if (listed != null && zipChosen.size < listed.files.size) {
            if (zipChosen.isEmpty()) return
            val token = early
            early = null
            ui.adding {
                val go = start && !model.heldForWifi
                model.core.addZipFiles(url, mirrorLinks, folder, chosen?.let { zipName(it) }, connections, go, token, listed, zipChosen.sorted())
                if (start && !go) model.showNote(t("model.waitingForWifi"))
                model.rememberFolder(folder)
                model.refresh()
                ui.newDownload = null
            }
            return
        }
        if (plan == null) {
            // Asked as it's added: a stream's sound is saved as .aac, and that's the name a clash is about.
            val p = model.core.planAdd(url, chosen, folder, size, stream && soundOnly, soundOnly)
            if (p is AddPlan.Clash) { clash = Clash(p, start); return }
        }
        val token = if (soundOnly) null else early
        early = null
        if (soundOnly) dropEarly()
        ui.adding {
            model.add(url, mirrorLinks, folder, chosen, size, connections, start, token, stream && soundOnly, soundOnly, request)
            ui.newDownload = null
        }
    }

    val listed = (zip as? ZipState.Listed)?.listing
    val picking = listed != null && zipChosen.size < listed.files.size
    val zipFiles = remember(listed) { listed?.files?.map { TorrentFileInfo(it.index, it.path, it.size, 0u, true) }.orEmpty() }
    val chosenSize = zipFiles.filter { it.index in zipChosen }.sumOf { it.size }
    BackHandler(enabled = choosing) { choosing = false }
    ModalBottomSheet(onDismissRequest = { if (choosing) choosing = false else close() }, sheetState = sheet) {
        // A scrolling body over a fixed foot, the foot above the navigation bar: at large text the body scrolls and
        // the buttons stay in reach (Designer, A3 round 2: Download sat under the navigation bar at 1.3).
        if (choosing && listed != null) Column(Modifier.fillMaxWidth().navigationBarsPadding()) {
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp)) {
                // Choose… (P15): the zip's tree, what the picks come to, and where they go.
                Row(verticalAlignment = Alignment.CenterVertically) {
                    TipButton(Icons.AutoMirrored.Outlined.ArrowBack, t("gd3Ui.zipBack"), t("gd3Ui.zipBackTip"), modifier = Modifier.testTag("zip-back")) { choosing = false }
                    Column(Modifier.weight(1f).padding(start = 4.dp)) {
                        Text(name.trim().ifEmpty { link.trim().substringAfterLast('/') }, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                        Secondary(t("torrentUi.sizeFiles", "size" to bytesText(listed.size), "files" to tn("gd3Ui.fileCount", listed.files.size, "count" to countText(listed.files.size))))
                    }
            }
            HorizontalDivider(Modifier.padding(top = 8.dp))
            FileTree(treeOf(zipFiles), zipChosen, { zipChosen = it }, open = zipOpen, line = { node, _ -> bytesText(node.size) })
            Secondary(tn("gd3Ui.zipChosen", listed.files.size, "chosen" to countText(zipChosen.size), "count" to countText(listed.files.size), "size" to bytesText(chosenSize)),
                      Modifier.padding(top = 8.dp).testTag("zip-chosen"))
            Secondary(t("gd3Ui.zipOwnFolder"), Modifier.padding(vertical = 4.dp), lines = 3)
            OutlinedTextField(
                if (picking) "${folderName(folder)}/${zipBase(name.trim())}" else folderName(folder), {}, readOnly = true, label = { Text(t("sheets.saveTo")) },
                modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                trailingIcon = { TipButton(Icons.Outlined.FolderOpen, t("sheets.chooseFolder"), t("sheets.chooseFolderTip")) { pickFolder.launch(null) } },
            )
            }
            HorizontalDivider(Modifier.padding(top = 8.dp, start = 20.dp, end = 20.dp))
            FlowRow(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton(onClick = { close() }) { Text(t("common.cancel"), color = MaterialTheme.colorScheme.onSurface) }
                OutlinedButton(onClick = { add(false) }, enabled = zipChosen.isNotEmpty()) { Text(t("sheets.addToQueue")) }
                Button(onClick = { add(true) }, enabled = zipChosen.isNotEmpty(), modifier = Modifier.testTag("zip-download")) { Text(t("sheets.download")) }
            }
        } else Column(Modifier.fillMaxWidth().imePadding().navigationBarsPadding()) {
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp)) {
                Text(t("sheets.title"), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
                if (request.from != null) Secondary(t("sheets.from", "from" to request.from), Modifier.padding(top = 2.dp))
                Spacer(Modifier.padding(4.dp))
                OutlinedTextField(
                    // The whole link, wrapping a line at a time: never cut with "…" (design/android/mdm-features).
                link, { link = it.replace("\n", "") }, label = { Text(t("sheets.link")) }, modifier = Modifier.fillMaxWidth().testTag("link"),
                    trailingIcon = {
                        TipButton(Icons.Outlined.ContentPaste, t("sheets.pasteLink"), t("sheets.pasteTip")) {
                            findLinks(clipboardText(ctx)).firstOrNull()?.let { link = it }
                        }
                    },
                )
                // Mirrors: its word over what it is (or how many), and a framed + Add.
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(vertical = 8.dp)) {
                    Column(Modifier.weight(1f)) {
                        Text(t("sheets.mirrors"), style = MaterialTheme.typography.bodyLarge)
                        Secondary(
                            when (mirrors.size) {
                                0 -> t("sheets.mirrorsNone")
                                else -> tn("sheets.mirrorsCount", mirrors.size)
                            },
                            lines = 3,
                        )
                    }
                    OutlinedButton(onClick = { mirrors.add("") }) { Text(t("sheets.addMirror")) }
            }
            mirrors.forEachIndexed { i, m ->
                OutlinedTextField(
                    m, { mirrors[i] = it }, singleLine = true, label = { Text(t("sheets.mirror")) }, modifier = Modifier.fillMaxWidth(),
                    trailingIcon = { TipButton(Icons.Outlined.Close, t("sheets.removeMirror"), t("sheets.removeMirrorTip")) { mirrors.removeAt(i) } },
                )
            }
            // Some of a zip's files picked: the Name is the folder they're unpacked into, the zip's name without .zip.
            if (picking) OutlinedTextField(zipBase(name), { name = zipName(it); nameTyped = it.isNotEmpty() }, label = { Text(t("sheets.name")) }, singleLine = true, modifier = Modifier.fillMaxWidth().testTag("name"))
            else OutlinedTextField(name, { name = it; nameTyped = it.isNotEmpty() }, label = { Text(t("sheets.name")) }, singleLine = true, modifier = Modifier.fillMaxWidth().testTag("name"))
            // Save to: an outlined field showing the folder; its folder button opens Android's folder picker.
            OutlinedTextField(
                folderName(folder), {}, readOnly = true, label = { Text(t("sheets.saveTo")) },
                modifier = Modifier.fillMaxWidth().padding(top = 4.dp).testTag("saveTo"),
                trailingIcon = {
                    TipButton(Icons.Outlined.FolderOpen, t("sheets.chooseFolder"), t("sheets.chooseFolderTip")) { pickFolder.launch(null) }
                },
            )
            zip?.let { z ->
                // Files inside (P14), after Save to: what is downloaded, and Choose… (a spinner while it's read, P16).
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 8.dp).testTag("zip-row")) {
                    Column(Modifier.weight(1f)) {
                        Text(t("gd3Ui.filesInside"), style = MaterialTheme.typography.bodyLarge)
                        Secondary(
                            when {
                                z is ZipState.Reading -> t("gd3Ui.zipReading")
                                z is ZipState.WholeOnly -> t("gd3Ui.zipWholeOnly")
                                picking -> tn("gd3Ui.zipPicked", listed!!.files.size, "chosen" to countText(zipChosen.size), "count" to countText(listed.files.size), "size" to bytesText(chosenSize))
                                else -> tn("gd3Ui.zipAll", listed!!.files.size, "count" to countText(listed.files.size))
                            },
                            Modifier.testTag("zip-line"), lines = 3,
                        )
                    }
                    if (z is ZipState.Reading) CircularProgressIndicator(Modifier.padding(horizontal = 24.dp).size(24.dp), strokeWidth = 2.dp)
                    else OutlinedButton(onClick = { choosing = true }, enabled = z is ZipState.Listed, modifier = Modifier.testTag("zip-choose")) { Text(t("gd3Ui.choose")) }
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 8.dp)) {
                Text(t("sheets.connections"), Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                // A zip its server sends only whole comes over one connection (P17).
                Stepper(connections, onChange = { connections = it }, enabled = zip !is ZipState.WholeOnly)
            }
            Secondary(sizeLine, Modifier.padding(vertical = 4.dp).testTag("size"))
            if (stream) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(t("sheets.soundOnly"), Modifier.weight(1f))
                    Switch(soundOnly, { soundOnly = it }, Modifier.semanticsLabel(t("sheets.soundOnly")))
                }
            }
            }
            HorizontalDivider(Modifier.padding(top = 8.dp, start = 20.dp, end = 20.dp))
            FlowRow(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton(onClick = { close() }) { Text(t("common.cancel"), color = MaterialTheme.colorScheme.onSurface) }
                OutlinedButton(onClick = { add(false) }) { Text(t("sheets.addToQueue")) }
                Button(onClick = { add(true) }) { Text(t("sheets.download")) }
            }
        }
    }

    clash?.let { c ->
        TopAlertDialog(
            onDismissRequest = { clash = null },
            title = { Text(t("sheets.alreadyThere", "name" to c.plan.name)) },
            text = { Text(if (c.plan.finished) t("sheets.clashFile", "kept" to c.plan.keptName) else t("sheets.clashDownload", "kept" to c.plan.keptName)) },
            confirmButton = { Button(onClick = { clash = null; add(c.start, c.plan, c.plan.keptName) }) { Text(t("sheets.keepBoth")) } },
            dismissButton = {
                Row {
                    TextButton(onClick = { clash = null; close() }) { Text(t("sheets.skip")) }
                    TextButton(onClick = {
                        clash = null
                        scope.launch {
                            withContext(Dispatchers.IO) {
                                c.plan.id?.let { model.core.remove(listOf(it), true) }
                                if (c.plan.id == null) c.plan.path?.let { runCatching { model.core.trashFile(it) } }
                            }
                            add(c.start, c.plan)
                        }
                    }) { Text(t("sheets.replace")) }
                }
            },
        )
    }
    problem?.let { p -> Notice(t("sheets.cantSaveThere"), p) { problem = null } }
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
            one?.name ?: tn("sheets.downloads", rows.size),
            Modifier.padding(start = 16.dp, end = 16.dp, bottom = 8.dp).testTag("moreTitle"),
        )
        @Composable fun item(text: String, enabled: Boolean = true, action: () -> Unit) =
            ListItem(
                // No colour of its own: the sheet is one colour, as New Download is.
                colors = ListItemDefaults.colors(containerColor = Color.Transparent),
                headlineContent = { Text(text, color = if (enabled) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.38f)) },
                modifier = Modifier.then(if (enabled) Modifier.clickableRow { onClose(); action() } else Modifier),
            )
        item(t("common.open"), finished) { one?.path?.let { openFile(ctx, it) } }
        // Share, from the selection's row (enhancements.md 2026-12-08: Remove took its place there).
        item(t("common.share"), rows.isNotEmpty() && rows.all { it.status.isFinished && it.path != null }) { shareFiles(ctx, rows.mapNotNull { it.path }) }
        item(t("sheets.rename"), finished) { ui.ask = Ask.Rename(one!!.id) }
        item(t("sheets.moveTo"), finished) { ui.ask = Ask.Move(one!!.id) }
        item(t("sheets.note"), one != null) { ui.ask = Ask.Note(one!!.id) }
        HorizontalDivider()
        // Add Mirror… on a finished download too (spec M3: used when it restarts); connections only while unfinished.
        item(t("sheets.addMirrorMore"), one != null) { ui.ask = Ask.AddMirror(one!!.id) }
        if (rows.none { it.status.isFinished }) {
            item(t("sheets.addConnection")) { rows.forEach { ui.model.core.setConnections(it.id, (it.allowedConnections + 1u).coerceAtMost(32u)) }; ui.model.refresh() }
            item(t("sheets.removeConnection")) { rows.forEach { ui.model.core.setConnections(it.id, (it.allowedConnections - 1u).coerceAtLeast(1u)) }; ui.model.refresh() }
        }
        item(t("sheets.restart")) { ui.ask = Ask.Restart(ids) }
        HorizontalDivider()
        item(t("common.copyLink")) {
            ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Links", rows.joinToString("\n") { it.url }))
        }
        item(t("sheets.properties"), one != null) { ui.go(Screen.Detail(one!!.id)) }
        // The sheet ends at its last item, with only the gesture bar's room under it.
        Spacer(Modifier.navigationBarsPadding())
    }
}

fun Modifier.clickableRow(onClick: () -> Unit) = this.clickable(onClick = onClick)

/** A framed − N + stepper for connections, from 1 to 32 (New Download, the Download screen's tabs). */
@Composable
fun Stepper(value: UInt, enabled: Boolean = true, onChange: (UInt) -> Unit) {
    Row(
        Modifier.border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(50)),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TipButton(Icons.Outlined.Remove, t("sheets.fewerConnections"), t("sheets.fewerConnectionsTip"), enabled = enabled && value > 1u) { onChange(value - 1u) }
        Text("$value", Modifier.width(32.dp).testTag("stepper-value"), style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center,
             color = if (enabled) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.38f))
        TipButton(Icons.Outlined.Add, t("sheets.moreConnections"), t("sheets.moreConnectionsTip"), enabled = enabled && value < 32u) { onChange(value + 1u) }
    }
}

/** A zip's name without .zip: the folder its picked files are unpacked into. */
private fun zipBase(name: String) = if (name.endsWith(".zip", ignoreCase = true)) name.dropLast(4) else name

/** The zip's name again from the folder's (the Name field while files are picked). */
private fun zipName(base: String) = if (base.endsWith(".zip", ignoreCase = true)) base else "$base.zip"

/**
 * A label with its value under it and an optional icon at the end, flush with the fields around it (a ListItem adds
 * 16 dp of its own inside a padded column: Designer, A3). The modifier carries its click and tag.
 */
@Composable
internal fun ValueRow(label: String, value: String, modifier: Modifier = Modifier, trailing: (@Composable () -> Unit)? = null) {
    Row(modifier.fillMaxWidth().heightIn(min = 56.dp).padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(label, style = MaterialTheme.typography.bodyLarge)
            Text(value, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        trailing?.invoke()
    }
}
