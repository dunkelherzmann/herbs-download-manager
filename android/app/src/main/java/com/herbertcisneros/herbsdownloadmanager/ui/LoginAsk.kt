package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.t
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Whether a login given for `loginHost` covers a download waiting on `host`: the same site or a host under it, as the core
 * decides which downloads Sign in starts again (vault::covers on site_of).
 */
fun sameSite(loginHost: String, host: String): Boolean {
    val site = com.herbertcisneros.herbsdownloadmanager.core.siteOf(loginHost)
    val h = host.lowercase()
    return site.isNotEmpty() && (h == site || h.endsWith(".$site"))
}

/** A server's login asked for: its host, the download that met it, how many more wait for it, the refused user name. */
data class Login(val host: String, val name: String, val more: Int, val refused: String?)

/**
 * Which failed download's login to ask for (bugs.md 2026-12-08): each failure once, so Cancel isn't asked again until
 * the download runs again, and a refusal after Sign in is a new failure, asked for even when it comes before the list
 * ever showed the download running.
 */
class LoginAsks {
    private val asked = mutableSetOf<ULong>()

    /** Bumped by Sign in: the list is looked at again even when it's unchanged (a StateFlow sends equal lists once). */
    var turn by mutableIntStateOf(0)
        private set

    /** The download to ask for now among `waiting` (those failed for a login), or null; none while a box is `open`. */
    fun next(waiting: List<ULong>, open: Boolean): ULong? {
        asked.retainAll(waiting.toSet())
        if (open) return null
        val id = waiting.firstOrNull { it !in asked } ?: return null
        asked += id
        return id
    }

    /** Sign in restarted `ids`: their next refusal is asked for again. */
    fun signedIn(ids: Collection<ULong>) {
        asked.removeAll(ids.toSet())
        turn++
    }
}

/**
 * A download whose server wants a user name and password (SPECIFICATION.md §9.1, as on the desktop): asked once per
 * failure, over any screen. Signing in starts the downloads waiting for that site again; the login is kept in memory
 * until the app quits, never saved. Its fields are the phone's password manager's to fill (bugs.md 2026-12-08).
 */
@Composable
fun LoginAsk(ui: Ui) {
    val model = ui.model
    val rows by model.rows.collectAsState()
    LaunchedEffect(rows, ui.login, ui.loginAsks.turn) {
        // The list as it is now, not as this effect was keyed: after Sign in, the one refresh() showed.
        val waiting = model.rows.value.filter { it.needsLogin != null }
        val id = ui.loginAsks.next(waiting.map { it.id }, open = ui.login != null) ?: return@LaunchedEffect
        val row = waiting.first { it.id == id }
        val host = row.needsLogin!!
        // No suspension between marking it asked and showing the box: a cancelled effect would lose the ask.
        // signedInUser only reads this session's logins in memory.
        val refused = model.core.signedInUser(host)
        ui.login = Login(host, row.name, waiting.count { it.id != row.id && sameSite(host, it.needsLogin!!) }, refused)
    }
    val login = ui.login ?: return
    androidx.compose.runtime.key(login) { LoginBox(login, { ui.login = null }) { user, password ->
        ui.login = null
        // Every download Sign in restarts: the core starts those waiting on any host of the login's site.
        val tried = rows.filter { r -> r.needsLogin?.let { sameSite(login.host, it) } == true }.map { it.id }.toSet()
        model.scope.launch(Dispatchers.IO) {
            // signIn restarts them, which clears their login mark at once: a refusal from here on is a new failure,
            // asked for again even if it comes before the list shows them running. refresh() returns once the list
            // after the restart is shown, so the box never looks at the one from before it.
            model.core.signIn(login.host, user, password)
            model.refresh()
            withContext(Dispatchers.Main) { ui.loginAsks.signedIn(tried) }
        }
    } }
}

@Composable
private fun LoginBox(login: Login, onCancel: () -> Unit, signIn: (String, String) -> Unit) {
    var user by remember { mutableStateOf(login.refused.orEmpty()) }
    var password by remember { mutableStateOf("") }
    // Sign in tells the phone's password manager the login was sent (it then offers to save it), Cancel that it wasn't.
    val autofill = androidx.compose.ui.platform.LocalAutofillManager.current
    TopAlertDialog(
        onDismissRequest = { autofill?.cancel(); onCancel() },
        text = {
            Column {
                // The heading and its text scroll together, with a scroll bar, above fields that stay in view: at the
                // largest text in Spanish on a narrow phone they don't fit (Designer round 2).
                val scroll = rememberScrollState()
                Column(Modifier.weight(1f, fill = false).testTag("login-text").scrollBar(scroll).verticalScroll(scroll).padding(end = 12.dp)) {
                    Text(
                        t("login.heading", "host" to login.host),
                        Modifier.padding(bottom = 16.dp).semantics { heading() },
                        color = MaterialTheme.colorScheme.onSurface,
                        style = MaterialTheme.typography.headlineSmall.copy(fontWeight = FontWeight.Bold),
                    )
                    val body = if (login.more == 0) t("login.body", "name" to login.name)
                        else t("login.bodyMore", "name" to login.name, "more" to login.more)
                    Text(body, Modifier.padding(bottom = 8.dp))
                }
                // Refused: the fields show it, in the error colour, as Material shows a failed sign-in.
                val refused = login.refused != null
                UserNameField(user, { user = it }, isError = refused)
                PasswordField(password, { password = it }, t("browse.prompt.password"), Modifier.padding(top = 8.dp),
                    error = if (refused) t("login.again") else null)
            }
        },
        // Cancel · Sign in, Cancel on the left (safe defaults).
        dismissButton = { TextButton(onClick = { autofill?.cancel(); onCancel() }) { Text(t("common.cancel")) } },
        confirmButton = { Button(onClick = { autofill?.commit(); signIn(user.trim(), password) }, enabled = user.isNotBlank()) { Text(t("browse.prompt.signIn")) } },
    )
}
