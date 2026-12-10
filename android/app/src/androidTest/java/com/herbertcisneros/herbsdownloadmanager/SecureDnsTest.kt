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
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File

/** Secure DNS in Settings ▸ Network (S24, Part I §9.3) and the phone's proxy (Part III §9.2). */
class SecureDnsTest : Base() {
    private val LONG = "https://dns.example.invalid/dns-query/0f3a9c1e7b5d42a8b6c0e19f7d3a5b2c"

    /** With `shots` (light or dark) and `shotsDir`, as shots.sh passes them, the dialogs are pictured for the design check. */
    private val shotsMode = InstrumentationRegistry.getArguments().getString("shots")
    private fun shell(command: String) = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command).close()
    @org.junit.Before fun shotsMode() {
        if (shotsMode == null) return
        shell("cmd uimode night ${if (shotsMode == "dark") "yes" else "no"}")
        Thread.sleep(1500)
    }
    @org.junit.After fun lightAgain() {
        if (shotsMode != null) shell("cmd uimode night no")
    }
    private fun picture(name: String) {
        if (shotsMode == null) return
        rule.waitForIdle()
        Thread.sleep(700)
        val dir = File(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS),
            InstrumentationRegistry.getArguments().getString("shotsDir") ?: "hdm-shots").apply { mkdirs() }
        File(dir, "$name-$shotsMode.png").outputStream().use {
            InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot().compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it)
        }
    }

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
        picture("secure-dns")
        rule.onNodeWithText("Quad9 (9.9.9.9)").performClick()
        waitUntil { model.settings.value.secureDns == "quad9" }
        rule.onNodeWithText("Quad9 (9.9.9.9)").assertExists("the row shows the provider chosen")
        picture("settings-network-secure-dns")

        // Custom…: an address that can't be reached says so under the field, and Secure DNS is Off.
        rule.onNodeWithText("Secure DNS").performClick()
        rule.onNodeWithText("Custom…").performClick()
        waitFor("Custom secure DNS")
        // A long address, as a provider's with a profile id is: it wraps in the field, the message under it.
        rule.onNode(hasSetTextAction()).performTextInput(LONG)
        rule.onNodeWithText("OK").performClick()
        waitFor("Couldn't reach dns.example.invalid: it stays Off")
        picture("secure-dns-custom-failed")
        assertEquals("off", model.settings.value.secureDns)
        if (shotsMode != null) {
            rule.onNodeWithText("Cancel").performClick()
            fontScale(1.3f) {
                rule.onNodeWithText("Secure DNS").performScrollTo().performClick()
                waitFor("Private DNS")
                picture("secure-dns-large")
                rule.onNodeWithText("Custom…").performClick()
                waitFor("Custom secure DNS")
                rule.onNode(hasSetTextAction()).performTextInput(LONG)
                rule.onNodeWithText("OK").performClick()
                waitFor("Couldn't reach dns.example.invalid: it stays Off")
                picture("secure-dns-custom-failed-large")
                rule.onNodeWithText("Cancel").performClick()
            }
        }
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

    /**
     * Android's own PAC proxy, proved on the emulator: only with `pacUrl` (a PAC script that sends
     * pac-proof.example.test to a watching proxy and the rest directly) and `pacProxy` (that proxy's host:port) given.
     * The emulator's Wi-Fi network gets the script as its Proxy Auto-Config, as a person sets it in Wi-Fi settings,
     * and has its proxy taken off again after. Skipped in ordinary runs.
     */
    @Suppress("DEPRECATION")
    @Test fun aPacScriptChoosesTheProxyPerAddress() {
        val args = InstrumentationRegistry.getArguments()
        val pacUrl = args.getString("pacUrl")
        val proxy = args.getString("pacProxy")
        org.junit.Assume.assumeTrue("no PAC script given for this run", pacUrl != null && proxy != null)
        val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
        val wifi = InstrumentationRegistry.getInstrumentation().targetContext.getSystemService(android.net.wifi.WifiManager::class.java)
        automation.adoptShellPermissionIdentity()
        try {
            val network = wifi.configuredNetworks.first { it.SSID == "\"AndroidWifi\"" }
            try {
                network.httpProxy = android.net.ProxyInfo.buildPacProxy(android.net.Uri.parse(pacUrl))
                assertTrue("the Wi-Fi network took the PAC script", wifi.updateNetwork(network) != -1)
                // As after a person saves it: the network joined again with its new proxy.
                wifi.disconnect()
                wifi.reconnect()
                val connectivity = InstrumentationRegistry.getInstrumentation().targetContext.getSystemService(android.net.ConnectivityManager::class.java)
                val url = "http://pac-proof.example.test/proof.pdf"
                // The system fetches the script, then tells the app.
                val deadline = System.currentTimeMillis() + 60_000
                while (PhoneProxy.proxyFor(url) == null && System.currentTimeMillis() < deadline) Thread.sleep(500)
                val seen = "chosen through ${java.net.ProxySelector.getDefault()}; Android's default proxy ${connectivity.defaultProxy}, " +
                    "the network's ${connectivity.activeNetwork?.let { connectivity.getLinkProperties(it)?.httpProxy }}"
                assertEquals("the script's proxy, $seen", "http://$proxy", PhoneProxy.proxyFor(url))
                assertNull("the script's DIRECT", PhoneProxy.proxyFor("http://direct.example.test/x"))
                val info = model.core.probe(url)
                assertEquals("proof.pdf", info.name)
            } finally {
                network.httpProxy = null
                wifi.updateNetwork(network)
                wifi.disconnect()
                wifi.reconnect()
            }
        } finally {
            automation.dropShellPermissionIdentity()
        }
    }
}
