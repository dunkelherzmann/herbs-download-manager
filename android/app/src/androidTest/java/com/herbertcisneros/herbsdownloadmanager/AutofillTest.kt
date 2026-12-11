package com.herbertcisneros.herbsdownloadmanager

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.browser.Gecko
import com.herbertcisneros.herbsdownloadmanager.browser.Page
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CopyOnWriteArrayList

/**
 * bugs.d/P1-android-password-managers.md (Herbert, 2026-12-10): "make sure HDM for android can call bitwarden and any
 * other password manager to fill in or save any login data"; where it failed for him: "Web page logins". The phone's
 * password manager is reached through Android's autofill framework, as Bitwarden's, Google's and 1Password's are: these
 * tests make [TestPasswordManager] the phone's autofill service while they run (the phone's own comes back after), and
 * check what it is asked and what it fills, on a real sign-in page (the-internet.herokuapp.com's, a public practice site
 * whose account is printed on the page).
 */
class AutofillTest : Base() {
    companion object {
        @org.junit.BeforeClass @JvmStatic fun geckoPrefs() = BrowseTest.geckoPrefs()
        const val LOGIN = "https://the-internet.herokuapp.com/login"
        const val SECURE = "https://the-internet.herokuapp.com/secure"
        const val BASIC = "https://the-internet.herokuapp.com/basic_auth"
        const val BASIC_USER = "admin"
        const val BASIC_PASSWORD = "admin"
        /** A password typed by hand, not the stand-in's. */
        const val TYPED = "TEST typed password"
    }

