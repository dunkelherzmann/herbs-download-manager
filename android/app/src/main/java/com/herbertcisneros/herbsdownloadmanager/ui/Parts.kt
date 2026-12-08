package com.herbertcisneros.herbsdownloadmanager.ui

import com.herbertcisneros.herbsdownloadmanager.t
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Surface
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.herbertcisneros.herbsdownloadmanager.Note
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.InsertDriveFile
import androidx.compose.material.icons.outlined.Apps
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.FolderZip
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.Menu
import androidx.compose.material.icons.outlined.Movie
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.getTextLayoutResult
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.platform.testTag
import androidx.compose.runtime.setValue
import androidx.compose.runtime.getValue
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.collectAsState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.composed
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.herbertcisneros.herbsdownloadmanager.core.FileKind
import com.herbertcisneros.herbsdownloadmanager.core.SegmentInfo
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer

/** How an icon-only button is drawn: bare, framed like ☰ (a rounded outline), or round and tinted (a row's ⏸ ▶ ↻). */
enum class Look { Plain, Framed, Round }

/** The frame ☰ and the footer's queue button share: the outline colour, so it shows on the selection's tint too. */
@Composable
fun Modifier.framed(): Modifier = this.border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(10.dp))

/**
 * An icon-only button with its accessible label and a plain tooltip on long press (layout.md's table): the tooltip's
 * first line is the label, the second what it does.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TipButton(icon: ImageVector, label: String, tip: String, enabled: Boolean = true, modifier: Modifier = Modifier, look: Look = Look.Plain, onClick: () -> Unit) {
    TooltipBox(
        positionProvider = BelowInside,
        tooltip = { PlainTooltip { Text(tip) } },
        state = rememberTooltipState(),
    ) {
        when (look) {
            Look.Round -> FilledTonalIconButton(
                onClick = onClick, enabled = enabled, modifier = modifier.size(48.dp),
                colors = IconButtonDefaults.filledTonalIconButtonColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHighest),
            ) { Icon(icon, contentDescription = label) }
            Look.Framed -> IconButton(onClick = onClick, enabled = enabled, modifier = modifier.framed()) { Icon(icon, contentDescription = label) }
            Look.Plain -> IconButton(onClick = onClick, enabled = enabled, modifier = modifier) { Icon(icon, contentDescription = label) }
        }
    }
}

/**
 * Where a tooltip goes: under its button (a header's buttons sit right under the status bar, where one above would be
 * drawn over the clock), and inside the screen with a 16 px margin, so both lines read whole at the right edge.
 */
internal object BelowInside : androidx.compose.ui.window.PopupPositionProvider {
    override fun calculatePosition(
        anchorBounds: androidx.compose.ui.unit.IntRect,
        windowSize: androidx.compose.ui.unit.IntSize,
        layoutDirection: androidx.compose.ui.unit.LayoutDirection,
        popupContentSize: androidx.compose.ui.unit.IntSize,
    ): androidx.compose.ui.unit.IntOffset {
        val margin = 16
        val x = (anchorBounds.left + (anchorBounds.width - popupContentSize.width) / 2)
            .coerceIn(margin, (windowSize.width - popupContentSize.width - margin).coerceAtLeast(margin))
        val below = anchorBounds.bottom + 8
        val y = if (below + popupContentSize.height <= windowSize.height) below else anchorBounds.top - popupContentSize.height - 8
        return androidx.compose.ui.unit.IntOffset(x, y.coerceAtLeast(0))
    }
}

/** ☰ Main Menu, framed, at the right end of every full screen's header. */
@Composable
fun MenuButton(tip: String = t("parts.mainMenuTip"), onClick: () -> Unit) {
    TipButton(
        Icons.Outlined.Menu, t("parts.mainMenu"), tip,
        // The header's actions end 4 dp in: with 12 more, ☰ ends 16 dp from the edge, as rows, + and the footer do.
        modifier = Modifier.padding(end = 12.dp), look = Look.Framed,
        onClick = onClick,
    )
}

