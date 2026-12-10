package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Secure DNS in Settings ▸ Network (S24, Part I §9.3) and the phone's proxy (Part III §9.2). */
class SecureDnsTest : Base() {
    private fun openSecureDns() {
        rule.onNodeWithContentDescription("Main menu").performClick()
        rule.onNodeWithText("Settings").performClick()
        rule.onNodeWithText("Secure DNS").performScrollTo().performClick()
        rule.waitForIdle()
    }

    @Test fun secureDnsIsOffAtFirstChosenFromItsDialogAndCustomIsCheckedFirst() {
        assertEquals("off", model.settings.value.secureDns)
        openSecureDns()
        waitFor("Private DNS") // Off's line says what Android's own setting already does
        rule.onNodeWithText("Quad9 (9.9.9.9)").performClick()
        waitUntil { model.settings.value.secureDns == "quad9" }
        rule.onNodeWithText("Quad9 (9.9.9.9)").assertExists("the row shows the provider chosen")

        // Custom…: an address that can't be reached says so under the field, and Secure DNS is Off.
        rule.onNodeWithText("Secure DNS").performClick()
        rule.onNodeWithText("Custom…").performClick()
        waitFor("Custom secure DNS")
        rule.onNode(hasSetTextAction()).performTextInput("http://127.0.0.1:1/dns-query")
        rule.onNodeWithText("OK").performClick()
        waitFor("Couldn't reach 127.0.0.1: it stays Off")
        assertEquals("off", model.settings.value.secureDns)
    }

    @Test fun theCoreAsksAndroidForThePhonesProxy() {
        // A stand-in proxy that answers any request itself and keeps the request lines it got.
        val server = java.net.ServerSocket(0, 50, java.net.InetAddress.getByName("127.0.0.1"))
        val seen = java.util.Collections.synchronizedList(mutableListOf<String>())
        Thread {
            while (!server.isClosed) {
                val socket = runCatching { server.accept() }.getOrNull() ?: break
                Thread {
                    socket.use { s ->
                        val head = s.getInputStream().bufferedReader().readLine().orEmpty()
                        seen += head
                        s.getOutputStream().write(
                            ("HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Type: application/pdf\r\nConnection: close\r\n\r\nhello").toByteArray()
                        )
                    }
                }.start()
            }
        }.start()
        val keys = listOf("http.proxyHost", "http.proxyPort", "http.nonProxyHosts")
        val before = keys.associateWith { System.getProperty(it) }
        try {
            // As Android sets them for a Wi-Fi network's proxy, or a PAC script's local proxy.
            System.setProperty("http.proxyHost", "127.0.0.1")
            System.setProperty("http.proxyPort", "${server.localPort}")
            System.setProperty("http.nonProxyHosts", "direct.example.test")
            assertEquals("http://127.0.0.1:${server.localPort}", PhoneProxy.proxyFor("http://files.example.test/report.pdf"))
            assertNull("an exception goes directly", PhoneProxy.proxyFor("http://direct.example.test/x"))
            val info = model.core.probe("http://files.example.test/report.pdf")
            assertEquals("report.pdf", info.name)
            assertTrue("asked through the proxy: $seen", seen.any { it.contains("http://files.example.test/report.pdf") })
            System.clearProperty("http.proxyHost")
            assertNull("no proxy: direct", PhoneProxy.proxyFor("http://files.example.test/report.pdf"))
        } finally {
            for ((k, v) in before) if (v == null) System.clearProperty(k) else System.setProperty(k, v)
            server.close()
        }
    }
}
