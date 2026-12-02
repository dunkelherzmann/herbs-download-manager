package com.herbertcisneros.herbsdownloadmanager.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier

/** The in-app browser (GeckoView with uBlock Origin) comes with android/browse. */
@Composable
fun BrowseScreen(ui: Ui) {
    var menu by remember { mutableStateOf(false) }
    Scaffold(topBar = { Header("Browse", onBack = { ui.back() }, onMenu = { menu = true }) { MainMenu(ui, menu) { menu = false } } }) { pad ->
        Box(Modifier.padding(pad).fillMaxSize(), contentAlignment = Alignment.Center) { Text("The browser isn't built yet.") }
    }
}
