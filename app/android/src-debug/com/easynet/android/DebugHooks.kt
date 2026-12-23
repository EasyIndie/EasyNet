package com.easynet.android

import android.util.Base64
import android.util.Log
import android.content.Context
import java.net.HttpURLConnection
import java.net.URL
import org.json.JSONArray
import org.json.JSONObject

private const val TAG = "EasyNetAndroid"

/**
 * Debug-only device automation. This file lives under src-debug and is never
 * compiled into release APKs (build-android.sh injects a no-op stub instead).
 */
object DebugHooks {
    fun onCreated(activity: MainActivity) {
        if (activity.intent?.getBooleanExtra("easynet_profile_autotest", false) == true) {
            activity.mainHandler.postDelayed({ activity.runProfileAutotest() }, 1200)
        } else if (activity.intent?.getBooleanExtra("easynet_autotest", false) == true) {
            activity.mainHandler.postDelayed({ activity.runAutotest() }, 1200)
        }
    }
}

    // ---- emulator/Pico autotest path ----

    private fun MainActivity.runAutotest() {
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
                val routingMode = intent?.getStringExtra("easynet_routing_mode")
                if (!routingMode.isNullOrEmpty()) {
                    CoreBridge.call("routing.set", mapOf("id" to server, "mode" to routingMode), stateDir)
                    Log.i(TAG, "EASYNET_AUTOTEST routing_mode=$routingMode")
                }
                val rulesB64 = intent?.getStringExtra("easynet_custom_rules_base64")
                val rulesRaw = if (!rulesB64.isNullOrEmpty()) {
                    String(Base64.decode(rulesB64, Base64.DEFAULT), Charsets.UTF_8)
                } else {
                    intent?.getStringExtra("easynet_custom_rules")
                }
                if (!rulesRaw.isNullOrEmpty()) {
                    val array = JSONArray(rulesRaw)
                    val rules = (0 until array.length()).map { index ->
                        val item = array.getJSONObject(index)
                        mapOf(
                            "kind" to item.getString("kind"),
                            "value" to item.getString("value"),
                            "action" to item.getString("action"),
                        )
                    }
                    CoreBridge.call("routing.set_rules", mapOf("id" to server, "rules" to rules), stateDir)
                    Log.i(TAG, "EASYNET_AUTOTEST custom_rules=${rules.size}")
                }
                val dnsMode = intent?.getStringExtra("easynet_dns_mode")
                if (!dnsMode.isNullOrEmpty()) {
                    val dnsUrl = intent?.getStringExtra("easynet_dns_url") ?: ""
                    CoreBridge.call(
                        "routing.set_dns",
                        mapOf("id" to server, "mode" to dnsMode, "remote_url" to dnsUrl),
                        stateDir,
                    )
                    Log.i(TAG, "EASYNET_AUTOTEST dns_mode=$dnsMode")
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
                val ruleSets = prepared.optJSONObject("rule_sets")?.toString() ?: "{}"
                mainHandler.post {
                    openFileOutput("vpn-config.json", Context.MODE_PRIVATE).use { output ->
                        output.write(config.toByteArray(Charsets.UTF_8))
                    }
                    openFileOutput("vpn-rules.json", Context.MODE_PRIVATE).use { output ->
                        output.write(ruleSets.toByteArray(Charsets.UTF_8))
                    }
                    val devicePrefs = getSharedPreferences(EasyNetVpnService.PREFS_NAME, Context.MODE_PRIVATE)
                    devicePrefs.edit().putString(EasyNetVpnService.KEY_LAST_SERVER, server).apply()
                    val splitMode = intent?.getStringExtra("easynet_app_split_mode")
                    if (!splitMode.isNullOrEmpty()) {
                        val splitPackages = intent
                            ?.getStringExtra("easynet_app_split_packages")
                            ?.split(",")
                            ?.map { it.trim() }
                            ?.filter { it.isNotEmpty() }
                            ?.toSet()
                            ?: emptySet()
                        devicePrefs.edit()
                            .putString(EasyNetVpnService.KEY_APP_SPLIT_MODE, splitMode)
                            .putStringSet(EasyNetVpnService.KEY_APP_SPLIT_PACKAGES, splitPackages)
                            .apply()
                        Log.i(TAG, "EASYNET_AUTOTEST app_split mode=$splitMode packages=$splitPackages")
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

    private fun MainActivity.pollAutotest(attempt: Int) {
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

    private fun MainActivity.probeExtra(label: String, url: String) {
        try {
            val conn = URL(url).openConnection() as HttpURLConnection
            conn.connectTimeout = 8000
            conn.readTimeout = 8000
            val body = conn.inputStream.bufferedReader().use { it.readText() }
                .replace("\n", " ").replace("\r", " ").trim().take(80)
            Log.i(TAG, "EASYNET_AUTOTEST probe_$label=$body")
        } catch (error: Exception) {
            Log.i(TAG, "EASYNET_AUTOTEST probe_${label}_error=${error.message}")
        }
    }

    private fun MainActivity.httpCheck() {
        try {
            val conn = URL("https://api.ipify.org").openConnection() as HttpURLConnection
            conn.connectTimeout = 10000
            conn.readTimeout = 10000
            val ip = conn.inputStream.bufferedReader().use { it.readText() }
            Log.i(TAG, "EASYNET_AUTOTEST ip=$ip")
        } catch (error: Exception) {
            Log.e(TAG, "EASYNET_AUTOTEST http_error=$error")
        }
        if (intent?.getBooleanExtra("easynet_probe_extended", false) == true) {
            probeExtra("cn", "https://myip.ipip.net")
            probeExtra("ads", "https://ad.doubleclick.net")
            probeExtra("baidu", "https://www.baidu.com")
        }
        try {
            Thread.sleep(2500)
        } catch (_: InterruptedException) {
        }
        Log.i(TAG, "EASYNET_AUTOTEST traffic=${EasyNetVpnService.trafficSnapshot()}")
        val devicePrefs = getSharedPreferences(EasyNetVpnService.PREFS_NAME, Context.MODE_PRIVATE)
        Log.i(
            TAG,
            "EASYNET_AUTOTEST device split_mode=${devicePrefs.getString(EasyNetVpnService.KEY_APP_SPLIT_MODE, "off")} " +
                "packages=${devicePrefs.getStringSet(EasyNetVpnService.KEY_APP_SPLIT_PACKAGES, emptySet())}",
        )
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


    private fun MainActivity.runProfileAutotest() {
        val url = intent?.getStringExtra("easynet_subscription_url") ?: ""
        Thread({
            var profileId = ""
            try {
                if (url.isEmpty()) throw IllegalArgumentException("missing easynet_subscription_url")
                Log.i(TAG, "EASYNET_SUB_AUTOTEST import start")
                val imported = CoreBridge.call(
                    "profiles.import",
                    mapOf("url" to url),
                    stateDir,
                )
                val profile = imported.optJSONObject("profile") ?: JSONObject()
                profileId = profile.optString("id")
                Log.i(
                    TAG,
                    "EASYNET_SUB_AUTOTEST import id=$profileId nodes=${profile.optInt("node_count")} " +
                        "supported=${profile.optInt("supported_node_count")} warnings=${profile.optJSONArray("warnings")?.length() ?: 0}",
                )
                if (profileId.isEmpty()) throw IllegalStateException("no profile id")
                if (intent?.getBooleanExtra("easynet_test_latency", false) == true) {
                    val latency = CoreBridge.call(
                        "profiles.test_latency",
                        mapOf("id" to profileId, "apply" to true, "timeout_ms" to 2000),
                        stateDir,
                    )
                    Log.i(
                        TAG,
                        "EASYNET_SUB_AUTOTEST latency selected=${latency.optString("selected_node_id")} fast=${latency.optString("fast_node_id")} count=${latency.optJSONArray("latencies")?.length() ?: 0} message=${latency.optString("message")}",
                    )
                }
                val refreshed = CoreBridge.call("profiles.refresh", mapOf("id" to profileId), stateDir)
                Log.i(TAG, "EASYNET_SUB_AUTOTEST refresh nodes=${refreshed.optJSONObject("profile")?.optInt("node_count") ?: 0}")
                val exported = CoreBridge.call("profiles.export", mapOf("id" to profileId), stateDir)
                Log.i(TAG, "EASYNET_SUB_AUTOTEST export links=${exported.optJSONArray("links")?.length() ?: 0}")
                val prepared = CoreBridge.call("vpn.prepare", mapOf("id" to profileId), stateDir)
                val config = prepared.getString("config")
                Log.i(
                    TAG,
                    "EASYNET_SUB_AUTOTEST prepare engine=${prepared.optString("engine")} bytes=${config.toByteArray(Charsets.UTF_8).size}",
                )
                mainHandler.post {
                    openFileOutput("vpn-config.json", Context.MODE_PRIVATE).use { output ->
                        output.write(config.toByteArray(Charsets.UTF_8))
                    }
                    activeServer = profileId
                    controller.start()
                    pollProfileAutotest(0, profileId)
                }
            } catch (error: Throwable) {
                Log.e(TAG, "EASYNET_SUB_AUTOTEST error=${error.message}")
                deleteProfile(profileId)
            }
        }, "EasyNetProfileAutotest").start()
    }

    private fun MainActivity.pollProfileAutotest(attempt: Int, profileId: String) {
        controller.refreshFromService()
        if (EasyNetVpnService.active) {
            Thread({
                try {
                    val conn = URL("https://api.ipify.org").openConnection() as HttpURLConnection
                    conn.connectTimeout = 10000
                    conn.readTimeout = 10000
                    val ip = conn.inputStream.bufferedReader().use { it.readText() }
                    Log.i(TAG, "EASYNET_SUB_AUTOTEST ip=$ip")
                } catch (error: Exception) {
                    Log.e(TAG, "EASYNET_SUB_AUTOTEST http_error=$error")
                }
                mainHandler.post {
                    controller.stop()
                    activeServer = null
                    mainHandler.postDelayed({
                        deleteProfile(profileId)
                        Log.i(TAG, "EASYNET_SUB_AUTOTEST done")
                    }, 1200)
                }
            }, "EasyNetProfileHttp").start()
            return
        }
        if (attempt >= 30) {
            Log.e(TAG, "EASYNET_SUB_AUTOTEST failed to connect")
            controller.stop()
            deleteProfile(profileId)
            return
        }
        mainHandler.postDelayed({ pollProfileAutotest(attempt + 1, profileId) }, 500)
    }

    private fun MainActivity.deleteProfile(profileId: String) {
        if (profileId.isEmpty()) return
        try {
            val deleted = CoreBridge.call("profiles.delete", mapOf("id" to profileId), stateDir)
            Log.i(TAG, "EASYNET_SUB_AUTOTEST delete remaining=${deleted.optJSONArray("profiles")?.length() ?: 0}")
        } catch (error: Throwable) {
            Log.e(TAG, "EASYNET_SUB_AUTOTEST delete_error=${error.message}")
        }
    }

    private fun MainActivity.runOpsAutotest() {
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

    }

