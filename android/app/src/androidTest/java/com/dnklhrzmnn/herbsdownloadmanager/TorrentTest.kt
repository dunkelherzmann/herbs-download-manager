package com.dnklhrzmnn.herbsdownloadmanager

import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.platform.app.InstrumentationRegistry
import com.dnklhrzmnn.herbsdownloadmanager.core.bytesText
import com.dnklhrzmnn.herbsdownloadmanager.ui.NewRequest
import com.dnklhrzmnn.herbsdownloadmanager.ui.Screen
import com.dnklhrzmnn.herbsdownloadmanager.ui.Ui
import com.dnklhrzmnn.herbsdownloadmanager.ui.haveRuns
import com.dnklhrzmnn.herbsdownloadmanager.ui.isTorrentLink
import com.dnklhrzmnn.herbsdownloadmanager.ui.limitBytes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Torrents on Android (Part I §19, Part III §5): New download for a torrent and a torrent's screen. The test torrent is
 * core/tests/fixtures/torrent/test.torrent ("TEST torrent": a.bin 300,000 bytes, Sub/b.bin 200,000, c.txt 5,000, no
 * trackers); no peer is needed to read it, choose its files or add it.
 */
class TorrentTest : Base() {
    private val ui get() = Ui.last!!

    private fun torrentFile(): File {
        val f = File(ctx.cacheDir, "TEST torrent.torrent")
        InstrumentationRegistry.getInstrumentation().context.assets.open("test.torrent").use { i -> f.outputStream().use { i.copyTo(it) } }
        return f
    }

    private fun main(what: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(what)

    @Test fun torrentLinksAreToldApart() {
        assertTrue(isTorrentLink("magnet:?xt=urn:btih:cc35ab29073482c16e55c3d3d13ee20e0b1d3e72"))
        assertTrue(isTorrentLink("https://example.com/files/ubuntu.torrent?x=1"))
        assertTrue(isTorrentLink("/storage/emulated/0/Download/Ubuntu.TORRENT"))
        assertFalse(isTorrentLink("https://example.com/torrent/page.html"))
    }

    /** A huge speed limit stays the most there is, never wraps round to a small one (Reviewer, PR #369). */
    @Test fun aHugeSpeedLimitDoesntWrapRound() {
        assertEquals(500_000uL, limitBytes("500", 0))
        assertEquals(ULong.MAX_VALUE, limitBytes("18446744073709551", 1))
        assertEquals(ULong.MAX_VALUE, limitBytes("99999999999999999999999", 0))
        assertEquals(null, limitBytes("", 0))
    }

    @Test fun aTorrentFileShowsItsFilesToChooseAndAddsOnlyThoseChosen() {
        val path = torrentFile().path
        main { ui.newDownload = NewRequest(path) }
        waitFor("TEST torrent")
        waitFor("${bytesText(505_000uL)} · 3 files")
        // The tree: the folder first, with its size, then the files.
        waitFor("Sub")
        waitFor("b.bin")
        waitFor("3 of 3 files · ${bytesText(505_000uL)}")
        rule.onNodeWithContentDescription("Download c.txt").performScrollTo().performClick()
        waitFor("2 of 3 files · ${bytesText(500_000uL)}")
        // The folder's box unticks all of it, and nothing chosen leaves nothing to add.
        rule.onNodeWithContentDescription("Download Sub").performScrollTo().performClick()
        rule.onNodeWithContentDescription("Download a.bin").performScrollTo().performClick()
        waitFor("0 of 3 files")
        rule.onNode(hasText("Add to queue") and hasClickAction()).assertIsNotEnabled()
        rule.onNodeWithContentDescription("Download Sub").performScrollTo().performClick()
        waitFor("1 of 3 files · ${bytesText(200_000uL)}")
        rule.onNodeWithTag("saveTo").assertExists()
        rule.onNode(hasText("Add to queue") and hasClickAction()).performScrollTo().performClick()
        runCatching { waitUntil { model.rows.value.size == 1 } }
            .onFailure { throw AssertionError("the torrent wasn't added: on screen ${onScreen()}", it) }
        val row = model.rows.value.single()
        assertEquals("TEST torrent", row.name)
        val torrent = model.core.torrent(row.id)!!
        assertEquals(listOf("Sub/b.bin"), torrent.files.filter { it.chosen }.map { it.path })
        assertTrue("Add to queue doesn't start it", !row.status.isRunning)
    }

    @Test fun aTorrentsScreenHasFilesPeersTrackersAndOptions() {
        val path = torrentFile().path
        val d = model.core.torrentDetails(path)
        val id = model.core.addTorrent(d.hash, dl.path, listOf(0u), false, false)
        model.refresh()
        main { ui.go(Screen.Detail(id)) }
        waitFor("Files")
        rule.onNode(hasText("Files") and hasClickAction()).performClick()
        waitFor("Skipped")
        waitFor("${bytesText(300_000uL)} · 0%")
        // Ticked while it waits: the core downloads it too.
        rule.onNodeWithContentDescription("Download c.txt").performScrollTo().performClick()
        waitUntil { model.core.torrent(id)!!.files.count { it.chosen } == 2 }
        rule.onNode(hasText("Peers") and hasClickAction()).performClick()
        waitFor("Peers that take only encrypted connections are left out")
        rule.onNode(hasText("Trackers") and hasClickAction()).performClick()
        waitFor("No trackers")
        rule.onNode(hasText("Options") and hasClickAction()).performClick()
        waitFor("No checksum to set")
        rule.onNode(hasText("Info") and hasClickAction()).performClick()
        waitFor(d.hash)
        waitFor("0 of ${d.pieces}")
    }

    /** The bar's runs of pieces it has: side by side parts joined into one (torrent-files mockup). */
    @Test fun thePieceMapJoinsSideBySidePartsIntoRuns() {
        assertEquals(listOf(0 until 2, 3 until 4), haveRuns(listOf(true, true, false, true, false)))
        assertEquals(emptyList<IntRange>(), haveRuns(listOf(false, false)))
        assertEquals(listOf(0 until 3), haveRuns(listOf(true, true, true)))
    }

    /** Info's rows stand evenly apart, those with Copy link and Copy info hash too (Designer, #369: 18 dp, not 12). */
    @Test fun infosRowsWithACopyButtonStandAsFarApartAsTheOthers() {
        val d = model.core.torrentDetails(torrentFile().path)
        val id = model.core.addTorrent(d.hash, dl.path, null, false, false)
        model.refresh()
        main { ui.go(Screen.Detail(id)) }
        waitFor("Info")
        rule.onNode(hasText("Info") and hasClickAction()).performClick()
        waitFor(d.hash)
        // Link, Folder, Size, Info hash, Pieces, Shared. Link and Folder can wrap; the one-line rows, Info hash with its
        // button among them, are one height.
        val heights = rule.onAllNodesWithTag("field", useUnmergedTree = true).fetchSemanticsNodes().map { it.size.height }
        assertTrue("Info shows its six rows: $heights", heights.size == 6)
        assertEquals("one-line rows' heights in px: $heights", 1, heights.drop(2).toSet().size)
    }
}
