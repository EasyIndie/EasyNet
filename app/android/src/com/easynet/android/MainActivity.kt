package com.easynet.android

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Base64
import android.util.Log
import android.view.ViewGroup
import com.longbridge.nsh.NshHostReply
import com.longbridge.nsh.NshView
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

class MainActivity : Activity() {
    private lateinit var nsh: NshView
    private lateinit var controller: AndroidVPNController
    private val mainHandler = Handler(Looper.getMainLooper())
    private var activeServer: String? = null
    private val stateDir: String get() = File(filesDir, "state").absolutePath

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        controller = AndroidVPNController(this)
        extractScripts()
        nsh = NshView(this).apply {
            setErrorListener { message -> Log.e(TAG, "nsh error: $message") }
            setParams(
                mapOf(
                    "host" to controller.hostName,
                    "mode" to "tun",
                    "state_dir" to stateDir,
                    "source_dir" to filesDir.absolutePath,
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
        if (intent?.getBooleanExtra("easynet_autotest", false) == true) {
            mainHandler.postDelayed({ runAutotest() }, 1200)
        }
    }

    private fun extractScripts() {
        val target = File(filesDir, "server")
        val current = File(target, "deploy.sh")
        val same = try {
            val bundled = assets.open("server/deploy.sh").use { it.readBytes() }
            current.isFile && current.readBytes().contentEquals(bundled)
        } catch (_: Throwable) {
            false
        }
        if (same) return
        target.deleteRecursively()
        copyAssetDir("server", target)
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
        Thread({
            try {
                val result = CoreBridge.call(method, args, stateDir)
                val mapped = mapResult(result)
                if (deployLog) {
                    val id = args["id"]?.toString() ?: ""
                    val text = result.optString("log", "")
                    mainHandler.post { nsh.send("deploy.log", mapOf("server" to id, "text" to text)) }
                }
                mainHandler.post { reply.resolve(mapped) }
            } catch (error: Throwable) {
                resolveError(reply, error)
            }
        }, "EasyNetCore-$method").start()
    }

    private fun connectVpn(data: Any?, reply: NshHostReply) {
        val args = data as? Map<*, *> ?: emptyMap<String, Any?>()
        val id = args["id"]?.toString()
        if (id.isNullOrEmpty()) {
            reply.reject("missing server id")
            return
        }
        Thread({
            try {
                val result = CoreBridge.call("vpn.prepare", mapOf("id" to id), stateDir)
                val config = result.getString("config")
                mainHandler.post {
                    openFileOutput("vpn-config.json", MODE_PRIVATE).use { output ->
                        output.write(config.toByteArray(Charsets.UTF_8))
                    }
                    activeServer = id
                    controller.start()
                    scheduleRefresh(8)
                    reply.resolve(vpnPayload())
                }
            } catch (error: Throwable) {
                resolveError(reply, error)
            }
        }, "EasyNetCore-vpn.prepare").start()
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
            "server.trust", "server.check", "server.status", "server.logs", "profile.fetch",
            "subscription.server_links",
            "profiles.list", "profiles.import", "profiles.refresh",
            "profiles.select_node", "profiles.delete", "profiles.export",
            "ssh.status", "ssh.import_key", "ssh.remove_key",
            "ssh.generate_key", "deploy.quick",
            "cloud.status", "cloud.accounts", "cloud.auth", "cloud.plans", "cloud.regions",
            "cloud.os", "cloud.instances", "cloud.managed", "cloud.create",
            "cloud.destroy", "cloud.logout", "cost.list", "cost.add", "cost.remove",
            "backup.list", "backup.create", "backup.restore",
            "dns.status", "dns.auth", "dns.records", "dns.set", "dns.oauth_login", "dns.logout",
            "billing.fetch",
        )) {
            nsh.handle(method) { data, reply -> handleCore(method, data, reply) }
        }
        nsh.handle("deploy.start") { data, reply -> handleCore("deploy.start", data, reply, deployLog = true) }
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
        if (requestCode != AndroidVPNController.REQUEST_VPN) return
        controller.onConsentResult(resultCode == RESULT_OK)
        scheduleRefresh(8)
    }

    // ---- emulator/Pico autotest path ----

