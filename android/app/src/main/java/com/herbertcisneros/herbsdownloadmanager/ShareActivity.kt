package com.herbertcisneros.herbsdownloadmanager

import android.content.Intent
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.LaunchedEffect
import com.herbertcisneros.herbsdownloadmanager.browser.HiddenPages
import com.herbertcisneros.herbsdownloadmanager.ui.HdmTheme
import com.herbertcisneros.herbsdownloadmanager.ui.NewDownloadSheet
import com.herbertcisneros.herbsdownloadmanager.ui.NewRequest
import com.herbertcisneros.herbsdownloadmanager.ui.Questions
import com.herbertcisneros.herbsdownloadmanager.ui.Ui
import com.herbertcisneros.herbsdownloadmanager.ui.permissionAsker

/**
 * Herb's DM in Android's Sharesheet (layout.md, Share): one link opens New Download over the app that shared it, and
 * Download or Add to Queue leaves you there with a short message. Several links, or none, go to the app's own window.
 */
class ShareActivity : ComponentActivity() {
    private val askPermissions = permissionAsker()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val links = MainActivity.sharedLinks(intent)
        if (links.size != 1) {
            startActivity(
                Intent(this, MainActivity::class.java).setAction(MainActivity.ACTION_LINKS)
                    .putStringArrayListExtra(MainActivity.EXTRA_LINKS, ArrayList(links))
                    .putExtra(MainActivity.EXTRA_FROM, t("share.sharedText"))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
            finish()
            return
        }
        enableEdgeToEdge()
        val ui = Ui(AppModel.get(this), { finish() }, main = false)
        ui.askPermissions = askPermissions
        ui.newDownload = NewRequest(links[0])
        ui.onAdded = { name, started ->
            Toast.makeText(this, if (started) t("share.downloading", "name" to name) else t("share.addedToQueue", "name" to name), Toast.LENGTH_SHORT).show()
        }
        setContent {
            HdmTheme {
                HiddenPages()
                val request = ui.newDownload
                if (request != null) NewDownloadSheet(ui, request) else LaunchedEffect(Unit) { finish() }
                ui.ask?.let { Questions(ui, it) }
            }
        }
    }
}
