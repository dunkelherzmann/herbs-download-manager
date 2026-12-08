package com.herbertcisneros.herbsdownloadmanager

import com.herbertcisneros.herbsdownloadmanager.ui.LoginAsks
import com.herbertcisneros.herbsdownloadmanager.ui.sameSite
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.assertFalse
import org.junit.Test

/** Which failed download's server login the box asks for (bugs.md 2026-12-08, LoginAsk.kt). */
class LoginAsksTest {
    /** A wrong password: Sign in restarts the download and the server refuses it again before the list looks. */
    @Test fun aLoginRefusedAgainBeforeTheListSawItsDownloadRunningIsAskedForAgain() {
        val asks = LoginAsks()
        val failed = listOf(1uL)
        assertEquals(1uL, asks.next(failed, open = false))
        assertNull("asked twice while the box is open", asks.next(failed, open = true))
        val turn = asks.turn
        asks.signedIn(listOf(1uL))
        // The list is unchanged (refused again before it looked), so only the turn makes the box look again.
        assertNotEquals("Sign in didn't make the box look at the list again", turn, asks.turn)
        // The list's next look: failed for a login again, never seen running.
        assertEquals("the refused login wasn't asked for again", 1uL, asks.next(failed, open = false))
    }

    @Test fun aCancelledLoginIsAskedForAgainOnlyOnceItsDownloadRunsAgain() {
        val asks = LoginAsks()
        val failed = listOf(1uL)
        assertEquals(1uL, asks.next(failed, open = false))
        assertNull("asked again after Cancel", asks.next(failed, open = false))
        asks.next(emptyList(), open = false) // retried: running
        assertEquals(1uL, asks.next(failed, open = false))
    }

    /** Sign in on one host starts every download waiting on its site, so all of them are asked for again if refused. */
    @Test fun aLoginCoversEveryHostOfItsSite() {
        assertTrue(sameSite("files.example.org", "files.example.org"))
        assertTrue("a host under the site", sameSite("files.example.org", "dl.files.example.org"))
        assertTrue("www. is the site", sameSite("www.example.org", "cdn.example.org"))
        assertFalse(sameSite("example.org", "notexample.org"))
        assertFalse(sameSite("files.example.org", "example.org"))
    }
}
