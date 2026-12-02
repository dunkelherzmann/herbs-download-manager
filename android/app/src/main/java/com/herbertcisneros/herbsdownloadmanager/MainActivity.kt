package com.herbertcisneros.herbsdownloadmanager

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.herbertcisneros.herbsdownloadmanager.core.findLinks
import com.herbertcisneros.herbsdownloadmanager.ui.App
import com.herbertcisneros.herbsdownloadmanager.ui.HdmTheme
import com.herbertcisneros.herbsdownloadmanager.ui.Screen
import com.herbertcisneros.herbsdownloadmanager.ui.Ui
import com.herbertcisneros.herbsdownloadmanager.ui.openLinks

/** The app's one window: the list and every full screen. Several shared links open Add Links here. */
class MainActivity : ComponentActivity() {
    private lateinit var ui: Ui

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        ui = Ui(AppModel.get(this)) { finish() }
        handle(intent)
        setContent { HdmTheme { App(ui) } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    private fun handle(intent: Intent?) {
        when (intent?.action) {
            ACTION_LINKS -> openLinks(ui, intent.getStringArrayListExtra(EXTRA_LINKS).orEmpty(), intent.getStringExtra(EXTRA_FROM) ?: "a shared text")
            ACTION_DOWNLOAD -> {
                val id = intent.getLongExtra(EXTRA_ID, -1)
                ui.home()
                if (id >= 0) ui.go(Screen.Detail(id.toULong()))
            }
        }
    }

    companion object {
        const val ACTION_LINKS = "com.herbertcisneros.herbsdownloadmanager.LINKS"
        const val ACTION_DOWNLOAD = "com.herbertcisneros.herbsdownloadmanager.DOWNLOAD"
        const val EXTRA_LINKS = "links"
        const val EXTRA_FROM = "from"
        const val EXTRA_ID = "id"

        /** The links in a shared text, in order, each once. */
        fun sharedLinks(intent: Intent): List<String> {
            val text = listOfNotNull(intent.getStringExtra(Intent.EXTRA_TEXT), intent.getStringExtra(Intent.EXTRA_SUBJECT), intent.dataString).joinToString("\n")
            return findLinks(text).distinct()
        }
    }
}
