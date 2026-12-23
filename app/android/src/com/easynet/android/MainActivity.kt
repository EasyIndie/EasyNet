package com.easynet.android

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.hardware.Camera
import android.hardware.camera2.CameraManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.ViewGroup
import android.webkit.WebSettings
import android.webkit.WebView
import com.longbridge.nsh.NshHostReply
import com.longbridge.nsh.NshView
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.Executors

class MainActivity : Activity() {
    private lateinit var nsh: NshView
    internal lateinit var controller: AndroidVPNController
    internal val mainHandler = Handler(Looper.getMainLooper())
    internal var activeServer: String? = null
    private var saveRequest: Pair<NshHostReply, String>? = null
    private var qrReply: NshHostReply? = null
    private var oauthReply: NshHostReply? = null
    private val qrCameraAvailable: Boolean by lazy { hasCamera() }
    private val cloudflareOAuthSupport: Pair<Boolean, String> by lazy {
        val major = currentWebViewMajorVersion()
        if (major == 0 || major >= 111) true to "" else false to "android_webview_legacy"
    }
    private val cloudflareOAuthSupported: Boolean get() = cloudflareOAuthSupport.first
    private val cloudflareOAuthReason: String get() = cloudflareOAuthSupport.second

    private fun currentWebViewMajorVersion(): Int {
        val packageVersion = runCatching {
            if (Build.VERSION.SDK_INT >= 26) WebView.getCurrentWebViewPackage()?.versionName else null
        }.getOrNull()
        parseMajorVersion(packageVersion)?.let { return it }
        val userAgent = runCatching { WebSettings.getDefaultUserAgent(applicationContext) }.getOrNull()
        return parseMajorVersion(userAgent) ?: 0
    }

    private fun parseMajorVersion(value: String?): Int? =
        value?.let { Regex("(\\d+)").find(it)?.groupValues?.getOrNull(1)?.toIntOrNull() }
    private var lastVpnPayload: Map<String, Any?>? = null
    private val statusPoll = object : Runnable {
        override fun run() {
            controller.refreshFromService()
            if (!EasyNetVpnService.active && controller.status == VPNTunnelContract.error) {
                activeServer = null
            }
            val payload = vpnPayload()
            if (payload != lastVpnPayload) {
                lastVpnPayload = payload
                nsh.send("vpn.status", payload)
            }
            mainHandler.postDelayed(this, 1000)
        }
    }
    internal val stateDir: String get() = File(filesDir, "state").absolutePath
    private val coreExecutor = Executors.newFixedThreadPool(4) { runnable ->
        Thread(runnable, "EasyNetCore").apply { isDaemon = true }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        controller = AndroidVPNController(this)
        if (EasyNetVpnService.active || EasyNetVpnService.starting) {
            activeServer = prefs().getString(EasyNetVpnService.KEY_LAST_SERVER, null)
        }
        CoreBridge.initialize(applicationContext, stateDir)
        extractScripts()
        nsh = NshView(this).apply {
            setErrorListener { message -> Log.e(TAG, "nsh error: $message") }
            setParams(
                mapOf(
                    "host" to controller.hostName,
                    "mode" to "tun",
                    "state_dir" to stateDir,
                    "source_dir" to filesDir.absolutePath,
                    "cloudflare_oauth" to if (cloudflareOAuthSupported) "1" else "0",
                    "cloudflare_oauth_reason" to cloudflareOAuthReason,
                    "qr_camera" to if (qrCameraAvailable) "1" else "0",
                    "locale" to java.util.Locale.getDefault().toLanguageTag(),
                ),
            )
        }
        registerHandlers()
        setContentView(
            nsh,
            ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )
        if (!nsh.loadAssetBundle("nsh")) {
            Log.e(TAG, "failed to load assets/nsh/bundle.nshc")
        }
        DebugHooks.onCreated(this)
        handleShortcutIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleShortcutIntent(intent)
    }

