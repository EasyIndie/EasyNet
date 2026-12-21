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
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView

/**
 * Embedded Cloudflare OAuth browser. PKCE, state validation and token exchange
 * live in the shared Rust bridge; this activity only shows the login page and
 * returns the loopback callback URL.
 */
class CloudflareOAuthActivity : Activity() {
    private lateinit var webView: WebView
    private lateinit var backButton: TextView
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
            settings.setUseWideViewPort(true)
            settings.setLoadWithOverviewMode(true)
            settings.textZoom = 100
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
                    updateNavigation()
                }

                override fun onPageFinished(view: WebView, url: String) {
                    super.onPageFinished(view, url)
                    progress.visibility = View.GONE
                    evaluateUrl(view.url)
                    updateNavigation()
                }

                override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) {
                    super.doUpdateVisitedHistory(view, url, isReload)
                    if (url != null) evaluateUrl(url)
                    updateNavigation()
                }
            }
            webChromeClient = WebChromeClient()
        }
        val density = resources.displayMetrics.density
        fun dp(value: Int): Int = (value * density).toInt()
        val toolbar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Color.WHITE)
            setPadding(dp(8), 0, dp(8), 0)
        }
        backButton = TextView(this).apply {
            text = "取消"
            textSize = 16f
            gravity = Gravity.CENTER
            setTextColor(Color.rgb(0, 102, 204))
            setPadding(dp(12), dp(10), dp(12), dp(10))
            setOnClickListener {
                if (webView.canGoBack()) webView.goBack() else finishError("已取消 Cloudflare 登录")
            }
        }
        val title = TextView(this).apply {
            text = "Cloudflare 登录"
            textSize = 16f
            gravity = Gravity.CENTER
            setTextColor(Color.rgb(30, 41, 59))
        }
        val refresh = TextView(this).apply {
            text = "刷新"
            textSize = 16f
            gravity = Gravity.CENTER
            setTextColor(Color.rgb(0, 102, 204))
            setPadding(dp(12), dp(10), dp(12), dp(10))
            setOnClickListener { webView.reload() }
        }
        toolbar.addView(backButton, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, dp(52)))
        toolbar.addView(title, LinearLayout.LayoutParams(0, dp(52), 1f).apply { gravity = Gravity.CENTER })
        toolbar.addView(refresh, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, dp(52)))
        // PICO's 2D panel reports a tablet/desktop CSS width (~1280dp), which
        // makes Cloudflare's responsive login page render as a tiny desktop
        // column in the corner. Lay the WebView out at a phone-width CSS
        // viewport and scale it up to fill the panel so the mobile layout fills
        // the screen and remains readable on PICO.
        val metrics = resources.displayMetrics
        val panelWidthPx = metrics.widthPixels
        val panelHeightPx = (metrics.heightPixels - dp(52)).coerceAtLeast(1)
        val targetWidthPx = 600f * metrics.density
        val webScale = if (panelWidthPx > targetWidthPx) {
            panelWidthPx.toFloat() / targetWidthPx
        } else {
            1f
        }
        val webWidthPx = (panelWidthPx / webScale).toInt().coerceAtLeast(1)
        val webHeightPx = (panelHeightPx / webScale).toInt().coerceAtLeast(1)
        val container = FrameLayout(this).apply {
            clipChildren = false
        }
        container.addView(
            webView,
            FrameLayout.LayoutParams(webWidthPx, webHeightPx),
        )
        webView.pivotX = 0f
        webView.pivotY = 0f
        webView.scaleX = webScale
        webView.scaleY = webScale
        container.addView(
            progress,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.CENTER,
            ),
        )
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.WHITE)
        }
        root.addView(toolbar, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(52)))
        root.addView(container, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        updateNavigation()
        webView.loadUrl(authUrl)
    }

    private fun updateNavigation() {
        if (!::webView.isInitialized || !::backButton.isInitialized) return
        backButton.text = if (webView.canGoBack()) "← 返回" else "取消"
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
