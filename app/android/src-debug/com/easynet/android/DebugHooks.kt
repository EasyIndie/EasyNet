package com.easynet.android

import android.util.Base64
import android.util.Log
import android.content.Context
import java.net.HttpURLConnection
import java.net.URL
import org.json.JSONObject

private const val TAG = "EasyNetAndroid"

/**
 * Debug-only device automation. This file lives under src-debug and is never
 * compiled into release APKs (build-android.sh injects a no-op stub instead).
 */
object DebugHooks {
    fun onCreated(activity: MainActivity) {
        if (activity.intent?.getBooleanExtra("easynet_autotest", false) == true) {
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
                    openFileOutput("vpn-config.json", Context.MODE_PRIVATE).use { output ->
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

