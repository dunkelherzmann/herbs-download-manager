package com.herbertcisneros.herbsdownloadmanager

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.herbertcisneros.herbsdownloadmanager.ui.HdmTheme
import com.herbertcisneros.herbsdownloadmanager.ui.MainScreen

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { HdmTheme { MainScreen() } }
    }
}
