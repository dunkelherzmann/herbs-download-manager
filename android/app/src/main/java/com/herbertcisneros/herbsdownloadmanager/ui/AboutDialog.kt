package com.herbertcisneros.herbsdownloadmanager.ui

import com.herbertcisneros.herbsdownloadmanager.t
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.clickable
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.Button
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.graphics.drawable.toBitmap
import com.herbertcisneros.herbsdownloadmanager.BuildConfig
import com.herbertcisneros.herbsdownloadmanager.R
import com.herbertcisneros.herbsdownloadmanager.core.coreVersion

/** The desktop repository: the app's public home (this Android version has no page of its own yet). */
const val HOME_PAGE = "https://github.com/dunkelherzmann/herbs-download-manager"

/**
 * About (layout.md): the icon, the name, the app's and the core's versions, both from scripts/version.sh at build time,
 * and the short "as is" notice with its Licence link, which shows the full notice and LICENSE in About's place.
 */
@Composable
fun AboutDialog(onDismiss: () -> Unit) {
    val ctx = LocalContext.current
    var licence by remember { mutableStateOf(false) }
    if (licence) {
        LicenceDialog { licence = false }
        return
    }
    TopAlertDialog(
        onDismissRequest = onDismiss,
        confirmButton = { Button(onClick = onDismiss) { Text(t("common.ok")) } },
        icon = {
            val icon = ContextCompat.getDrawable(ctx, R.mipmap.ic_launcher)!!.toBitmap(192, 192).asImageBitmap()
            Image(icon, contentDescription = null, modifier = Modifier.size(64.dp).clip(CircleShape))
        },
        title = { Text("Herb's Download Manager", textAlign = TextAlign.Center) },
        text = {
            // Scrolls when large text or a small phone makes it taller than the screen.
            Column(
                Modifier.verticalScroll(rememberScrollState()),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(t("about.version", "version" to BuildConfig.VERSION_NAME), textAlign = TextAlign.Center)
                Text(t("about.core", "version" to coreVersion()), textAlign = TextAlign.Center, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(t("about.tagline"), textAlign = TextAlign.Center)
                Text(t("about.by"), textAlign = TextAlign.Center)
                Text(t("about.android"), textAlign = TextAlign.Center)
                Text(t("about.home"), textAlign = TextAlign.Center)
                // A link in the text, not a button: a button's padding left an empty band above OK.
                Text(
                    HOME_PAGE.removePrefix("https://"), color = MaterialTheme.colorScheme.primary, textAlign = TextAlign.Center,
                    modifier = Modifier.clickable(role = Role.Button) { openLink(ctx, HOME_PAGE) },
                )
                Text(
                    t("about.notice"), Modifier.padding(top = 6.dp), textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.bodySmall,
                )
                Text(
                    t("about.licence"), color = MaterialTheme.colorScheme.primary, textAlign = TextAlign.Center,
                    modifier = Modifier.clickable(role = Role.Button) { licence = true },
                )
            }
        },
    )
}

/** Opens a web link in the phone's browser, or says why it can't (a phone without one). */
fun openLink(ctx: Context, url: String) {
    try {
        ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
    } catch (_: ActivityNotFoundException) {
        Toast.makeText(ctx, t("about.noBrowser"), Toast.LENGTH_LONG).show()
    }
}

/**
 * About's Licence (enhancements.md, the "as is" notice): the full notice in the app's language, then the repository's
 * LICENSE word for word in English (an asset copied at build time). OK goes back to About.
 */
@Composable
private fun LicenceDialog(onBack: () -> Unit) {
    val ctx = LocalContext.current
    // LICENSE's paragraphs are wrapped at 80 columns for a terminal: joined again, so the phone wraps them to its width.
    val mit = remember {
        ctx.assets.open("LICENSE").bufferedReader().use { it.readText() }
            .trim().split(Regex("\n\\s*\n")).joinToString("\n\n") { it.trim().replace(Regex("\\s*\n\\s*"), " ") }
    }
    TopAlertDialog(
        onDismissRequest = onBack,
        confirmButton = { Button(onClick = onBack) { Text(t("common.ok")) } },
        title = { Text(t("about.licence")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(t("about.licence.notice"))
                Text(t("about.licence.mit"), fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
                Text(mit, style = MaterialTheme.typography.bodySmall)
            }
        },
    )
}
