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
import com.herbertcisneros.herbsdownloadmanager.isFinished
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
import com.herbertcisneros.herbsdownloadmanager.core.PasswordAsk
import com.herbertcisneros.herbsdownloadmanager.tn

/**
 * An archive that needs a password to unpack (SPECIFICATION.md Part I §20; mockups mdm-features P11 and gd3-features
 * P3): asked over any screen, one at a time, oldest first, near the top so the keyboard leaves it in sight. After an
 * automatic unpack it's Skip · Unpack; after Unpack from the archive's menu, Cancel · Unpack and only the first line,
 * since nothing is being skipped. A wrong one turns the field red, "Wrong password: 2 tries left".
 */
@Composable
fun ArchivePassword(ui: Ui) {
    val asks by ui.model.passwordAsks.collectAsState()
    // Cancel belongs to the Unpack asked by hand: once that download is no longer finished (started again or
    // removed), its next automatic ask says Skip again. Not on the ask going: a wrong password drops it before it
    // is asked again.
    val rows by ui.model.rows.collectAsState()
    androidx.compose.runtime.LaunchedEffect(rows) {
        ui.unpackedByHand.removeAll { id -> rows.none { it.id == id && it.status.isFinished } }
    }
    // What was typed stays through a wrong try (the box comes back with it, to correct), kept here since the ask
    // goes while the password is tried, and through a change of font size or turning the phone; another archive's
    // ask starts empty.
    var typed by androidx.compose.runtime.saveable.rememberSaveable(
        saver = androidx.compose.runtime.saveable.listSaver(
            save = { listOf(it.value.first.toLong(), it.value.second) },
            restore = { mutableStateOf((it[0] as Long).toULong() to it[1] as String) },
        ),
    ) { mutableStateOf(0uL to "") }
    // Once the archive is unpacked, its password is forgotten (a wrong try never gets this far: no folder yet).
    LaunchedEffect(rows, asks) {
        val id = typed.first
        if (id != 0uL && asks.none { it.id == id } && rows.any { it.id == id && it.unpacked != null && it.unpackPercent == null && !it.unpackFailed })
            typed = 0uL to ""
    }
    // An archive's password isn't a login: no password manager is asked to save it.
    val autofill = androidx.compose.ui.platform.LocalAutofillManager.current
    val ask = asks.firstOrNull() ?: return
    val password = if (typed.first == ask.id) typed.second else ""
    val byHand = ask.id in ui.unpackedByHand
    androidx.compose.runtime.key(ask.id, ask.triesLeft) {
        PasswordBox(ask, byHand, password, { typed = ask.id to it }, onLeave = {
            autofill?.cancel()
            typed = 0uL to ""
            ui.unpackedByHand.remove(ask.id)
            ui.model.answerPassword(ask.id, null)
        }) { password -> autofill?.cancel(); ui.model.answerPassword(ask.id, password) }
    }
}

@Composable
private fun PasswordBox(ask: PasswordAsk, byHand: Boolean, password: String, onPassword: (String) -> Unit, onLeave: () -> Unit, unpack: (String) -> Unit) {
    TopAlertDialog(
        onDismissRequest = onLeave,
        modifier = Modifier.testTag("archive-password"),
        text = {
            Column {
                val scroll = rememberScrollState()
                Column(Modifier.weight(1f, fill = false).scrollBar(scroll).verticalScroll(scroll).padding(end = 12.dp)) {
                    Text(
                        t("unpack.needsPassword", "name" to ask.name),
                        Modifier.padding(bottom = 16.dp).semantics { heading() },
                        color = MaterialTheme.colorScheme.onSurface,
                        style = MaterialTheme.typography.headlineSmall.copy(fontWeight = FontWeight.Bold),
                    )
                    Text(t(if (byHand) "unpackUi.passwordBodyAsked" else "unpackUi.passwordBody"), Modifier.padding(bottom = 8.dp))
                }
                PasswordField(password, onPassword, t("unpackUi.password"), Modifier.testTag("archive-password-field"),
                    error = if (ask.wrong) tn("unpackUi.wrong", ask.triesLeft.toLong()) else null, login = false)
            }
        },
        // Skip (or Cancel) on the left, Unpack the default.
        dismissButton = { TextButton(onClick = onLeave) { Text(if (byHand) t("common.cancel") else t("unpackUi.skip")) } },
        confirmButton = { Button(onClick = { unpack(password) }, enabled = password.isNotEmpty()) { Text(t("unpackUi.unpack")) } },
    )
}
