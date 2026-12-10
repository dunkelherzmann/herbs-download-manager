package com.herbertcisneros.herbsdownloadmanager

import com.herbertcisneros.herbsdownloadmanager.core.ProxyFinder

/**
 * The phone's proxy for the core (Part III §9.2): the one Android gives the app's network, a Wi-Fi network's fixed
 * proxy (with its exceptions) or its PAC address, or a VPN's. Android's own ProxySelector answers each address: it is
 * the one its browsers use, a PAC script runs in Android's PAC service, and it follows the network as it changes.
 */
object PhoneProxy : ProxyFinder {
    override fun proxyFor(url: String): String? {
        val uri = runCatching { java.net.URI(url) }.getOrNull() ?: return null
        val proxy = runCatching { java.net.ProxySelector.getDefault()?.select(uri) }.getOrNull()?.firstOrNull() ?: return null
        return proxyUrl(proxy)
    }

    /** A proxy as the core takes it: "http://host:port", "socks5://host:port", or null to connect directly. */
    fun proxyUrl(proxy: java.net.Proxy): String? {
        val at = proxy.address() as? java.net.InetSocketAddress ?: return null
        val host = at.hostString.let { if (':' in it) "[$it]" else it }
        return when (proxy.type()) {
            java.net.Proxy.Type.HTTP -> "http://$host:${at.port}"
            java.net.Proxy.Type.SOCKS -> "socks5://$host:${at.port}"
            else -> null
        }
    }
}
