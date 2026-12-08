package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.herbertcisneros.herbsdownloadmanager.t
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** A server's login asked for: its host, the download that met it, how many more wait for it, the refused user name. */
data class Login(val host: String, val name: String, val more: Int, val refused: String?)

/**
 * A download whose server wants a user name and password (SPECIFICATION.md §9.1, as on the desktop): asked once per
 * failure, over any screen. Signing in starts the downloads waiting for that site again; the login is kept in memory
 * until the app quits, never saved. Its fields are the phone's password manager's to fill (bugs.md 2026-12-08).
 */
@Composable
fun LoginAsk(ui: Ui) {
    val model = ui.model
    val rows by model.rows.collectAsState()
    LaunchedEffect(rows) {
        val waiting = rows.filter { it.needsLogin != null }
        ui.askedLogin.retainAll(waiting.map { it.id }.toSet())
        if (ui.login != null) return@LaunchedEffect
        val row = waiting.firstOrNull { it.id !in ui.askedLogin } ?: return@LaunchedEffect
        ui.askedLogin += row.id
        val host = row.needsLogin!!
        val refused = withContext(Dispatchers.IO) { model.core.signedInUser(host) }
        ui.login = Login(host, row.name, waiting.count { it.id != row.id && it.needsLogin == host }, refused)
    }
    val login = ui.login ?: return
    androidx.compose.runtime.key(login) { LoginBox(login, { ui.login = null }) { user, password ->
        ui.login = null
        val tried = rows.filter { it.needsLogin == login.host }.map { it.id }.toSet()
        model.scope.launch(Dispatchers.IO) {
            // signIn restarts them, which clears their login mark at once: a refusal from here on is a new failure,
            // asked for again even if it comes before the list shows them running.
            model.core.signIn(login.host, user, password)
            withContext(Dispatchers.Main) { ui.askedLogin.removeAll(tried) }
            model.refresh()
        }
    } }
}

@Composable
private fun LoginBox(login: Login, onCancel: () -> Unit, signIn: (String, String) -> Unit) {
    var user by remember { mutableStateOf(login.refused.orEmpty()) }
    var password by remember { mutableStateOf("") }
    TopAlertDialog(
        onDismissRequest = onCancel,
        title = { Text(t("login.heading", "host" to login.host)) },
        text = {
            Column {
                val body = when {
                    login.refused != null -> t("login.again")
                    login.more == 0 -> t("login.body", "name" to login.name)
                    else -> t("login.bodyMore", "name" to login.name, "more" to login.more)
                }
                Text(body, Modifier.padding(bottom = 8.dp))
                UserNameField(user, { user = it })
                PasswordField(password, { password = it }, t("browse.prompt.password"), Modifier.padding(top = 8.dp))
            }
        },
        // Cancel · Sign in, Cancel on the left (safe defaults).
        dismissButton = { TextButton(onClick = onCancel) { Text(t("common.cancel")) } },
        confirmButton = { Button(onClick = { signIn(user.trim(), password) }, enabled = user.isNotBlank()) { Text(t("browse.prompt.signIn")) } },
    )
}
