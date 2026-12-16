package com.dnklhrzmnn.herbsdownloadmanager.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/*
 * Light and dark follow the phone, in the colours of Android's own Files app (com.google.android.documentsui), not
 * the wallpaper's (layout.md, dunkelherzmann's decision 4). Measured from ShotsTest's files-app-light.png and
 * files-app-dark.png on the hdm-test emulator: the background, the text, the icons, the chips' and tiles' outline and
 * the blue of its "Downloads" link. The Files app has no header band; ours is one step off the background
 * (design.md 12: the header stands apart from the content), in the same neutral greys.
 */

/** The Files app's light colours. */
val FilesLight = lightColorScheme(
    primary = Color(0xFF1E88E5), // the "Downloads" link
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE4F1FC), // the accent at 12 % on white: the chosen chip, the + button
    onPrimaryContainer = Color(0xFF0D47A1),
    secondary = Color(0xFF1E88E5),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFE4F1FC), // selection mode's band and rows
    onSecondaryContainer = Color(0xFF1A1B20),
    tertiary = Color(0xFF1E88E5),
    background = Color.White,
    onBackground = Color(0xFF1A1B20),
    surface = Color.White, // the screen
    onSurface = Color(0xFF1A1B20), // titles and names
    surfaceVariant = Color(0xFFE0E0E0), // a bar's track
    onSurfaceVariant = Color(0xFF5F6368), // secondary text, as the folder glyphs
    outline = Color(0xFF80868B),
    outlineVariant = Color(0xFFE0E0E0), // the chips' and tiles' outline
    surfaceContainerLowest = Color.White,
    surfaceContainerLow = Color(0xFFF8F9FA),
    surfaceContainer = Color(0xFFF1F3F4),
    surfaceContainerHigh = Color(0xFFF1F3F4), // the header band, dialogs, menus
    surfaceContainerHighest = Color(0xFFE8EAED), // a row's round button
    inverseSurface = Color(0xFF303134),
    inverseOnSurface = Color(0xFFF1F3F4),
    inversePrimary = Color(0xFF8AB4F8),
    error = Color(0xFFB3261E),
    scrim = Color.Black,
)

/** The Files app's dark colours. */
val FilesDark = darkColorScheme(
    primary = Color(0xFF8AB4F8), // the "Downloads" link
    onPrimary = Color(0xFF062E6F),
    primaryContainer = Color(0xFF333B4A), // the accent at 18 % on the background
    onPrimaryContainer = Color(0xFFD2E3FC),
    secondary = Color(0xFF8AB4F8),
    onSecondary = Color(0xFF062E6F),
    secondaryContainer = Color(0xFF333B4A),
    onSecondaryContainer = Color(0xFFE2E2E9),
    tertiary = Color(0xFF8AB4F8),
    background = Color(0xFF202124),
    onBackground = Color(0xFFE2E2E9),
    surface = Color(0xFF202124),
    onSurface = Color(0xFFE2E2E9),
    surfaceVariant = Color(0xFF3C4043),
    onSurfaceVariant = Color(0xFFBDC1C6),
    outline = Color(0xFF9AA0A6),
    outlineVariant = Color(0xFF5F6368),
    surfaceContainerLowest = Color(0xFF1A1B1E),
    surfaceContainerLow = Color(0xFF232427),
    surfaceContainer = Color(0xFF292A2D),
    surfaceContainerHigh = Color(0xFF2D2E31),
    surfaceContainerHighest = Color(0xFF3C4043),
    inverseSurface = Color(0xFFE2E2E9),
    inverseOnSurface = Color(0xFF303134),
    inversePrimary = Color(0xFF1E88E5),
    error = Color(0xFFF2B8B5),
    onError = Color(0xFF601410),
    scrim = Color.Black,
)

/** Light and dark follow the phone, live; the colours are the Files app's on every phone. */
@Composable
fun HdmTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (isSystemInDarkTheme()) FilesDark else FilesLight, content = content)
}