    private val device get() = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
    private fun shell(command: String): String {
        val out = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command)
        return android.os.ParcelFileDescriptor.AutoCloseInputStream(out).bufferedReader().readText().trim()
    }

    /** What the stand-in was asked: (FILL or SAVE, its extras). */
    private val asked = CopyOnWriteArrayList<Pair<String, android.os.Bundle>>()
    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) { asked += i.action!!.substringAfterLast('.') to (i.extras ?: android.os.Bundle()) }
    }
    private var phonesOwn: String? = null

    override fun beforeLaunch() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync { Browser.reset() }
        val test = InstrumentationRegistry.getInstrumentation().context.packageName
        phonesOwn = shell("settings get secure autofill_service")
        shell("settings put secure autofill_service $test/${TestPasswordManager::class.java.name}")
        ctx.registerReceiver(receiver, IntentFilter().apply { addAction(TestPasswordManager.FILL); addAction(TestPasswordManager.SAVE) },
            Context.RECEIVER_EXPORTED)
    }

    @After fun phonesOwnBack() {
        runCatching { ctx.unregisterReceiver(receiver) }
        val own = phonesOwn
        shell(if (own.isNullOrEmpty() || own == "null") "settings delete secure autofill_service" else "settings put secure autofill_service $own")
    }

    private val page: Page get() = Browser.shown!!

    private fun browse() {
        rule.onNodeWithTag("browser-button").performClick()
        runCatching { waitUntil(90) { Gecko.ready.value && Browser.shown != null } }
            .onFailure { throw AssertionError("Browser didn't open: ready ${Gecko.ready.value}, page ${Browser.shown}", it) }
        runCatching { waitUntil(5) { keyboardShown() } }
        hideKeyboard()
    }

    /**
     * Puts the keyboard away through the window's own controller. Not Back: with Android's list of logins up, or the
     * keyboard already going, Back left the browser; and not Espresso's closeSoftKeyboard, which waits for the app's
     * window to have focus (it may not, while that list is up).
     */
    private fun hideKeyboard() {
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
                .getActivitiesInStage(androidx.test.runner.lifecycle.Stage.RESUMED).firstOrNull()?.window?.let {
                    androidx.core.view.WindowCompat.getInsetsController(it, it.decorView).hide(androidx.core.view.WindowInsetsCompat.Type.ime())
                }
        }
        waitUntil(10) { !keyboardShown() }
        Thread.sleep(700) // the view grown back to its whole height
    }

    private fun open(url: String) {
        rule.runOnUiThread { page.go(url) }
        runCatching { waitUntil(60) { Browser.shown?.url == url && !(Browser.shown?.loading ?: true) } }
            .onFailure { throw AssertionError("$url didn't load: at ${Browser.shown?.url}, loading ${Browser.shown?.loading}", it) }
        Thread.sleep(700)
    }

    /** The page's text fields as Android's accessibility sees them (GeckoView gives them as EditTexts), top first. */
    private fun fields(): List<androidx.test.uiautomator.UiObject2> {
        val page = pageOnScreen()
        return device.findObjects(By.clazz("android.widget.EditText").pkg(ctx.packageName))
            .filter { page.contains(it.visibleBounds.centerX(), it.visibleBounds.centerY()) }.sortedBy { it.visibleBounds.top }
    }

    /** Where the page's view (the GeckoView) is on the screen: the app's own fields (the address) lie outside it. */
    private fun pageOnScreen(): android.graphics.Rect {
        var bounds = android.graphics.Rect()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val activity = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
                .getActivitiesInStage(androidx.test.runner.lifecycle.Stage.RESUMED).firstOrNull() ?: return@runOnMainSync
            fun find(v: android.view.View): org.mozilla.geckoview.GeckoView? = v as? org.mozilla.geckoview.GeckoView
                ?: (v as? android.view.ViewGroup)?.let { g -> (0 until g.childCount).firstNotNullOfOrNull { find(g.getChildAt(it)) } }
            val gecko = find(activity.window.decorView) ?: return@runOnMainSync
            val at = IntArray(2).also(gecko::getLocationOnScreen)
            bounds = android.graphics.Rect(at[0], at[1], at[0] + gecko.width, at[1] + gecko.height)
        }
        return bounds
    }

    private fun requests(kind: String) = asked.filter { it.first == kind }.map { it.second }
    private fun describe() = asked.joinToString("\n") { (k, b) ->
        "$k from ${b.getString("package")} at ${b.getString("domain")}: ${b.getStringArrayList("fields")}" }.ifEmpty { "(nothing)" }

    /**
     * A web page's sign-in fields: tapping the user name field asks the phone's password manager, with the page's web
     * domain (how Bitwarden and the others match a site's saved logins), and its login fills both fields: the page then
     * signs in with it.
     */
    @Test fun thePhonesPasswordManagerFillsAWebPagesSignIn() {
        browse()
        open(LOGIN)
        runCatching { waitUntil(20) { fields().size >= 2 } }.onFailure { throw AssertionError("fields: ${fields().size}", it) }
        val button = loginButton()
        // A new tab's address field asked already, as the tab opened: only what the page's field asks counts.
        asked.clear()
        fields().first().click()
        runCatching { waitUntil(20) { requests("FILL").isNotEmpty() } }
            .onFailure { throw AssertionError("the password manager was never asked; asked: ${describe()}; autofill: ${autofillState()}", it) }
        val fill = requests("FILL").last()
        assertEquals("asked for the app", ctx.packageName, fill.getString("package"))
        assertEquals("with the page's web domain: ${describe()}", "the-internet.herokuapp.com", fill.getString("domain"))
        val offer = device.wait(Until.findObject(By.text(TestPasswordManager.OFFER)), 15_000)
            ?: throw AssertionError("no \"${TestPasswordManager.OFFER}\" offered on screen; asked: ${describe()}")
        offer.click()
        runCatching { waitUntil(15) { fields().firstOrNull()?.text == TestPasswordManager.USER } }
            .onFailure { throw AssertionError("user name not filled: ${fields().map { it.text }}", it) }
        signIn(button)
        runCatching { waitUntil(30) { Browser.shown?.url == SECURE } }
            .onFailure { throw AssertionError("not signed in with the filled login: at ${Browser.shown?.url}", it) }
    }

    /**
     * A login typed into a web page by hand: once the page is sent, the phone's password manager is asked to save it,
     * with the page's web domain and what was typed. The typed login is one the stand-in doesn't hold (the practice
     * account with a new password): Android rightly asks nothing for a login the password manager just offered. The
     * page refuses that password, as many a first try is refused; browsers offer the save all the same.
     */
    @Test fun thePhonesPasswordManagerIsAskedToSaveAWebPagesSignIn() {
        browse()
        open(LOGIN)
        runCatching { waitUntil(20) { fields().size >= 2 } }.onFailure { throw AssertionError("fields: ${fields().size}", it) }
        val button = loginButton()
        asked.clear()
        // Both found before the first tap: Android's autofill list, once up, hides the second from UiAutomator.
        val (user, password) = fields()
        user.click(); Thread.sleep(500)
        user.text = TestPasswordManager.USER
        password.click(); Thread.sleep(500)
        password.text = TYPED
        signIn(button)
        // Android's own question ("Save to HDM test password manager?"), then the save request.
        val save = device.wait(Until.findObject(By.res("android", "autofill_save_yes")), 30_000)
            ?: throw AssertionError("Android never offered to save; at ${Browser.shown?.url}; asked: ${describe()}; autofill: ${autofillState()}")
        save.click()
        runCatching { waitUntil(20) { requests("SAVE").isNotEmpty() } }
            .onFailure { throw AssertionError("no save request; asked: ${describe()}", it) }
        val saved = requests("SAVE").last()
        assertEquals("the-internet.herokuapp.com", saved.getString("domain"))
        assertEquals(TestPasswordManager.USER, saved.getString("user"))
        assertEquals(TYPED, saved.getString("password"))
        assertTrue(saved.getStringArrayList("fields")!!.isNotEmpty())
    }

    /**
     * A sign-in inside a frame (a page that shows a sign-in form in a frame of its own, as shops show a bank's): the
     * frame's fields reach the phone's password manager and its login fills them. The practice site refuses to be
     * framed, so the frame holds a form of its own.
     */
    @Test fun thePhonesPasswordManagerFillsASignInInsideAFrame() {
        browse()
        val form = "<form action='/'><input name='username' autocomplete='username'><input type='password' name='password'><button>Login</button></form>"
        val frame = "data:text/html,<p>TEST frame</p><iframe srcdoc=\"$form\" style=\"width:100%25;height:60vh;border:0\"></iframe>"
        rule.runOnUiThread { page.session.loadUri(frame) }
        runCatching { waitUntil(60) { fields().size >= 2 } }
            .onFailure { throw AssertionError("the frame's fields: ${fields().size}; on screen: ${onScreenText().take(600)}", it) }
        Thread.sleep(700)
        asked.clear()
        fields().first().click()
        runCatching { waitUntil(20) { requests("FILL").isNotEmpty() } }
            .onFailure { throw AssertionError("the password manager was never asked; asked: ${describe()}", it) }
        assertTrue("the frame's fields: ${describe()}", requests("FILL").last().getStringArrayList("fields")!!.any { "type=password" in it })
        (device.wait(Until.findObject(By.text(TestPasswordManager.OFFER)), 15_000)
            ?: throw AssertionError("no \"${TestPasswordManager.OFFER}\" offered on screen; asked: ${describe()}")).click()
        runCatching { waitUntil(15) { fields().map { it.text }.let { it.firstOrNull() == TestPasswordManager.USER } } }
            .onFailure { throw AssertionError("not filled: ${fields().map { it.text }}", it) }
    }

    /**
     * A site's own sign-in prompt (HTTP sign-in, the box the app shows for it): its fields are the phone's password
     * manager's to fill, and a login typed into them is offered to it to save once Sign in is pressed.
     */
    @Test fun thePhonesPasswordManagerFillsASitesSignInPrompt() {
        browse()
        openSignInPrompt()
        asked.clear()
        rule.onNodeWithTag("auth-user").performClick()
        runCatching { waitUntil(20) { requests("FILL").isNotEmpty() } }
            .onFailure { throw AssertionError("the password manager was never asked; asked: ${describe()}; autofill: ${autofillState()}", it) }
        assertEquals("asked for the app", ctx.packageName, requests("FILL").last().getString("package"))
        (device.wait(Until.findObject(By.text(TestPasswordManager.OFFER)), 15_000)
            ?: throw AssertionError("no \"${TestPasswordManager.OFFER}\" offered on screen; asked: ${describe()}")).click()
        runCatching { waitUntil(15) { promptText("auth-user") == TestPasswordManager.USER } }
            .onFailure { throw AssertionError("user name not filled: ${promptText("auth-user")}", it) }
    }

    @Test fun thePhonesPasswordManagerIsAskedToSaveASitesSignInPrompt() {
        browse()
        openSignInPrompt()
        asked.clear()
        rule.onNodeWithTag("auth-user").performClick()
        rule.onNodeWithTag("auth-user").performTextInput(BASIC_USER)
        rule.onNodeWithTag("auth-password").performClick()
        rule.onNodeWithTag("auth-password").performTextInput(BASIC_PASSWORD)
        rule.onNode(hasText("Sign in") and hasClickAction()).performClick()
        val save = device.wait(Until.findObject(By.res("android", "autofill_save_yes")), 30_000)
            ?: throw AssertionError("Android never offered to save; at ${Browser.shown?.url}; asked: ${describe()}; autofill: ${autofillState()}")
        save.click()
        runCatching { waitUntil(20) { requests("SAVE").isNotEmpty() } }
            .onFailure { throw AssertionError("no save request; asked: ${describe()}", it) }
        val saved = requests("SAVE").last()
        assertEquals(BASIC_USER, saved.getString("user"))
        assertEquals(BASIC_PASSWORD, saved.getString("password"))
        // The site took it: the page behind the prompt opened.
        runCatching { waitUntil(30) { onScreenText().contains("Congratulations") } }
            .onFailure { throw AssertionError("not signed in: ${onScreenText()}", it) }
    }

    /** Opens the-internet's HTTP sign-in page (its account, admin / admin, is printed on its front page). */
    private fun openSignInPrompt() {
        // Gecko keeps a sign-in for the app's run: an earlier test's would answer the site before the prompt shows.
        val cleared = java.util.concurrent.CountDownLatch(1)
        rule.runOnUiThread { Gecko.runtime.storageController.clearData(org.mozilla.geckoview.StorageController.ClearFlags.AUTH_SESSIONS).accept { cleared.countDown() } }
        cleared.await(20, java.util.concurrent.TimeUnit.SECONDS)
        rule.runOnUiThread { page.go(BASIC) }
        runCatching { waitUntil(60) { rule.onAllNodesWithTag("auth-user").fetchSemanticsNodes().isNotEmpty() } }
            .onFailure { throw AssertionError("no sign-in prompt for $BASIC: at ${Browser.shown?.url}", it) }
        Thread.sleep(700)
    }

    private fun promptText(tag: String) = rule.onNodeWithTag(tag).fetchSemanticsNode().config
        .let { if (androidx.compose.ui.semantics.SemanticsProperties.EditableText in it) it[androidx.compose.ui.semantics.SemanticsProperties.EditableText].text else null }

    /** Where the page's Login button is, read once the page has loaded (Gecko's accessibility tree goes partial later). */
    private fun loginButton(): android.graphics.Rect {
        val login = By.text(java.util.regex.Pattern.compile("\\s*Login\\s*"))
        return (device.wait(Until.findObject(login), 15_000) ?: throw AssertionError("no Login button; on screen: ${onScreenText()}")).visibleBounds
    }

    /**
     * Taps the page's Login button where it was, as a person does. The page's heading is tapped first: it puts away
     * Android's list of logins, which would take the tap (and the keyboard's Enter picks its first login, so Enter isn't
     * used); then the keyboard goes, so the page is laid out as it was when the button's place was read.
     */
    private fun signIn(button: android.graphics.Rect) {
        val heading = device.wait(Until.findObject(By.text("Login Page")), 10_000) ?: throw AssertionError("no \"Login Page\" heading")
        heading.click()
        Thread.sleep(700)
        hideKeyboard()
        device.click(button.centerX(), button.centerY())
    }

    /** The texts, labels and kinds of what is on screen (UiAutomator's dump), for a failure's message. */
    private fun onScreenText(): String {
        val out = java.io.ByteArrayOutputStream()
        device.dumpWindowHierarchy(out)
        return Regex("""(?:text|content-desc|class)="([^"]+)"""").findAll(out.toString()).map { it.groupValues[1] }
            .filter { it != "android.view.View" && it != "android.widget.FrameLayout" }.toList().toString()
    }

    /** Android's autofill sessions, for a failure's message. */
    private fun autofillState() = shell("dumpsys autofill").lines()
        .filter { Regex("Session|mFlags|id=|state|Response|mHasCallback|ViewState", RegexOption.IGNORE_CASE).containsMatchIn(it) }
        .take(40).joinToString("\n")

    /**
     * An archive's password (§20) is no login: the password box over Downloads shows the phone's password manager no
     * password field, so it neither offers a login for it nor asks to save what was typed (a Bitwarden "Save password"
     * sheet came up over the app in the design check's pictures, 2026-12-11).
     */
    @Test fun anArchivesPasswordIsNotOfferedToThePasswordManager() {
        model.setSettings(model.settings.value.copy(unpackOn = true))
        asked.clear()
        addDirect("$L/locked-aes.zip")
        waitFor("locked-aes.zip needs a password", 60)
        rule.onNodeWithTag("archive-password-field").performClick()
        rule.onNodeWithTag("archive-password-field").performTextInput("secret")
        rule.onNode(hasText("Unpack") and hasClickAction()).performClick()
        waitFor("unpacked into Album", 60)
        assertTrue("Android offered to save an archive's password; asked: ${describe()}",
            device.wait(Until.findObject(By.res("android", "autofill_save_yes")), 5_000) == null)
        assertTrue("the password manager was asked to save: ${describe()}", requests("SAVE").isEmpty())
        assertTrue("the password manager saw a password field: ${describe()}",
            requests("FILL").none { b -> b.getStringArrayList("fields").orEmpty().any { "password" in it } || b.getString("password") != null })
    }
}
