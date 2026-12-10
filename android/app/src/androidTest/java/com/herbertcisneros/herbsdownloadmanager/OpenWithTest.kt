package com.herbertcisneros.herbsdownloadmanager

import android.content.Intent
import android.net.Uri
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ActivityScenario
import androidx.test.espresso.Espresso
import androidx.test.platform.app.InstrumentationRegistry
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.ui.Screen
import com.herbertcisneros.herbsdownloadmanager.ui.Ui
import com.herbertcisneros.herbsdownloadmanager.ui.fileUri
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Links other apps hand over (Part III §5.1): Herb's DM is in Android's Open with for web links, magnet links and
 * .torrent files. A file link opens New download over Downloads, a page opens in a new web tab, a magnet link or a
 * .torrent opens New download for a torrent.
 */
class OpenWithTest : Base() {
    private val ui get() = Ui.last!!
    private val magnet = "magnet:?xt=urn:btih:cc35ab29073482c16e55c3d3d13ee20e0b1d3e72&dn=TEST+magnet"

    private fun open(uri: Uri, type: String? = null) {
        val intent = Intent(Intent.ACTION_VIEW).setClass(ctx, ShareActivity::class.java).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        if (type == null) intent.data = uri else intent.setDataAndType(uri, type)
        ActivityScenario.launch<ShareActivity>(intent)
    }

    /** Android lists the app in Open with for each kind (the manifest's filters), and never as the only choice. */
    @Test fun androidListsTheAppForWebLinksMagnetLinksAndTorrentFiles() {
        // MATCH_ALL: for a web link Android otherwise answers with the default browser alone, as a tap does; Open with
        // lists every app that takes it.
        fun listed(intent: Intent) = ctx.packageManager.queryIntentActivities(intent, android.content.pm.PackageManager.MATCH_ALL)
            .any { it.activityInfo.packageName == ctx.packageName }
        assertTrue("https", listed(Intent(Intent.ACTION_VIEW, Uri.parse("https://example.com/file.zip")).addCategory(Intent.CATEGORY_BROWSABLE)))
        assertTrue("http", listed(Intent(Intent.ACTION_VIEW, Uri.parse("http://example.com/")).addCategory(Intent.CATEGORY_BROWSABLE)))
        assertTrue("magnet", listed(Intent(Intent.ACTION_VIEW, Uri.parse(magnet)).addCategory(Intent.CATEGORY_BROWSABLE)))
        assertTrue(".torrent", listed(Intent(Intent.ACTION_VIEW).setDataAndType(Uri.parse("content://x/y.torrent"), "application/x-bittorrent")))
    }

    @Test fun aFileLinkOpensNewDownloadOverDownloadsAndBackLeavesDownloads() {
        open(Uri.parse("$L/small.bin"))
        waitFor("New download")
        waitFor("$L/small.bin")
        waitUntil { ui.newDownload?.url == "$L/small.bin" }
        assertTrue("over Downloads", ui.screen is Screen.Main)
        Espresso.pressBack()
        waitUntil { ui.newDownload == null }
        assertTrue("left on Downloads", ui.screen is Screen.Main)
        assertTrue("nothing added", model.rows.value.isEmpty())
    }

    @Test fun aPageOpensInANewWebTab() {
        val before = ui.tabs.size
        val page = "$L/browse/page.html"
        open(Uri.parse(page))
        runCatching { waitUntil(90) { Browser.shown?.url == page } }
            .onFailure { throw AssertionError("the page didn't open: at ${Browser.shown?.url}, screen ${ui.screen}, New download ${ui.newDownload}", it) }
        assertEquals("one new tab", before + 1, ui.tabs.size)
        assertNull("no New download", ui.newDownload)
    }

    @Test fun aMagnetLinkOpensNewDownloadForATorrent() {
        open(Uri.parse(magnet))
        waitFor("Getting the torrent's details from peers…")
        waitFor("Up to a minute")
        rule.onNode(hasText("Download") and hasClickAction() and !hasText("New")).assertIsNotEnabled()
        rule.onNode(hasText("Cancel") and hasClickAction()).performClick()
        waitUntil { ui.newDownload == null }
    }

    @Test fun aTorrentFileFromAnotherAppOpensNewDownloadForItsTorrent() {
        val f = File(ctx.cacheDir, "shared/TEST shared.torrent").apply { parentFile!!.mkdirs() }
        InstrumentationRegistry.getInstrumentation().context.assets.open("test.torrent").use { i -> f.outputStream().use { i.copyTo(it) } }
        open(fileUri(ctx, f.path), "application/x-bittorrent")
        waitFor("TEST torrent")
        waitFor("3 of 3 files")
        val url = ui.newDownload!!.url
        assertTrue("read from the app's own copy: $url", url.contains("/opened/") && url.endsWith("/TEST shared.torrent"))
    }

    /** Two different .torrent files of the same name (a browser's "download.torrent") each keep their own copy. */
    @Test fun twoTorrentFilesOfTheSameNameKeepTheirOwnCopies() {
        val f = File(ctx.cacheDir, "shared/TEST shared.torrent").apply { parentFile!!.mkdirs() }
        InstrumentationRegistry.getInstrumentation().context.assets.open("test.torrent").use { i -> f.outputStream().use { i.copyTo(it) } }
        open(fileUri(ctx, f.path), "application/x-bittorrent")
        waitUntil { ui.newDownload != null }
        val first = ui.newDownload!!.url
        Espresso.pressBack()
        waitUntil { ui.newDownload == null }
        open(fileUri(ctx, f.path), "application/x-bittorrent")
        waitUntil { ui.newDownload != null }
        val second = ui.newDownload!!.url
        assertTrue("two copies: $first, $second", first != second && File(first).exists() && File(second).exists())
    }
}