    private fun runAutotest() {
        val server = intent?.getStringExtra("easynet_server") ?: "test"
        val host = intent?.getStringExtra("easynet_host") ?: ""
        val envPath = intent?.getStringExtra("easynet_env")
        Thread({
            try {
                Log.i(TAG, "EASYNET_AUTOTEST start server=$server host=$host env=$envPath")
                val opsTest = intent?.getBooleanExtra("easynet_ops_autotest", false) == true
                if (opsTest) {
                    try {
                        runOpsAutotest()
                    } catch (error: Throwable) {
                        Log.e(TAG, "EASYNET_OPS error=${error.message}")
                    }
                }
                val sshKeyBase64 = intent?.getStringExtra("easynet_ssh_key_base64")
                if (!sshKeyBase64.isNullOrEmpty()) {
                    val key = String(Base64.decode(sshKeyBase64, Base64.DEFAULT), Charsets.UTF_8)
                    CoreBridge.call("ssh.import_key", mapOf("key" to key), stateDir)
                    Log.i(TAG, "EASYNET_AUTOTEST ssh key imported")
                }
                val listed = CoreBridge.call("servers.list", emptyMap<String, Any>(), stateDir)
                val servers = listed.optJSONArray("servers")
                var exists = false
                if (servers != null) {
                    for (i in 0 until servers.length()) {
                        if (servers.getJSONObject(i).optString("id") == server) exists = true
                    }
                }
                if (!exists) {
                    if (host.isEmpty()) throw IllegalArgumentException("missing easynet_host")
                    CoreBridge.call(
                        "server.add",
                        mapOf("id" to server, "host" to host),
                        stateDir,
                    )
                    Log.i(TAG, "EASYNET_AUTOTEST added $server")
                }
                val probe = CoreBridge.call("server.probe", mapOf("id" to server), stateDir)
                if (probe.optString("trust") == "trusted") {
                    Log.i(TAG, "EASYNET_AUTOTEST already trusted")
                } else {
                    val trust = CoreBridge.call(
                        "server.trust",
                        mapOf("id" to server, "fingerprint" to probe.getString("fingerprint")),
                        stateDir,
                    )
                    Log.i(TAG, "EASYNET_AUTOTEST trust=${trust.optString("message")}")
                }
                if (!envPath.isNullOrEmpty()) {
                    Log.i(TAG, "EASYNET_AUTOTEST deploy")
                    val deployed = CoreBridge.call(
                        "deploy.start",
                        mapOf(
                            "id" to server,
                            "env_path" to envPath,
                            "profile" to "compat",
                            "source" to filesDir.absolutePath,
                        ),
                        stateDir,
                    )
                    Log.i(TAG, "EASYNET_AUTOTEST deploy=${deployed.optString("message")}")
                } else {
                    CoreBridge.call("profile.fetch", mapOf("id" to server), stateDir)
                }
                if (opsTest) {
                    try {
                        val before = CoreBridge.call("backup.list", mapOf("id" to server), stateDir)
                        val beforeCount = before.optJSONArray("backups")?.length() ?: 0
                        Log.i(TAG, "EASYNET_OPS backup.list.before=$beforeCount")
                        val created = CoreBridge.call("backup.create", mapOf("id" to server), stateDir)
                        Log.i(TAG, "EASYNET_OPS backup.create=${created.optString("message")}")
                        val after = CoreBridge.call("backup.list", mapOf("id" to server), stateDir)
                        val afterCount = after.optJSONArray("backups")?.length() ?: 0
                        Log.i(TAG, "EASYNET_OPS backup.list.after=$afterCount")
                    } catch (error: Throwable) {
                        Log.e(TAG, "EASYNET_OPS backup_error=${error.message}")
                    }
                }
                if (intent?.getBooleanExtra("easynet_skip_vpn", false) == true) {
                    Log.i(TAG, "EASYNET_AUTOTEST done skip_vpn")
                    return@Thread
                }
                val prepared = CoreBridge.call("vpn.prepare", mapOf("id" to server), stateDir)
                val config = prepared.getString("config")
                mainHandler.post {
                    openFileOutput("vpn-config.json", MODE_PRIVATE).use { output ->
                        output.write(config.toByteArray(Charsets.UTF_8))
                    }
                    activeServer = server
                    controller.start()
                    pollAutotest(0)
                }
            } catch (error: Throwable) {
                Log.e(TAG, "EASYNET_AUTOTEST error=${error.message}")
            }
        }, "EasyNetAutotest").start()
    }