@Composable
fun BackButton(tip: String = t("parts.backTip"), onClick: () -> Unit) =
    TipButton(Icons.AutoMirrored.Outlined.ArrowBack, t("common.back"), tip, onClick = onClick)

/** The header band's colour: a tint of its own, under the status bar too, so the header stands apart from the content. */
@Composable
fun bandColor(): Color = MaterialTheme.colorScheme.surfaceContainerHighest

/** Selection mode's band: the selection's own tint, over the header and its row of commands. */
@Composable
fun selectionColor(): Color = MaterialTheme.colorScheme.secondaryContainer

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun bandColors(color: Color = bandColor()) = TopAppBarDefaults.topAppBarColors(containerColor = color, scrolledContainerColor = color)

/** A header row in its tinted band (the status bar's too), ending in ☰ (layout.md: every full screen). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Band(
    title: @Composable () -> Unit,
    navigationIcon: @Composable () -> Unit = {},
    color: Color = bandColor(),
    actions: @Composable RowScope.() -> Unit,
    below: @Composable () -> Unit = {},
) {
    Surface(color = color) {
        Column {
            TopAppBar(title = title, navigationIcon = navigationIcon, actions = actions, colors = bandColors(color))
            below()
        }
    }
}

/** A screen's header: ← (when it has one), the title over an optional line, its own buttons, then ☰. */
@Composable
fun Header(
    title: String, subtitle: String? = null, onBack: (() -> Unit)? = null, onMenu: () -> Unit,
    backTip: String = t("parts.backTip"), actions: @Composable RowScope.() -> Unit = {},
) {
    Band(
        title = {
            Column {
                Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis, fontWeight = FontWeight.Bold)
                if (subtitle != null) Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
            }
        },
        navigationIcon = { if (onBack != null) BackButton(backTip, onClick = onBack) },
        actions = {
            actions()
            MenuButton(onClick = onMenu)
        },
    )
}

/**
 * A dialog near the top, under the header, ending at its last line (layout.md's Questions, convention 13), over a
 * dimmed screen; Material's AlertDialog sits mid-screen. The same parts as AlertDialog, laid out as Material 3 does.
 */
@Composable
fun TopAlertDialog(
    onDismissRequest: () -> Unit,
    confirmButton: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    dismissButton: (@Composable () -> Unit)? = null,
    /** A button apart at the dialog's left edge (Edit Favorite's Remove). */
    startButton: (@Composable () -> Unit)? = null,
    icon: (@Composable () -> Unit)? = null,
    title: (@Composable () -> Unit)? = null,
    text: (@Composable () -> Unit)? = null,
    /** Room under the buttons row. */
    bottom: androidx.compose.ui.unit.Dp = 24.dp,
) {
    Dialog(onDismissRequest, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Box(
            Modifier.fillMaxSize()
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = onDismissRequest)
                .windowInsetsPadding(WindowInsets.statusBars)
                // A dialog taller than the screen (Licence) ends above the gesture bar, never under it.
                .windowInsetsPadding(WindowInsets.navigationBars)
                .imePadding()
                .padding(start = 24.dp, end = 24.dp, top = 72.dp, bottom = 24.dp),
            contentAlignment = Alignment.TopCenter,
        ) {
            Surface(
                // Taps inside the card don't dismiss it.
                modifier.widthIn(min = 280.dp, max = 560.dp).fillMaxWidth()
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {},
                shape = RoundedCornerShape(28.dp), color = MaterialTheme.colorScheme.surfaceContainerHigh, shadowElevation = 6.dp,
            ) {
                Column(Modifier.padding(start = 24.dp, end = 24.dp, top = 24.dp, bottom = bottom)) {
                    if (icon != null) Box(Modifier.fillMaxWidth().padding(bottom = 16.dp), contentAlignment = Alignment.Center) { icon() }
                    if (title != null) {
                        ProvideTextStyle(MaterialTheme.typography.headlineSmall.copy(fontWeight = FontWeight.Bold)) {
                            Box(Modifier.fillMaxWidth().padding(bottom = 16.dp), contentAlignment = if (icon != null) Alignment.Center else Alignment.CenterStart) { title() }
                        }
                    }
                    if (text != null) {
                        CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.onSurfaceVariant) {
                            ProvideTextStyle(MaterialTheme.typography.bodyMedium) { Box(Modifier.weight(1f, fill = false)) { text() } }
                        }
                    }
                    if (startButton != null) Row(Modifier.fillMaxWidth().padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                        startButton()
                        androidx.compose.foundation.layout.Spacer(Modifier.weight(1f))
                        dismissButton?.invoke()
                        confirmButton()
                    } else {
                        // Buttons that don't fit side by side go on two lines (Material's dialog), never a label
                        // broken inside a word (a long Spanish label at large text on a narrow phone).
                        @OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
                        androidx.compose.foundation.layout.FlowRow(
                            Modifier.fillMaxWidth().padding(top = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            dismissButton?.invoke()
                            confirmButton()
                        }
                    }
                }
            }
        }
    }
}