    private fun prefs() = getSharedPreferences(EasyNetVpnService.PREFS_NAME, MODE_PRIVATE)

    private var cachedApps: List<Map<String, String>>? = null

    private fun installedApps(): List<Map<String, String>> {
        cachedApps?.let { return it }
        val apps = runCatching {
            packageManager.getInstalledApplications(0).mapNotNull { info ->
                if (info.packageName == packageName) return@mapNotNull null
                val system = (info.flags and ApplicationInfo.FLAG_SYSTEM) != 0
                if (system && packageManager.getLaunchIntentForPackage(info.packageName) == null) {
                    return@mapNotNull null
                }
                val label = runCatching { info.loadLabel(packageManager).toString() }.getOrNull()
                    ?.trim()
                    ?.takeIf { it.isNotEmpty() }
                    ?: info.packageName
                mapOf("id" to info.packageName, "label" to label)
            }.sortedBy { it["label"]?.lowercase() ?: "" }
        }.getOrDefault(emptyList())
        cachedApps = apps
        return apps
    }

    private fun devicePayload(): Map<String, Any?> {
        val prefs = prefs()
        val mode = prefs.getString(EasyNetVpnService.KEY_APP_SPLIT_MODE, "off") ?: "off"
        val packages = prefs.getStringSet(EasyNetVpnService.KEY_APP_SPLIT_PACKAGES, emptySet())
            ?.toList()
            ?.sorted()
            ?: emptyList()
        return mapOf(
            "platform" to "android",
            "app_split" to mapOf(
                "supported" to true,
                "mode" to mode,
                "packages" to packages,
                "apps" to installedApps(),
            ),
            "on_demand" to mapOf(
                "supported" to false,
                "enabled" to false,
                "reason" to "android_no_system_on_demand",
            ),
            "shortcuts" to mapOf(
                "supported" to true,
                "mode" to "tile",
            ),
            "proxy" to mapOf(
                "supported" to false,
                "mode" to "cli",
                "hint" to "desktop_cli_only",
            ),
        )
    }

    private fun extractScripts() {
        val target = File(filesDir, "server")
        val marker = File(filesDir, ".server_assets.sha256")
        val digest = try {
            serverAssetsFingerprint()
        } catch (_: Throwable) {
            ""
        }
        val same = digest.isNotEmpty() &&
            marker.isFile &&
            runCatching { marker.readText().trim() == digest }.getOrDefault(false) &&
            File(target, "deploy.sh").isFile
        if (same) return
        target.deleteRecursively()
        copyAssetDir("server", target)
        if (digest.isNotEmpty()) {
            runCatching { marker.writeText("$digest\n") }
        }
        Log.i(TAG, "bundled server scripts refreshed (${digest.take(12)})")
    }

