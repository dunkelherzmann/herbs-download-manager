package com.herbertcisneros.herbsdownloadmanager.ui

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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.graphics.drawable.toBitmap
import com.herbertcisneros.herbsdownloadmanager.BuildConfig
import com.herbertcisneros.herbsdownloadmanager.R
import com.herbertcisneros.herbsdownloadmanager.core.coreVersion

/** The desktop repository: the app's public home (this Android version has no page of its own yet). */
const val HOME_PAGE = "https://github.com/dunkelherzmann/herbs-download-manager"

/** About (layout.md): the icon, the name, the app's and the core's versions, both from scripts/version.sh at build time. */
@Composable
fun AboutDialog(onDismiss: () -> Unit) {
    val ctx = LocalContext.current
    TopAlertDialog(
        onDismissRequest = onDismiss,
        confirmButton = { TextButton(onClick = onDismiss) { Text("OK") } },
        icon = {
            val icon = ContextCompat.getDrawable(ctx, R.mipmap.ic_launcher)!!.toBitmap(192, 192).asImageBitmap()
            Image(icon, contentDescription = null, modifier = Modifier.size(64.dp).clip(CircleShape))
        },
        title = { Text("Herb's Download Manager", textAlign = TextAlign.Center) },
        text = {
            Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Version ${BuildConfig.VERSION_NAME}", textAlign = TextAlign.Center)
                Text("core ${coreVersion()}", textAlign = TextAlign.Center, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text("A download manager · Many connections · Mirrors · Streams", textAlign = TextAlign.Center)
                Text("By dunkelherzmann", textAlign = TextAlign.Center)
                Text("Android version: a local build, not published.", textAlign = TextAlign.Center)
                Text("The app's home (the desktop version):", textAlign = TextAlign.Center)
                // A link in the text, not a button: a button's padding left an empty band above OK.
                Text(
                    HOME_PAGE.removePrefix("https://"), color = MaterialTheme.colorScheme.primary, textAlign = TextAlign.Center,
                    modifier = Modifier.clickable(role = Role.Button) { openLink(ctx, HOME_PAGE) },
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
        Toast.makeText(ctx, "No app on this phone opens web links.", Toast.LENGTH_LONG).show()
    }
}
