package com.herbertcisneros.herbsdownloadmanager

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.herbertcisneros.herbsdownloadmanager.core.findLinks
import com.herbertcisneros.herbsdownloadmanager.ui.App
import com.herbertcisneros.herbsdownloadmanager.ui.HdmTheme
import com.herbertcisneros.herbsdownloadmanager.ui.NewRequest
import com.herbertcisneros.herbsdownloadmanager.ui.Screen
import com.herbertcisneros.herbsdownloadmanager.ui.Ui
import com.herbertcisneros.herbsdownloadmanager.ui.openLinks
import com.herbertcisneros.herbsdownloadmanager.ui.permissionAsker

/**
 * The app's one window: the list and every full screen. A shared link opens a web tab here, several Add Links; a link
 * opened with the app (Open with) opens New download.
 */
class MainActivity : ComponentActivity() {
    private lateinit var ui: Ui
    private val askPermissions = permissionAsker()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // The same tabs and pages when Android makes the window anew (turning the phone, a theme change).
        val model = AppModel.get(this)
        // A change of the phone's language makes the window anew: follow it unless Settings ▸ Language picked one.
        Words.use(this, model.dataDir.path)
        ui = Ui.forMain(model) { finish() }
        ui.askPermissions = askPermissions
        // Once: a window made anew (turning the phone) gets its first intent again, and the tabs are kept.
        if (savedInstanceState == null) handle(intent)
        setContent { HdmTheme { App(ui) } }
    }

    override fun onDestroy() {
        super.onDestroy()
        // The kept Ui mustn't hold this window once it's gone (the next window sets them again).
        ui.finish = {}
        ui.askPermissions = null
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    private fun handle(intent: Intent?) {
        when (intent?.action) {
            ACTION_LINKS -> {
                val links = intent.getStringArrayListExtra(EXTRA_LINKS).orEmpty()
                // One shared link opens its page in a new tab: some links work only once a browser has opened them.
                if (links.size == 1 && intent.getBooleanExtra(EXTRA_BROWSE, false)) ui.openPage(links[0], newTab = true)
                else openLinks(ui, links, intent.getStringExtra(EXTRA_FROM) ?: t("share.sharedText"))
            }
            ACTION_OPEN -> {
                // Another app's Open with (Part III §5.1): New download over Downloads; Back leaves the app there.
                val link = intent.getStringExtra(EXTRA_LINK) ?: return
                ui.home()
                ui.newDownload = NewRequest(link, openPage = true)
            }
            ACTION_DOWNLOAD, ACTION_PAUSE, ACTION_RESTART -> {
                val id = intent.getLongExtra(EXTRA_ID, -1)
                ui.home()
                if (id >= 0) ui.go(Screen.Detail(id.toULong()))
                if (id >= 0 && intent.action == ACTION_PAUSE) ui.pause(listOf(id.toULong()))
                if (id >= 0 && intent.action == ACTION_RESTART) ui.ask = com.herbertcisneros.herbsdownloadmanager.ui.Ask.Restart(listOf(id.toULong()))
            }
            ACTION_LIST -> ui.home()
        }
    }

    companion object {
        const val ACTION_LINKS = "com.herbertcisneros.herbsdownloadmanager.LINKS"
        /** A link another app opened with Herb's DM (a web link, a magnet link, a .torrent file's path): New download. */
        const val ACTION_OPEN = "com.herbertcisneros.herbsdownloadmanager.OPEN"
        const val EXTRA_LINK = "link"
        /** The notification of one download, or a finished one: its Download screen. */
        const val ACTION_DOWNLOAD = "com.herbertcisneros.herbsdownloadmanager.DOWNLOAD"
        /** The notification of several folded into one: the list. */
        const val ACTION_LIST = "com.herbertcisneros.herbsdownloadmanager.LIST"
        /** Pause in the notification of a download that can't resume: its Download screen, asking first. */
        const val ACTION_PAUSE = "com.herbertcisneros.herbsdownloadmanager.PAUSE_ASK"
        /** Restart in a damaged archive's notice: its Download screen, asking first (the data goes). */
        const val ACTION_RESTART = "com.herbertcisneros.herbsdownloadmanager.RESTART_ASK"
        const val EXTRA_LINKS = "links"
        const val EXTRA_FROM = "from"
        /** Links shared from another app: one opens its page in a new web tab rather than New Download. */
        const val EXTRA_BROWSE = "browse"
        const val EXTRA_ID = "id"

        /** The links in a shared text, in order, each once. */
        fun sharedLinks(intent: Intent): List<String> {
            val text = listOfNotNull(intent.getStringExtra(Intent.EXTRA_TEXT), intent.getStringExtra(Intent.EXTRA_SUBJECT), intent.dataString).joinToString("\n")
            return findLinks(text).distinct()
        }
    }
}