    private fun serverAssetsFingerprint(): String {
        val digest = MessageDigest.getInstance("SHA-256")
        fun walk(path: String) {
            val children = assets.list(path).orEmpty().sorted()
            if (children.isEmpty()) {
                digest.update(path.toByteArray(Charsets.UTF_8))
                assets.open(path).use { input ->
                    val buffer = ByteArray(16384)
                    while (true) {
                        val read = input.read(buffer)
                        if (read < 0) break
                        digest.update(buffer, 0, read)
                    }
                }
            } else {
                for (child in children) walk("$path/$child")
            }
        }
        walk("server")
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    private fun copyAssetDir(assetPath: String, target: File) {
        val children = assets.list(assetPath) ?: return
        if (children.isEmpty()) {
            target.parentFile?.mkdirs()
            assets.open(assetPath).use { input ->
                target.outputStream().use { output -> input.copyTo(output) }
            }
            val executable = target.name.endsWith(".sh") ||
                target.name == "easynet" || target.name == "install.sh" || target.name == "uninstall.sh"
            target.setExecutable(executable, false)
            return
        }
        target.mkdirs()
        for (child in children) {
            copyAssetDir("$assetPath/$child", File(target, child))
        }
    }

    private fun vpnPayload(): Map<String, Any?> =
        mapOf(
            "status" to controller.status,
            "mode" to "tun",
            "detail" to controller.detail,
            "server" to activeServer,
            "host" to controller.hostName,
        )

    private fun mapResult(result: JSONObject): MutableMap<String, Any?> {
        @Suppress("UNCHECKED_CAST")
        val map = CoreBridge.fromJson(result) as? MutableMap<String, Any?> ?: mutableMapOf()
        if (map.containsKey("servers")) {
            map["vpn"] = vpnPayload()
        }
        return map
    }

    private fun resolveError(reply: NshHostReply, error: Throwable) {
        Log.e(TAG, "bridge error: ${error.message}")
        mainHandler.post { reply.reject(error.message ?: error.toString()) }
    }

    private fun handleCore(method: String, data: Any?, reply: NshHostReply, deployLog: Boolean = false) {
        val args = data as? Map<*, *> ?: emptyMap<String, Any?>()
        coreExecutor.execute {
            try {
                if (deployLog || method == "deploy.start" || method == "deploy.quick") {
                    val id = args["id"]?.toString() ?: ""
                    val batcher = DeployLogBatcher(id)
                    val result = CoreBridge.callWithEvents(method, args, stateDir) { chunk ->
                        batcher.append(chunk)
                    }
                    batcher.flush()
                    mainHandler.post { reply.resolve(mapResult(result)) }
                    return@execute
                }
                val result = CoreBridge.call(method, args, stateDir)
                val mapped = mapResult(result)
                if (method == "dns.logout") {
                    mainHandler.post { CloudflareOAuthActivity.clearBrowserData(applicationContext) }
                }
                mainHandler.post { reply.resolve(mapped) }
            } catch (error: Throwable) {
                resolveError(reply, error)
            }
        }
    }

    private inner class DeployLogBatcher(private val serverId: String) {
        private val lock = Any()
        private val pending = StringBuilder()
        private var scheduled = false

        fun append(text: String) {
            if (text.isEmpty()) return
            val immediate = synchronized(lock) {
                pending.append(text)
                if (pending.length >= 32000) {
                    val chunk = takeLocked()
                    scheduled = false
                    chunk
                } else {
                    if (!scheduled) {
                        scheduled = true
                        mainHandler.postDelayed({ drain() }, 60)
                    }
                    ""
                }
            }
            if (immediate.isNotEmpty()) send(immediate)
        }

        private fun drain() {
            val chunk = synchronized(lock) {
                scheduled = false
                takeLocked()
            }
            if (chunk.isNotEmpty()) send(chunk)
        }

        fun flush() = drain()

        private fun takeLocked(): String {
            val chunk = pending.toString()
            pending.setLength(0)
            return chunk
        }

        private fun send(chunk: String) {
            mainHandler.post {
                nsh.send("deploy.log", mapOf("server" to serverId, "text" to chunk))
            }
        }
    }

    private fun cancelPendingOAuth() {
        coreExecutor.execute {
            runCatching { CoreBridge.call("dns.oauth_cancel", emptyMap<String, Any>(), stateDir) }
        }
    }

    private fun connectVpn(data: Any?, reply: NshHostReply) {
        val args = data as? Map<*, *> ?: emptyMap<String, Any?>()
        val id = args["id"]?.toString()
        if (id.isNullOrEmpty()) {
            reply.reject("missing server id")
            return
        }
        startVpnForId(id, reply)
    }

    private fun startVpnForId(id: String, reply: NshHostReply?) {
        coreExecutor.execute {
            try {
                val result = CoreBridge.call("vpn.prepare", mapOf("id" to id), stateDir)
                val config = result.getString("config")
                val ruleSets = result.optJSONObject("rule_sets")?.toString() ?: "{}"
                mainHandler.post {
                    openFileOutput("vpn-config.json", MODE_PRIVATE).use { output ->
                        output.write(config.toByteArray(Charsets.UTF_8))
                    }
                    openFileOutput("vpn-rules.json", MODE_PRIVATE).use { output ->
                        output.write(ruleSets.toByteArray(Charsets.UTF_8))
                    }
                    prefs().edit().putString(EasyNetVpnService.KEY_LAST_SERVER, id).apply()
                    activeServer = id
                    controller.start()
                    scheduleRefresh(8)
                    reply?.resolve(vpnPayload())
                }
            } catch (error: Throwable) {
                if (reply != null) {
                    resolveError(reply, error)
                } else {
                    Log.e(TAG, "shortcut VPN start failed: ${error.message}")
                }
            }
        }
    }

    private fun stopVpn() {
        mainHandler.post {
            controller.stop()
            activeServer = null
            scheduleRefresh(3)
        }
    }

    private fun handleShortcutIntent(intent: Intent?) {
        when (intent?.action) {
            EasyNetVpnService.ACTION_CONNECT -> {
                val id = prefs().getString(EasyNetVpnService.KEY_LAST_SERVER, "").orEmpty()
                if (id.isNotEmpty()) startVpnForId(id, null)
            }
            EasyNetVpnService.ACTION_DISCONNECT -> stopVpn()
            EasyNetVpnService.ACTION_TOGGLE -> {
                if (EasyNetVpnService.active || EasyNetVpnService.starting) {
                    stopVpn()
                } else {
                    val id = prefs().getString(EasyNetVpnService.KEY_LAST_SERVER, "").orEmpty()
                    if (id.isNotEmpty()) startVpnForId(id, null)
                }
            }
        }
        intent?.action = null
    }

    private fun hasCamera(): Boolean {
        return try {
            if (Camera.getNumberOfCameras() > 0) return true
            val manager = getSystemService(Context.CAMERA_SERVICE) as? CameraManager
            manager?.cameraIdList?.isNotEmpty() == true
        } catch (_: Throwable) {
            false
        }
    }

    private fun openQrImagePicker() {
        try {
            startActivityForResult(
                Intent(this, QrImagePickerActivity::class.java),
                QR_IMAGE_REQUEST,
            )
        } catch (error: Throwable) {
            qrReply?.reject("无法打开图片选择器：${error.message ?: error.toString()}；请改用订阅链接导入")
            qrReply = null
        }
    }

    private fun readUriBytes(uri: Uri): ByteArray {
        val stream = if (uri.scheme == "file") {
            uri.path?.let { File(it).inputStream() }
        } else {
            contentResolver.openInputStream(uri)
        } ?: throw IllegalStateException("无法读取所选图片")
        stream.use { input ->
            val output = java.io.ByteArrayOutputStream()
            val buffer = ByteArray(8192)
            var total = 0
            while (true) {
                val read = input.read(buffer)
                if (read <= 0) break
                total += read
                if (total > 20 * 1024 * 1024) throw IllegalArgumentException("图片过大（超过 20MB）")
                output.write(buffer, 0, read)
            }
            return output.toByteArray()
        }
    }

    private fun scheduleRefresh(rounds: Int = 3) {
        if (rounds <= 0) return
        mainHandler.postDelayed({
            controller.refreshFromService()
            if (!EasyNetVpnService.active && controller.status == VPNTunnelContract.disconnected) {
                activeServer = null
            }
            nsh.send("vpn.status", vpnPayload())
            scheduleRefresh(rounds - 1)
        }, 1000)
    }

    private fun registerHandlers() {
        for (method in listOf(
            "servers.list", "server.add", "server.remove", "server.probe",
            "server.trust", "server.check", "server.status", "server.traffic", "server.restart", "server.upgrade", "server.logs", "server.verify", "profile.fetch",
            "routing.set", "routing.status", "routing.enable", "routing.set_rules", "routing.set_dns",
            "subscription.server_links",
            "profiles.list", "profiles.import", "profiles.refresh",
            "profiles.select_node", "profiles.test_latency", "profiles.delete", "profiles.export",
            "ssh.status", "ssh.import_key", "ssh.remove_key",
            "ssh.generate_key", "deploy.quick",
            "cloud.status", "cloud.accounts", "cloud.auth", "cloud.plans", "cloud.regions",
            "cloud.os", "cloud.instances", "cloud.managed", "cloud.create",
            "cloud.destroy", "cloud.logout", "cloud.traffic", "backup.export", "backup.import", "profile.hysteria",
            "backup.readiness", "backup.list", "backup.create", "backup.restore",
            "dns.status", "dns.auth", "dns.records", "dns.set", "dns.logout",
            "billing.fetch",
        )) {
            nsh.handle(method) { data, reply -> handleCore(method, data, reply) }
        }
        nsh.handle("deploy.start") { data, reply -> handleCore("deploy.start", data, reply, deployLog = true) }
        nsh.handle("qr.scan") { _, reply ->
            if (qrReply != null) {
                reply.reject("扫描已在进行中")
                return@handle
            }
            qrReply = reply
            mainHandler.post {
                if (!qrCameraAvailable) {
                    Log.i(TAG, "camera unavailable; using QR image picker fallback")
                    openQrImagePicker()
                    return@post
                }
                try {
                    startActivityForResult(
                        Intent(this, QRScannerActivity::class.java),
                        QR_REQUEST,
                    )
                } catch (error: Throwable) {
                    qrReply = null
                    reply.reject("无法打开相机扫描：${error.message ?: error.toString()}")
                }
            }
        }
        nsh.handle("dns.oauth_login") { data, reply ->
            if (oauthReply != null) {
                reply.reject("Cloudflare 登录已在进行中")
                return@handle
            }
            val input = data as? Map<*, *>
            val beginArgs = mutableMapOf<String, Any?>()
            (input?.get("account") as? String)?.takeIf { it.isNotEmpty() }?.let { beginArgs["account"] = it }
            (input?.get("label") as? String)?.takeIf { it.isNotEmpty() }?.let { beginArgs["label"] = it }
            coreExecutor.execute {
                try {
                    val begun = CoreBridge.call("dns.oauth_begin", beginArgs, stateDir)
                    val authUrl = begun.optString("auth_url")
                    val redirectUri = begun.optString("redirect_uri")
                    if (authUrl.isEmpty() || redirectUri.isEmpty()) {
                        cancelPendingOAuth()
                        resolveError(reply, IllegalStateException("无法生成 Cloudflare 登录地址"))
                        return@execute
                    }
                    mainHandler.post {
                        if (oauthReply != null) {
                            reply.reject("Cloudflare 登录已在进行中")
                            return@post
                        }
                        oauthReply = reply
                        try {
                            startActivityForResult(
                                Intent(this, CloudflareOAuthActivity::class.java)
                                    .putExtra(CloudflareOAuthActivity.EXTRA_AUTH_URL, authUrl)
                                    .putExtra(CloudflareOAuthActivity.EXTRA_REDIRECT_URI, redirectUri),
                                OAUTH_REQUEST,
                            )
                        } catch (error: Throwable) {
                            oauthReply = null
                            cancelPendingOAuth()
                            reply.reject("无法打开 Cloudflare 登录页：${error.message ?: error.toString()}")
                        }
                    }
                } catch (error: Throwable) {
                    resolveError(reply, error)
                }
            }
        }
        nsh.handle("file.save") { data, reply ->
            val args = data as? Map<*, *>
            val name = args?.get("name") as? String
            val text = args?.get("text") as? String
            mainHandler.post {
                if (saveRequest != null || name.isNullOrEmpty() || name.contains('/') || text.isNullOrEmpty()) {
                    reply.reject("invalid or pending export")
                    return@post
                }
                saveRequest = reply to text
                try {
                    startActivityForResult(Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "application/octet-stream"
                        putExtra(Intent.EXTRA_TITLE, name)
                    }, 4176)
                } catch (error: Throwable) {
                    saveRequest = null
                    resolveError(reply, error)
                }
            }
        }
        nsh.handle("clipboard.write") { data, reply ->
            val text = (data as? Map<*, *>)?.get("text") as? String
            if (text.isNullOrEmpty()) {
                mainHandler.post { reply.reject("missing text") }
                return@handle
            }
            mainHandler.post {
                val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                clipboard.setPrimaryClip(ClipData.newPlainText("EasyNet", text))
                reply.resolve(mapOf("message" to "copied"))
            }
        }
        nsh.handle("app.info") { _, reply ->
            reply.resolve(
                mapOf(
                    "host" to controller.hostName,
                    "mode" to "tun",
                    "state_dir" to stateDir,
                    "source_dir" to filesDir.absolutePath,
                    "locale" to java.util.Locale.getDefault().toLanguageTag(),
                    "cloudflare_oauth" to if (cloudflareOAuthSupported) "1" else "0",
                    "cloudflare_oauth_reason" to cloudflareOAuthReason,
                    "qr_camera" to if (qrCameraAvailable) "1" else "0",
                    "vpn" to vpnPayload(),
                ),
            )
        }
        nsh.handle("vpn.status") { _, reply ->
            controller.refreshFromService()
            if (!EasyNetVpnService.active && controller.status == VPNTunnelContract.disconnected) {
                activeServer = null
            }
            reply.resolve(vpnPayload())
        }
        nsh.handle("traffic.status") { _, reply ->
            reply.resolve(EasyNetVpnService.trafficSnapshot())
        }
        nsh.handle("vpn.device") { _, reply ->
            reply.resolve(devicePayload())
        }
        nsh.handle("vpn.set_app_split") { data, reply ->
            val args = data as? Map<*, *> ?: emptyMap<String, Any?>()
            val mode = args["mode"]?.toString()?.takeIf { it in setOf("off", "only", "exclude") }
            if (mode == null) {
                reply.reject("invalid app split mode")
                return@handle
            }
            val packages = (args["packages"] as? List<*>)
                ?.mapNotNull { it?.toString() }
                ?.filter { Regex("^[A-Za-z0-9_.]+$").matches(it) }
                ?.distinct()
                ?.take(200)
                ?: emptyList()
            prefs().edit()
                .putString(EasyNetVpnService.KEY_APP_SPLIT_MODE, mode)
                .putStringSet(EasyNetVpnService.KEY_APP_SPLIT_PACKAGES, packages.toSet())
                .apply()
            Log.i(TAG, "app split saved mode=$mode packages=${packages.size}")
            reply.resolve(devicePayload())
        }
        nsh.handle("vpn.set_on_demand") { _, reply ->
            reply.reject("Android 不支持系统按需连接；请使用快捷设置磁贴或应用快捷方式")
        }
        nsh.handle("vpn.connect") { data, reply -> connectVpn(data, reply) }
        nsh.handle("vpn.disconnect") { _, reply ->
            mainHandler.post {
                controller.stop()
                activeServer = null
                scheduleRefresh(3)
                reply.resolve(vpnPayload())
            }
        }
        nsh.handle("bridge.ready") { data, reply ->
            Log.i(TAG, "bridge.ready: $data")
            reply.resolve(null)
        }
        nsh.handle("bridge.event") { data, reply ->
            Log.i(TAG, "bridge.event: $data")
            reply.resolve(null)
        }
    }