/**
 * A thin scroll bar at the end edge while `state` can scroll, always shown so the reader sees there is more (Compose
 * draws none). Put it before verticalScroll(state), so it draws over the visible part.
 */
fun Modifier.scrollBar(state: androidx.compose.foundation.ScrollState): Modifier = composed {
    val color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f)
    drawWithContent {
        drawContent()
        val max = state.maxValue
        if (max in 1 until Int.MAX_VALUE) {
            val view = size.height
            val width = 4.dp.toPx()
            val thumb = maxOf(view * view / (view + max), 24.dp.toPx()).coerceAtMost(view)
            val y = (view - thumb) * state.value / max
            drawRoundRect(color, androidx.compose.ui.geometry.Offset(size.width - width, y),
                androidx.compose.ui.geometry.Size(width, thumb), androidx.compose.ui.geometry.CornerRadius(width / 2))
        }
    }
}

/** The footer's note after an action ("2 removed" with Undo), on every screen that shows one. */
@Composable
fun RowScope.NoteText(note: Note, onAction: () -> Unit) {
    Text(note.text, Modifier.weight(1f), maxLines = 2, style = MaterialTheme.typography.bodyMedium)
    if (note.action != null) TextButton(onClick = onAction) { Text(note.action) }
}

/**
 * Start Queue's glyph (spec §3): three lines with a small play before the first, on Material's 24 grid. Material's
 * PlaylistPlay puts the play after the lines.
 */
val StartQueueIcon: ImageVector by lazy {
    ImageVector.Builder("StartQueue", 24.dp, 24.dp, 24f, 24f).apply {
        path(fill = SolidColor(Color.Black)) {
            // The play, before the first line.
            moveTo(3f, 4f); lineTo(8f, 7f); lineTo(3f, 10f); close()
            // The first line, after the play; then two full lines.
            moveTo(10f, 6f); lineTo(21f, 6f); lineTo(21f, 8f); lineTo(10f, 8f); close()
            moveTo(3f, 12f); lineTo(21f, 12f); lineTo(21f, 14f); lineTo(3f, 14f); close()
            moveTo(3f, 18f); lineTo(21f, 18f); lineTo(21f, 20f); lineTo(3f, 20f); close()
        }
    }.build()
}

/** A command in a tab's own row over the bars [104]: a 20 dp icon over its 11.5 sp word, which is its label. The word is
 *  always as large as the phone's text asks; a name of several words takes more lines where one has no room. Not a TextButton: its 58 dp minimum
 *  width split six short commands onto two lines on narrow phones. */
@Composable
fun Command(icon: ImageVector, word: String, enabled: Boolean = true, onClick: () -> Unit) {
    val colour = MaterialTheme.colorScheme.onSurface
    Surface(
        onClick = onClick, enabled = enabled, color = Color.Transparent, contentColor = if (enabled) colour else colour.copy(alpha = 0.38f),
        // A tall command in a pill's round ends lost its word's first and last letters.
        shape = RoundedCornerShape(12.dp), modifier = Modifier.semantics { role = Role.Button },
    ) {
        // Six commands share the row (Trash and Delete, 2026-12-03): a narrow padding keeps "Copy Link" whole.
        Column(Modifier.padding(horizontal = 2.dp, vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(20.dp))
            // No limit of lines: a long name on a narrow phone takes a third rather than lose its end.
            Text(word, style = MaterialTheme.typography.labelLarge, fontSize = 11.5.sp, lineHeight = 14.sp, textAlign = TextAlign.Center)
        }
    }
}

