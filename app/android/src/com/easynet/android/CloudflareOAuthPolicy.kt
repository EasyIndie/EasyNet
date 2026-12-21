package com.easynet.android

import android.net.Uri

/** Shared navigation rules for the embedded Cloudflare OAuth WebView. */
object CloudflareOAuthPolicy {
    fun isAllowedPage(uri: Uri): Boolean {
        val scheme = uri.scheme?.lowercase() ?: return false
        if (scheme == "about") return true
        return scheme == "https"
    }

    fun isCallbackUrl(uri: Uri, redirectUri: Uri): Boolean =
        uri.scheme?.lowercase() == redirectUri.scheme?.lowercase() &&
            uri.host?.lowercase() == redirectUri.host?.lowercase() &&
            uri.port == redirectUri.port &&
            uri.path == redirectUri.path

    fun isDashboardLanding(uri: Uri): Boolean {
        val path = uri.path ?: return true
        if (path.isEmpty() || path == "/" || path == "/home") return true
        val first = path.trim('/').substringBefore('/')
        return first.length == 32 && first.all { it in "0123456789abcdefABCDEF" }
    }
}
