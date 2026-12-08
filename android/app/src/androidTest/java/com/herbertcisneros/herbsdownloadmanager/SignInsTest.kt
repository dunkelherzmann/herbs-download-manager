package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * No password vault on the phone (bugs.md 2026-12-08, Herbert: "let the OS-level password manager handle that"): a
 * server's login is asked for when it wants one and kept until the app quits, its fields filled by the phone's password
 * manager; pages' cookies for downloads stay saved under a key of the phone's keystore; earlier site logins keep their
 * cookies and lose their passwords. hd-mock's login.bin wants herb / test-password, and browse/guarded.bin the page's
 * cookie (hdm=page) and address.
 */
class SignInsTest : Base() {
    private fun onMain(what: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(what)
    private fun go(screen: com.herbertcisneros.herbsdownloadmanager.ui.Screen) = onMain { com.herbertcisneros.herbsdownloadmanager.ui.Ui.last!!.go(screen) }
    private fun field(type: ContentType) = rule.onNode(hasSetTextAction() and SemanticsMatcher.expectValue(SemanticsProperties.ContentType, type))
    private fun status(id: ULong) = model.core.rows().firstOrNull { it.id == id }?.status
    private fun waitFinished(id: ULong) = runCatching { waitUntil(60) { status(id) is com.herbertcisneros.herbsdownloadmanager.core.DownloadStatus.Finished } }
        .getOrElse { throw AssertionError("not finished: ${status(id)}; on screen: ${onScreen()}", it) }
    private val pageUrl get() = "$L/browse/page.html"
    /** The login box's heading; the row's error ("The server asks for…") must not match it. */
    private val asks get() = "${android.net.Uri.parse(L).host} asks for a username and password"

    /** Every file the app keeps, as text: none may hold a password or a cookie in the clear. */
    private fun kept(): String = model.dataDir.walkTopDown().filter { it.isFile }.joinToString("\n") { runCatching { it.readText() }.getOrDefault("") }

    /** As after the app's process ended: the same folders, a new list and core. */
    private fun quitAndStart() {
        val data = model.dataDir
        model = AppModel.reset(ctx, data, dl)
        restartApp()
    }

    @Test fun aServerThatWantsALoginAsksForOneKeptOnlyUntilTheAppQuits() {
        val id = addDirect("$L/login.bin")
        waitFor(asks, 60)
        waitFor("keeps this sign-in until it quits")
        // The phone's password manager (Google's, Bitwarden…) fills them: Android's autofill reads these.
        field(ContentType.Username).performTextInput("herb")
        field(ContentType.Password).performTextInput("test-password")
        rule.onNodeWithText("Sign in").performClick()
        waitFinished(id)
        assertFalse("the password was written to disk", kept().contains("test-password"))
        assertFalse(File(model.dataDir, "sign-ins.json").exists())

        model.core.remove(listOf(id), true)
        quitAndStart()
        val again = addDirect("$L/login.bin")
        waitFor(asks, 60)
        assertTrue("the login was kept after the app quit", status(again) !is com.herbertcisneros.herbsdownloadmanager.core.DownloadStatus.Finished)
    }

    @Test fun aRefusedLoginIsAskedForAgainWithItsUserNameAndCancelLeavesItFailed() {
        val id = addDirect("$L/login.bin")
        waitFor(asks, 60)
        field(ContentType.Username).performTextInput("herb")
        field(ContentType.Password).performTextInput("wrong")
        rule.onNodeWithText("Sign in").performClick()
        waitFor("weren't accepted", 60)
        field(ContentType.Username).assert(androidx.compose.ui.test.hasText("herb"))
        rule.onNodeWithText("Cancel").performClick()
        waitGone("weren't accepted")
        Thread.sleep(1500)
        assertFalse("asked again after Cancel", onScreen().contains(asks))
        assertTrue(status(id) is com.herbertcisneros.herbsdownloadmanager.core.DownloadStatus.Failed)
    }

    /**
     * The race the pictures found: Sign in restarts the download and the server refuses it again before the list is
     * read, so the next list equals the one shown and the screen gets no new list. The box must still ask again.
     */
    @Test fun aLoginRefusedAgainBeforeTheListIsReadIsAskedForAgain() {
        val host = android.net.Uri.parse(L).host!!
        val id = addDirect("$L/login.bin")
        waitFor(asks, 60)
        field(ContentType.Username).performTextInput("herb")
        field(ContentType.Password).performTextInput("wrong")
        model.holdList = true
        try {
            rule.onNodeWithText("Sign in").performClick()
            waitUntil(30) { model.core.signedInUser(host) == "herb" }
            // Restarted and refused again (a local server answers in milliseconds), all unseen by the list.
            Thread.sleep(3000)
            val row = model.core.rows().first { it.id == id }
            assertTrue("not refused again: ${row.status}", row.needsLogin != null)
        } finally {
            model.holdList = false
        }
        runCatching { waitFor("weren't accepted", 15) }
            .getOrElse { throw AssertionError("the box didn't ask again; on screen: ${onScreen()}", it) }
    }

    @Test fun settingsHasNoSiteLoginsOrAdministratorPasswordButOpensThePhonesPasswords() {
        go(com.herbertcisneros.herbsdownloadmanager.ui.Screen.Settings)
        waitFor("Server limits")
        assertTrue("Site logins is still in Settings", rule.onAllNodes(hasText("Site logins")).fetchSemanticsNodes().isEmpty())
        assertTrue(rule.onAllNodes(hasText("Administrator", substring = true, ignoreCase = true)).fetchSemanticsNodes().isEmpty())
        // Settings ▸ Browser ▸ Passwords: the phone's own password manager.
        assertTrue(rule.onAllNodes(hasText("Passwords")).fetchSemanticsNodes().isNotEmpty())
    }

    @Test fun aPagesCookiesForADownloadAreKeptEncryptedAcrossARestart() {
        val url = "$L/browse/guarded.bin"
        val r = model.add(url, emptyList(), dl.path, null, null, 4u, false, null, false, false,
            com.herbertcisneros.herbsdownloadmanager.ui.NewRequest(url, referer = pageUrl, cookies = "hdm=page"))!!
        waitUntil { File(model.dataDir, "site-cookies").exists() }
        assertFalse("the cookie was written in the clear", kept().contains("hdm=page"))
        quitAndStart()
        model.core.resume(listOf(r.id))
        waitFinished(r.id)
    }

    /** A site login saved by an earlier version: its cookies stay for downloads, its password goes, said once. */
    @Test fun earlierSiteLoginsKeepTheirCookiesAndLoseTheirPasswords() {
        val host = android.net.Uri.parse(L).host!!
        File(model.dataDir, "sign-ins.json").writeText(
            """{"protection":{"kind":"plain"},"sites":[{"site":"$host","user":"herb","referer":"$pageUrl",""" +
                """"secret":{"plain":{"password":"test-password","cookies":"hdm=page"}}}]}""")
        quitAndStart()
        waitFor("no longer saves passwords", 30)
        waitFor("Cookies from saved site logins were kept")
        assertFalse(File(model.dataDir, "sign-ins.json").exists())
        assertFalse("the old password is still on disk", kept().contains("test-password"))
        val guarded = addDirect("$L/browse/guarded.bin")
        waitFinished(guarded)
        // The password went: the server's login is asked for.
        addDirect("$L/login.bin")
        waitFor(asks, 60)

        quitAndStart()
        Thread.sleep(2000)
        assertFalse("said again", onScreen().contains("password manager"))
    }

    /** The earlier site logins' file stays until their cookies are kept (a save that fails is tried again next start). */
    @Test fun earlierSiteLoginsStayUntilTheirCookiesAreKept() {
        val host = android.net.Uri.parse(L).host!!
        val old = File(model.dataDir, "sign-ins.json")
        old.writeText(
            """{"protection":{"kind":"plain"},"sites":[{"site":"$host","user":"herb","referer":"$pageUrl",""" +
                """"secret":{"plain":{"password":"test-password","cookies":"hdm=page"}}}]}""")
        // A folder where the kept cookies go: they can't be saved.
        val blocked = File(model.dataDir, "site-cookies")
        blocked.deleteRecursively()
        File(blocked, "in-the-way").apply { parentFile!!.mkdirs(); writeText("x") }
        try {
            quitAndStart()
            Thread.sleep(2000)
            assertTrue("the earlier site logins went though their cookies weren't kept", old.exists())
            assertFalse("said they were kept", onScreen().contains("were kept"))
        } finally {
            blocked.deleteRecursively()
        }
        quitAndStart()
        waitFor("Cookies from saved site logins were kept", 30)
        assertFalse(old.exists())
    }

    private fun androidx.compose.ui.test.junit4.ComposeTestRule.onNodeWithText(text: String) =
        onNode(hasText(text) and androidx.compose.ui.test.hasClickAction())
}