/** The commands side by side, each as wide as the next. Where large text leaves a word no room in its share, they take
 *  a second line of the row (six go three and three), so no word is made smaller or broken in two. A line's commands
 *  are as tall as its tallest, so their icons stay level when one word takes two lines. */
@Composable
fun CommandRow(content: @Composable () -> Unit) =
    Layout(content, Modifier.fillMaxWidth().padding(horizontal = 4.dp)) { commands, constraints ->
        val width = constraints.maxWidth
        // The narrowest a command can be: its longest word.
        val widest = commands.maxOfOrNull { it.minIntrinsicWidth(Constraints.Infinity) } ?: 0
        var across = commands.size.coerceAtLeast(1)
        while (across > 1 && widest > width / across) across = (across + 1) / 2
        val share = width / across
        val lines = commands.chunked(across).map { line ->
            val tall = line.maxOf { it.maxIntrinsicHeight(share) }
            line.map { it.measure(Constraints(minWidth = share, maxWidth = share, minHeight = tall)) }
        }
        val heights = lines.map { line -> line.maxOf { it.height } }
        val height = maxOf(heights.sum(), 58.dp.roundToPx())
        layout(width, height) {
            var y = (height - heights.sum()) / 2
            lines.forEachIndexed { i, line ->
                var x = (width - line.size * share) / 2
                for (command in line) {
                    command.placeRelative(x, y)
                    x += share
                }
                y += heights[i]
            }
        }
    }

fun kindIcon(kind: FileKind): ImageVector = when (kind) {
    FileKind.COMPRESSED -> Icons.Outlined.FolderZip
    FileKind.DOCUMENTS -> Icons.Outlined.Description
    FileKind.MUSIC -> Icons.Outlined.MusicNote
    FileKind.PICTURES -> Icons.Outlined.Image
    FileKind.VIDEO -> Icons.Outlined.Movie
    FileKind.PROGRAMS -> Icons.Outlined.Apps
    FileKind.OTHER -> Icons.AutoMirrored.Outlined.InsertDriveFile
}

/** Finished green, as on the desktop's bar. */
val Done = Color(0xFF2E9E4F)

/**
 * The bar of segments: done in green, the part a connection works on in the accent colour, still to fetch empty
 * (the track). Without segments (not started, or a size not known yet), `fraction` fills it from the left.
 */
@Composable
fun SegmentBar(segments: List<SegmentInfo>, size: ULong?, fraction: Double?, modifier: Modifier = Modifier, height: Int = 4) {
    val track = MaterialTheme.colorScheme.surfaceVariant
    val accent = MaterialTheme.colorScheme.primary
    val waiting = MaterialTheme.colorScheme.outline
    Canvas(modifier.fillMaxWidth().height(height.dp)) {
        val r = CornerRadius(this.size.height / 2)
        drawRoundRect(track, cornerRadius = r)
        val total = size?.toDouble() ?: 0.0
        if (segments.isNotEmpty() && total > 0) {
            for (s in segments) {
                val x0 = (s.start.toDouble() / total * this.size.width).toFloat()
                val x1 = (s.pos.toDouble() / total * this.size.width).toFloat()
                val xe = (s.end.toDouble() / total * this.size.width).toFloat()
                if (s.active && xe > x1) drawRect(waiting.copy(alpha = 0.35f), Offset(x1, 0f), Size(xe - x1, this.size.height))
                if (x1 > x0) drawRect(if (s.active) accent else Done, Offset(x0, 0f), Size(x1 - x0, this.size.height))
            }
        } else if (fraction != null) {
            drawRoundRect(accent, size = Size((fraction * this.size.width).toFloat(), this.size.height), cornerRadius = r)
        }
    }
}

