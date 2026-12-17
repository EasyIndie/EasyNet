package com.example.easynet.host

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView
import com.longbridge.nsh.NshView
import java.net.HttpURLConnection
import java.net.URL

class MainActivity : Activity() {
    private lateinit var nsh: NshView
    private lateinit var header: TextView
    private lateinit var bridge: TextView
    private lateinit var controller: AndroidVPNController
    private val mainHandler = Handler(Looper.getMainLooper())

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        controller = AndroidVPNController(this)

        header = TextView(this).apply {
            text = headerText()
            textSize = 18f
            setPadding(36, 28, 36, 4)
        }
        bridge = TextView(this).apply {
            text = "NSH bridge: loading"
            textSize = 12f
            setTextColor(Color.DKGRAY)
            setPadding(36, 0, 36, 12)
        }
        nsh = NshView(this).apply {
            setErrorListener { message -> Log.e(TAG, "nsh error: $message") }
            setParams(mapOf("host" to controller.hostName))
        }
        registerHandlers()

        val column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(header)
        column.addView(bridge)
        column.addView(nsh, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(column)

        if (!nsh.loadAssetBundle("nsh")) {
            Log.e(TAG, "failed to load assets/nsh/bundle.nshc")
        }
        if (intent?.getBooleanExtra("easynet_autotest", false) == true) {
            mainHandler.postDelayed({ runAutotest() }, 800)
        }
    }

    private fun runAutotest() {
        Log.i(TAG, "EASYNET_AUTOTEST start")
        controller.start()
        updateHeader()
        mainHandler.postDelayed({ pollAutotest(0) }, 800)
    }

    private fun pollAutotest(attempt: Int) {
        controller.refreshFromService()
        updateHeader()
        Log.i(TAG, "EASYNET_AUTOTEST status=${controller.status} detail=${controller.detail}")
        if (EasyNetVpnService.active) {
            Thread({ httpCheck() }, "EasyNetAutotest").start()
            return
        }
        if (attempt >= 20) {
            Log.e(TAG, "EASYNET_AUTOTEST failed to connect")
            return
        }
        mainHandler.postDelayed({ pollAutotest(attempt + 1) }, 500)
    }

    private fun httpCheck() {
        try {
            val url = URL("https://api.ipify.org")
            val conn = url.openConnection() as HttpURLConnection
            conn.connectTimeout = 10000
            conn.readTimeout = 10000
            val ip = conn.inputStream.bufferedReader().use { it.readText() }
            Log.i(TAG, "EASYNET_AUTOTEST ip=$ip")
        } catch (e: Exception) {
            Log.e(TAG, "EASYNET_AUTOTEST http_error=$e")
        }
        mainHandler.post { stopAutotest() }
    }

    private fun stopAutotest() {
        controller.stop()
        updateHeader()
        Log.i(TAG, "EASYNET_AUTOTEST stopping")
        mainHandler.postDelayed({
            controller.refreshFromService()
            updateHeader()
            Log.i(TAG, "EASYNET_AUTOTEST status=${controller.status} detail=${controller.detail}")
            Log.i(TAG, "EASYNET_AUTOTEST done")
        }, 1500)
    }

    private fun headerText(): String =
        "EasyNet Host (Kotlin) · VPN: ${controller.status}"

    private fun statusPayload(): Map<String, Any> = mapOf(
        "status" to controller.status,
        "host" to controller.hostName,
        "detail" to controller.detail,
    )

    private fun updateHeader() {
        header.text = headerText()
    }

    private fun refreshStatus() {
        controller.refreshFromService()
        updateHeader()
        nsh.send("vpn.status", statusPayload())
    }

    private fun scheduleRefresh() {
        mainHandler.postDelayed({ refreshStatus() }, 2000)
    }

    private fun registerHandlers() {
        nsh.handle("vpn.status") { _, reply ->
            controller.refreshFromService()
            updateHeader()
            reply.resolve(statusPayload())
        }
        nsh.handle("vpn.start") { _, reply ->
            controller.start()
            updateHeader()
            scheduleRefresh()
            reply.resolve(statusPayload())
        }
        nsh.handle("vpn.stop") { _, reply ->
            controller.stop()
            updateHeader()
            scheduleRefresh()
            reply.resolve(statusPayload())
        }
        nsh.handle("bridge.ready") { data, reply ->
            val host = ((data as? Map<*, *>)?.get("host") as? String) ?: "unknown"
            bridge.text = "NSH bridge: ready ($host)"
            Log.i(TAG, "bridge.ready from $host")
            reply.resolve(null)
        }
        nsh.handle("bridge.event") { data, reply ->
            Log.i(TAG, "bridge.event: $data")
            reply.resolve(null)
        }
    }

    @Deprecated("Deprecated in Android API 35; spike uses the platform API without AndroidX")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != AndroidVPNController.REQUEST_VPN) return
        controller.onConsentResult(resultCode == RESULT_OK)
        updateHeader()
        scheduleRefresh()
    }

    override fun onDestroy() {
        mainHandler.removeCallbacksAndMessages(null)
        nsh.destroy()
        super.onDestroy()
    }

    companion object {
        private const val TAG = "EasyNetHost"
    }
}
