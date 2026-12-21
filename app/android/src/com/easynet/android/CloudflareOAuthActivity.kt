package com.easynet.android

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebSettings
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.ProgressBar

/**
 * Embedded Cloudflare OAuth browser. PKCE, state validation and token exchange
 * live in the shared Rust bridge; this activity only shows the login page and
 * returns the loopback callback URL.
 */
class CloudflareOAuthActivity : Activity() {
    private lateinit var webView: WebView
    private lateinit var authUrl: String
    private lateinit var redirectUri: String
    private var recoveryAttempts = 0
    private var recoveryInFlight = false
    private var finished = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        authUrl = intent.getStringExtra(EXTRA_AUTH_URL).orEmpty()
        redirectUri = intent.getStringExtra(EXTRA_REDIRECT_URI).orEmpty()
        if (authUrl.isEmpty() || redirectUri.isEmpty()) {
            finishError("无法生成 Cloudflare 登录地址")
            return
        }
        clearBrowserData(applicationContext)
        val progress = ProgressBar(this)
        webView = WebView(this).apply {
            setBackgroundColor(Color.WHITE)
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.javaScriptCanOpenWindowsAutomatically = true
            settings.setSupportMultipleWindows(false)
            CookieManager.getInstance().setAcceptCookie(true)
            CookieManager.getInstance().setAcceptThirdPartyCookies(this, true)
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: android.webkit.WebResourceRequest): Boolean =
                    handleNavigation(request.url)

                @Deprecated("Deprecated in Java")
                override fun shouldOverrideUrlLoading(view: WebView, url: String): Boolean =
                    handleNavigation(Uri.parse(url))

                override fun onPageStarted(view: WebView, url: String, favicon: android.graphics.Bitmap?) {
                    super.onPageStarted(view, url, favicon)
                    progress.visibility = View.VISIBLE
                }

                override fun onPageFinished(view: WebView, url: String) {
                    super.onPageFinished(view, url)
                    progress.visibility = View.GONE
                    evaluateUrl(view.url)
                }

                override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) {
                    super.doUpdateVisitedHistory(view, url, isReload)
                    if (url != null) evaluateUrl(url)
                }
            }
            webChromeClient = WebChromeClient()
        }
        val container = FrameLayout(this)
        container.addView(
            webView,
            FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT),
        )
        container.addView(
            progress,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.CENTER,
            ),
        )
        setContentView(container)
        webView.loadUrl(authUrl)
    }

    private fun handleNavigation(uri: Uri): Boolean {
        val redirect = Uri.parse(redirectUri)
        if (CloudflareOAuthPolicy.isCallbackUrl(uri, redirect)) {
            finishSuccess(uri.toString())
            return true
        }
        if (!CloudflareOAuthPolicy.isAllowedPage(uri)) {
            finishError("Cloudflare 登录页尝试使用不安全的协议（${uri.scheme ?: "未知"}）")
            return true
        }
        evaluateUrl(uri.toString())
        return false
    }

    private fun evaluateUrl(url: String?) {
        if (finished || url.isNullOrEmpty()) return
        val uri = runCatching { Uri.parse(url) }.getOrNull() ?: return
        val redirect = Uri.parse(redirectUri)
        if (CloudflareOAuthPolicy.isCallbackUrl(uri, redirect)) return
        if (uri.host?.lowercase() != "dash.cloudflare.com" || !CloudflareOAuthPolicy.isDashboardLanding(uri)) {
            recoveryInFlight = false
            return
        }
        if (recoveryInFlight) return
        if (recoveryAttempts >= MAX_RECOVERY_ATTEMPTS) {
            recoveryInFlight = true
            finishError("Cloudflare 登录后未返回授权页面，请重试或改用 API Token")
            return
        }
        recoveryInFlight = true
        recoveryAttempts += 1
        webView.loadUrl(authUrl)
    }

    private fun finishSuccess(callbackUrl: String) {
        if (finished) return
        finished = true
        setResult(RESULT_OK, Intent().putExtra(EXTRA_CALLBACK_URL, callbackUrl))
        finish()
    }

    private fun finishError(message: String) {
        if (finished) return
        finished = true
        setResult(RESULT_CANCELED, Intent().putExtra(EXTRA_ERROR, message))
        finish()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        finishError("已取消 Cloudflare 登录")
    }

    override fun onDestroy() {
        if (::webView.isInitialized) {
            runCatching { webView.stopLoading() }
            runCatching { webView.destroy() }
        }
        clearBrowserData(applicationContext)
        super.onDestroy()
    }

    companion object {
        const val EXTRA_AUTH_URL = "auth_url"
        const val EXTRA_REDIRECT_URI = "redirect_uri"
        const val EXTRA_CALLBACK_URL = "callback_url"
        const val EXTRA_ERROR = "error"
        private const val MAX_RECOVERY_ATTEMPTS = 2

        fun clearBrowserData(context: Context) {
            runCatching {
                val cookies = CookieManager.getInstance()
                cookies.removeAllCookies(null)
                cookies.flush()
                WebStorage.getInstance().deleteAllData()
            }
        }
    }
}