@Composable
fun Secondary(text: String, modifier: Modifier = Modifier, color: Color = MaterialTheme.colorScheme.onSurfaceVariant, lines: Int = 1) =
    Text(text, modifier = modifier, style = MaterialTheme.typography.bodySmall, color = color, maxLines = lines, overflow = TextOverflow.Ellipsis)

/** "a · b · c" over lines no wider than `fits` takes: a break falls between two parts, and the "·" there goes. */
private fun betweenParts(text: String, fits: (String) -> Boolean): String {
    val lines = mutableListOf<String>()
    for (part in text.split(" · ")) {
        val joined = lines.lastOrNull()?.let { "$it · $part" }
        if (joined != null && fits(joined)) lines[lines.lastIndex] = joined else lines.add(part)
    }
    return lines.joinToString("\n")
}

/** A line of parts ("Nothing downloading · Queue stopped") that, where large text can't hold it, takes more lines. */
@Composable
fun PartsText(text: String, style: TextStyle, color: Color, modifier: Modifier = Modifier) {
    val measurer = rememberTextMeasurer()
    BoxWithConstraints {
        val width = constraints.maxWidth
        val shown = betweenParts(text) { measurer.measure(it, style, softWrap = false, maxLines = 1).size.width <= width }
        // Four lines: a part longer than a line (a long site's name) wraps and the part after it still shows.
        Text(shown, modifier, color = color, style = style, maxLines = 4, overflow = TextOverflow.Ellipsis)
    }
}

/** A name with a break allowed after each - . _ (a zero-width space there): a long one wraps where a reader expects. */
private fun breakableName(name: String): String = name.replace(Regex("([-._])(?=.)"), "$1\u200B")

/**
 * A file's name, whole: a long one wraps to more lines rather than end in …, breaking after - . _ (phone/layout.md,
 * spanish-large.png), each line filled before the next. TalkBack and tests read the name as it is, without the breaks.
 */
@Composable
fun FileName(name: String, modifier: Modifier = Modifier, style: TextStyle = androidx.compose.material3.LocalTextStyle.current) {
    var layout by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf<androidx.compose.ui.text.TextLayoutResult?>(null) }
    Text(
        breakableName(name),
        modifier.clearAndSetSemantics {
            text = AnnotatedString(name)
            getTextLayoutResult { out -> layout?.let { out.add(it); true } ?: false }
        },
        style = style.copy(lineBreak = androidx.compose.ui.text.style.LineBreak.Simple, hyphens = androidx.compose.ui.text.style.Hyphens.None),
        onTextLayout = { layout = it },
    )
}

/** Whether the phone's text is larger than normal: where a line may take two, and a row may grow. */
@Composable
fun largeText(): Boolean = androidx.compose.ui.platform.LocalDensity.current.fontScale > 1.05f

@Composable
fun SmallIcon(icon: ImageVector, modifier: Modifier = Modifier) =
    Icon(icon, contentDescription = null, modifier = modifier.size(24.dp), tint = LocalContentColor.current)


/**
 * The bubble after a page's download was added ("Downloading “clip.mp4”", "Added to the queue: …"), for two and a half
 * seconds, in the look of the buttons' tooltips (Herbert, 2026-12-03: "a tiny popup bubble like this one for back").
 */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun AddedBubble(ui: Ui, modifier: Modifier = Modifier) {
    val added by ui.model.addedBubble.collectAsState()
    var shown by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(added) {
        val (text, stamp) = added ?: return@LaunchedEffect
        val left = 2500L - (System.nanoTime() - stamp) / 1_000_000
        if (left <= 0) return@LaunchedEffect
        shown = text
        kotlinx.coroutines.delay(left)
        shown = null
    }
    val text = shown ?: return
    androidx.compose.material3.Surface(
        modifier.testTag("added-bubble").semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite },
        shape = androidx.compose.material3.TooltipDefaults.plainTooltipContainerShape,
        color = MaterialTheme.colorScheme.inverseSurface,
        contentColor = MaterialTheme.colorScheme.inverseOnSurface,
    ) {
        Text(text, Modifier.padding(horizontal = 8.dp, vertical = 4.dp), style = MaterialTheme.typography.bodySmall, maxLines = 2,
             overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
    }
}
