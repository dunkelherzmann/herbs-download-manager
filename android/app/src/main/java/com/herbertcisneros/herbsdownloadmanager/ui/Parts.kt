package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.foundation.Canvas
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.herbertcisneros.herbsdownloadmanager.core.FileKind
import com.herbertcisneros.herbsdownloadmanager.core.SegmentInfo

/**
 * An icon-only button with its accessible label and a plain tooltip on long press (layout.md's table): the tooltip's
 * first line is the label, the second what it does.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TipButton(icon: ImageVector, label: String, tip: String, enabled: Boolean = true, modifier: Modifier = Modifier, onClick: () -> Unit) {
    TooltipBox(
        positionProvider = BelowInside,
        tooltip = { PlainTooltip { Text(tip) } },
        state = rememberTooltipState(),
    ) {
        IconButton(onClick = onClick, enabled = enabled, modifier = modifier) { Icon(icon, contentDescription = label) }
    }
}

/**
 * Where a tooltip goes: under its button (a header's buttons sit right under the status bar, where one above would be
 * drawn over the clock), and inside the screen with a 16 px margin, so both lines read whole at the right edge.
 */
private object BelowInside : androidx.compose.ui.window.PopupPositionProvider {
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
fun MenuButton(onClick: () -> Unit) {
    TipButton(
        Icons.Outlined.Menu, "Main Menu",
        "Main Menu: every command, from File, Tasks and Help to Trash, Settings and Quit",
        modifier = Modifier.padding(end = 4.dp).border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(10.dp)),
        onClick = onClick,
    )
}

@Composable
fun BackButton(tip: String = "Back: return to the list", onClick: () -> Unit) =
    TipButton(Icons.AutoMirrored.Outlined.ArrowBack, "Back", tip, onClick = onClick)

/** A screen's header: ← (when it has one), the title over an optional line, its own buttons, then ☰. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Header(title: String, subtitle: String? = null, onBack: (() -> Unit)? = null, onMenu: () -> Unit, actions: @Composable RowScope.() -> Unit = {}) {
    TopAppBar(
        title = {
            Column {
                Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (subtitle != null) Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
            }
        },
        navigationIcon = { if (onBack != null) BackButton(onClick = onBack) },
        actions = {
            actions()
            MenuButton(onMenu)
        },
    )
}

/** A command in a screen's own row: an icon over its word, which is its label (selection mode, the Download screen). */
@Composable
fun RowScope.Command(icon: ImageVector, word: String, enabled: Boolean = true, onClick: () -> Unit) {
    TextButton(onClick = onClick, enabled = enabled, modifier = Modifier.weight(1f)) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Icon(icon, contentDescription = null)
            Text(word, fontSize = 12.sp, maxLines = 1, textAlign = TextAlign.Center)
        }
    }
}

@Composable
fun CommandRow(content: @Composable RowScope.() -> Unit) =
    Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), horizontalArrangement = Arrangement.SpaceEvenly, content = content)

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
fun Secondary(text: String, modifier: Modifier = Modifier, color: Color = MaterialTheme.colorScheme.onSurfaceVariant) =
    Text(text, modifier = modifier, style = MaterialTheme.typography.bodySmall, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis)

@Composable
fun SmallIcon(icon: ImageVector, modifier: Modifier = Modifier) =
    Icon(icon, contentDescription = null, modifier = modifier.size(24.dp), tint = LocalContentColor.current)