    @Deprecated("Deprecated in Android API 35; platform API without AndroidX")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == 4176) {
            val (reply, text) = saveRequest ?: return
            saveRequest = null
            val uri = data?.data
            if (resultCode != RESULT_OK || uri == null) {
                reply.resolve(mapOf("saved" to false))
                return
            }
            Thread {
                try {
                    requireNotNull(contentResolver.openOutputStream(uri, "wt")).use { it.write(text.toByteArray()) }
                    mainHandler.post { reply.resolve(mapOf("saved" to true)) }
                } catch (error: Throwable) {
                    mainHandler.post { resolveError(reply, error) }
                }
            }.start()
            return
        }
        if (requestCode == QR_REQUEST) {
            val reply = qrReply
            qrReply = null
            if (reply == null) return
            val text = data?.getStringExtra(QRScannerActivity.EXTRA_TEXT)?.trim().orEmpty()
            if (resultCode == RESULT_OK && text.isNotEmpty()) {
                reply.resolve(mapOf("text" to text))
            } else {
                val error = data?.getStringExtra(QRScannerActivity.EXTRA_ERROR)?.trim().orEmpty()
                reply.reject(error.ifEmpty { "已取消扫描二维码" })
            }
            return
        }
        if (requestCode == QR_IMAGE_REQUEST) {
            val reply = qrReply
            qrReply = null
            if (reply == null) return
            val uriText = data?.getStringExtra(QrImagePickerActivity.EXTRA_URI).orEmpty()
            if (resultCode != RESULT_OK || uriText.isEmpty()) {
                val error = data?.getStringExtra(QrImagePickerActivity.EXTRA_ERROR)?.trim().orEmpty()
                reply.reject(error.ifEmpty { "已取消选择二维码图片；也可以改用订阅链接导入" })
                return
            }
            val uri = Uri.parse(uriText)
            coreExecutor.execute {
                try {
                    val bytes = readUriBytes(uri)
                    val text = QrDecoder.decodeImage(bytes)?.trim().orEmpty()
                    if (text.isNotEmpty()) {
                        mainHandler.post { reply.resolve(mapOf("text" to text)) }
                    } else {
                        mainHandler.post { reply.reject("图片中未识别到订阅二维码；请换一张清晰图片，或改用订阅链接导入") }
                    }
                } catch (error: Throwable) {
                    mainHandler.post { reply.reject("无法读取二维码图片：${error.message ?: "未知错误"}") }
                }
            }
            return
        }
        if (requestCode == OAUTH_REQUEST) {
            val reply = oauthReply
            oauthReply = null
            if (reply == null) return
            val callbackUrl = data?.getStringExtra(CloudflareOAuthActivity.EXTRA_CALLBACK_URL)?.trim().orEmpty()
            if (resultCode == RESULT_OK && callbackUrl.isNotEmpty()) {
                coreExecutor.execute {
                    try {
                        val result = CoreBridge.call(
                            "dns.oauth_complete",
                            mapOf("callback_url" to callbackUrl),
                            stateDir,
                        )
                        mainHandler.post { reply.resolve(mapResult(result)) }
                    } catch (error: Throwable) {
                        resolveError(reply, error)
                    }
                }
            } else {
                cancelPendingOAuth()
                val error = data?.getStringExtra(CloudflareOAuthActivity.EXTRA_ERROR)?.trim().orEmpty()
                reply.reject(error.ifEmpty { "已取消 Cloudflare 登录" })
            }
            return
        }
        if (requestCode != AndroidVPNController.REQUEST_VPN) return
        controller.onConsentResult(resultCode == RESULT_OK)
        scheduleRefresh(8)
    }

    override fun onResume() {
        super.onResume()
        mainHandler.removeCallbacks(statusPoll)
        mainHandler.post(statusPoll)
    }

    override fun onPause() {
        mainHandler.removeCallbacks(statusPoll)
        super.onPause()
    }

    override fun onDestroy() {
        mainHandler.removeCallbacksAndMessages(null)
        coreExecutor.shutdownNow()
        nsh.destroy()
        super.onDestroy()
    }

    companion object {
        private const val TAG = "EasyNetAndroid"
        private const val QR_REQUEST = 4216
        private const val OAUTH_REQUEST = 4217
        private const val QR_IMAGE_REQUEST = 4218
    }
}
