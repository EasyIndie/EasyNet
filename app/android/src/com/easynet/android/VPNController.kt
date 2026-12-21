package com.easynet.android

import android.app.Activity
import android.content.Intent
import android.net.VpnService

/** Shared contract between the Kotlin host and its VpnService shell. */
object VPNTunnelContract {
    const val serviceClass = "com.easynet.android.EasyNetVpnService"
    const val connected = "connected"
    const val disconnected = "disconnected"
    const val authorizing = "authorizing"
    const val connecting = "connecting"
    const val error = "error"
}

/** Interface the embedded NSH UI reaches through `host.call("vpn.*")`. */
interface VPNControlling {
    val status: String
    val detail: String
    val hostName: String
    fun start()
    fun stop()
    fun onConsentResult(granted: Boolean)
    fun refreshFromService()
}

/**
 * Spike controller that drives the real Android VpnService consent flow and
 * service start/stop. The VpnService shell creates a TUN interface with no
 * default route; libbox/sing-box will be attached inside the service next.
 */
class AndroidVPNController(private val activity: Activity) : VPNControlling {
    override val hostName: String = "android-kotlin"
    override var status: String = VPNTunnelContract.disconnected
        private set
    override var detail: String = "VpnService idle"
        private set

    override fun start() {
        val consent = VpnService.prepare(activity)
        if (consent != null) {
            status = VPNTunnelContract.authorizing
            detail = "waiting for system VPN consent"
            activity.startActivityForResult(consent, REQUEST_VPN)
            return
        }
        startService()
    }

    private fun startService() {
        status = VPNTunnelContract.connecting
        detail = "starting VpnService"
        val intent = Intent(activity, EasyNetVpnService::class.java)
            .setAction(EasyNetVpnService.ACTION_START)
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.O) {
            activity.startForegroundService(intent)
        } else {
            activity.startService(intent)
        }
    }

    override fun onConsentResult(granted: Boolean) {
        if (granted) {
            startService()
            status = VPNTunnelContract.authorizing
            detail = "consent granted, starting VpnService"
        } else {
            status = VPNTunnelContract.disconnected
            detail = "VPN consent denied"
        }
    }

    override fun stop() {
        val intent = Intent(activity, EasyNetVpnService::class.java)
            .setAction(EasyNetVpnService.ACTION_STOP)
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.O) {
            activity.startForegroundService(intent)
        } else {
            activity.startService(intent)
        }
        status = VPNTunnelContract.disconnected
        detail = "VpnService stopping"
    }

    override fun refreshFromService() {
        when {
            EasyNetVpnService.active -> {
                status = VPNTunnelContract.connected
                detail = "TUN active"
            }
            EasyNetVpnService.starting -> {
                status = VPNTunnelContract.connecting
                detail = "starting libbox"
            }
            EasyNetVpnService.lastError.isNotEmpty() -> {
                status = VPNTunnelContract.error
                detail = "VpnService error: ${EasyNetVpnService.lastError}"
            }
            else -> {
                status = VPNTunnelContract.disconnected
                detail = "VpnService idle"
            }
        }
    }

    companion object {
        const val REQUEST_VPN = 4201
    }
}
