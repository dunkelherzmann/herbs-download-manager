package com.herbertcisneros.herbsdownloadmanager

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity

/**
 * Herb's DM in Android's Sharesheet (layout.md, Share): hands what was shared to the app's own window. One link opens
 * in a new web tab there, since some links only work once a browser has opened their page (a site's cookies, a
 * player's token), and the page's media is found from there; several links open Add Links.
 */
class ShareActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        startActivity(
            Intent(this, MainActivity::class.java).setAction(MainActivity.ACTION_LINKS)
                .putStringArrayListExtra(MainActivity.EXTRA_LINKS, ArrayList(MainActivity.sharedLinks(intent)))
                .putExtra(MainActivity.EXTRA_FROM, t("share.sharedText"))
                .putExtra(MainActivity.EXTRA_BROWSE, true)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
        finish()
    }
}