    private fun pollAutotest(attempt: Int) {
        controller.refreshFromService()
        Log.i(TAG, "EASYNET_AUTOTEST status=${controller.status} detail=${controller.detail}")
        if (EasyNetVpnService.active) {
            Thread({ httpCheck() }, "EasyNetAutotestHttp").start()
            return
        }
        if (attempt >= 30) {
            Log.e(TAG, "EASYNET_AUTOTEST failed to connect")
            return
        }
        mainHandler.postDelayed({ pollAutotest(attempt + 1) }, 500)
    }

    private fun httpCheck() {
        try {
            val conn = URL("https://api.ipify.org").openConnection() as HttpURLConnection
            conn.connectTimeout = 10000
            conn.readTimeout = 10000
            val ip = conn.inputStream.bufferedReader().use { it.readText() }
            Log.i(TAG, "EASYNET_AUTOTEST ip=$ip")
        } catch (error: Exception) {
            Log.e(TAG, "EASYNET_AUTOTEST http_error=$error")
        }
        mainHandler.post {
            controller.stop()
            activeServer = null
            Log.i(TAG, "EASYNET_AUTOTEST stopping")
            mainHandler.postDelayed({
                controller.refreshFromService()
                Log.i(TAG, "EASYNET_AUTOTEST status=${controller.status} detail=${controller.detail}")
                Log.i(TAG, "EASYNET_AUTOTEST done")
            }, 1500)
        }
    }


    private fun runOpsAutotest() {
        val status = CoreBridge.call("cloud.status", emptyMap<String, Any>(), stateDir)
        Log.i(TAG, "EASYNET_OPS cloud.status configured=${status.optBoolean("configured")}")
        val keyBase64 = intent?.getStringExtra("easynet_vultr_key_base64")
        if (!keyBase64.isNullOrEmpty()) {
            val key = String(Base64.decode(keyBase64, Base64.DEFAULT), Charsets.UTF_8).trim()
            val auth = CoreBridge.call(
                "cloud.auth",
                mapOf("provider" to "vultr", "key" to key),
                stateDir,
            )
            Log.i(TAG, "EASYNET_OPS cloud.auth=${auth.optString("message")}")
            val after = CoreBridge.call("cloud.status", emptyMap<String, Any>(), stateDir)
            Log.i(TAG, "EASYNET_OPS cloud.status.after_auth configured=${after.optBoolean("configured")}")
            val plans = CoreBridge.call("cloud.plans", mapOf("limit" to 5), stateDir)
            Log.i(TAG, "EASYNET_OPS cloud.plans count=${plans.optJSONArray("plans")?.length() ?: 0}")
            val instances = CoreBridge.call("cloud.instances", emptyMap<String, Any>(), stateDir)
            Log.i(TAG, "EASYNET_OPS cloud.instances count=${instances.optJSONArray("instances")?.length() ?: 0}")
            val managed = CoreBridge.call("cloud.managed", emptyMap<String, Any>(), stateDir)
            Log.i(TAG, "EASYNET_OPS cloud.managed count=${managed.optJSONArray("instances")?.length() ?: 0}")
        }
        val added = CoreBridge.call(
            "cost.add",
            mapOf(
                "server" to "ops-smoke",
                "amount" to "3.50",
                "currency" to "USD",
                "note" to "device ops autotest",
            ),
            stateDir,
        )
        val costId = added.optJSONObject("entry")?.optLong("id") ?: 0L
        val listed = CoreBridge.call("cost.list", mapOf("server" to "ops-smoke"), stateDir)
        val entries = listed.optJSONArray("entries")?.length() ?: 0
        Log.i(TAG, "EASYNET_OPS cost.add id=$costId list_count=$entries totals=${listed.optJSONArray("totals")}")
        if (costId > 0) {
            val removed = CoreBridge.call("cost.remove", mapOf("id" to costId), stateDir)
            Log.i(TAG, "EASYNET_OPS cost.remove=${removed.optString("message")}")
        }
    }

    override fun onDestroy() {
        mainHandler.removeCallbacksAndMessages(null)
        nsh.destroy()
        super.onDestroy()
    }

    companion object {
        private const val TAG = "EasyNetAndroid"
    }
}
