package com.easynet.android

import android.app.Notification as AndroidNotification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Intent
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import android.system.OsConstants
import android.util.Base64
import android.util.Log
import io.nekohasekai.libbox.BridgeOptions
import io.nekohasekai.libbox.BridgeSession
import io.nekohasekai.libbox.CommandClient
import io.nekohasekai.libbox.CommandClientHandler
import io.nekohasekai.libbox.CommandClientOptions
import io.nekohasekai.libbox.CommandServer
import io.nekohasekai.libbox.CommandServerHandler
import io.nekohasekai.libbox.ConnectionEvents
import io.nekohasekai.libbox.ConnectionOwner
import io.nekohasekai.libbox.InterfaceUpdateListener
import io.nekohasekai.libbox.Libbox
import io.nekohasekai.libbox.LocalDNSTransport
import io.nekohasekai.libbox.LogIterator
import io.nekohasekai.libbox.NeighborUpdateListener
import io.nekohasekai.libbox.NetworkInterfaceIterator
import io.nekohasekai.libbox.Notification
import io.nekohasekai.libbox.OutboundGroupItemIterator
import io.nekohasekai.libbox.OutboundGroupIterator
import io.nekohasekai.libbox.OverrideOptions
import io.nekohasekai.libbox.PlatformInterface
import io.nekohasekai.libbox.PlatformUser
import io.nekohasekai.libbox.RoutePrefix
import io.nekohasekai.libbox.RoutePrefixIterator
import io.nekohasekai.libbox.ShellSession
import io.nekohasekai.libbox.SetupOptions
import io.nekohasekai.libbox.StatusMessage
import io.nekohasekai.libbox.StringIterator
import io.nekohasekai.libbox.SystemProxyStatus
import io.nekohasekai.libbox.TunOptions
import io.nekohasekai.libbox.WIFIState
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.io.File
import org.json.JSONObject
import java.net.Inet6Address
import java.net.NetworkInterface as JavaNetworkInterface
import io.nekohasekai.libbox.NetworkInterface as LibboxNetworkInterface

/**
 * Minimal Android VPN extension shell backed by sing-box libbox.
 *
 * The host asks for VpnService consent, then this service starts a libbox
 * CommandServer with `assets/easynet-config.json`. libbox calls `openTun` to
 * build the Android TUN (addresses, DNS, routes from the profile), and
 * `autoDetectInterfaceControl` protects outbound sockets so sing-box can reach
 * the server outside the VPN. Stopping closes the service and TUN.
 */
class EasyNetVpnService : VpnService(), PlatformInterface, CommandServerHandler {
    private var commandServer: CommandServer? = null
    private var commandClient: CommandClient? = null
    private var tunPfd: ParcelFileDescriptor? = null
    private var defaultListener: InterfaceUpdateListener? = null
    private var networkCallback: ConnectivityManager.NetworkCallback? = null
    private val dnsReloadLock = Any()
    @Volatile private var currentConfigWithDns: String = ""
    @Volatile private var currentDnsSignature: String = ""
    @Volatile private var dnsReloading: Boolean = false

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        startAsForeground()
        when (intent?.action) {
            ACTION_STOP -> {
                starting = false
                stopBox()
                stopForeground(true)
                stopSelf()
                return START_NOT_STICKY
            }
            else -> {
                starting = true
                lastError = ""
                Thread({
                    // ACTION_START while already connected means switching
                    // servers or reloading config: stop the old tunnel first.
                    if (commandServer != null) stopBox()
                    startBox()
                    starting = false
                }, "EasyNetVpnStart").start()
                return START_STICKY
            }
        }
    }

    private fun startAsForeground() {
        val manager = getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "EasyNet VPN",
                NotificationManager.IMPORTANCE_LOW,
            )
            manager.createNotificationChannel(channel)
            val notification = AndroidNotification.Builder(this, CHANNEL_ID)
                .setContentTitle("EasyNet VPN")
                .setContentText("Packet tunnel active")
                .setSmallIcon(android.R.drawable.ic_lock_lock)
                .setOngoing(true)
                .build()
            startForeground(NOTIFICATION_ID, notification)
        } else {
            @Suppress("DEPRECATION")
            val notification = AndroidNotification.Builder(this)
                .setContentTitle("EasyNet VPN")
                .setContentText("Packet tunnel active")
                .setSmallIcon(android.R.drawable.ic_lock_lock)
                .setOngoing(true)
                .build()
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun startBox() {
        if (commandServer != null) return
        Log.i(TAG, "starting libbox")
        if (prepare(this) != null) {
            active = false
            lastError = "missing VPN consent"
            Log.w(TAG, "missing VPN consent")
            return
        }
        try {
            val working = File(filesDir, "libbox").apply { mkdirs() }
            Libbox.setup(
                SetupOptions().apply {
                    basePath = filesDir.absolutePath
                    workingPath = working.absolutePath
                    tempPath = cacheDir.absolutePath
                    fixAndroidStack = true
                    commandServerListenPort = 0
                    logMaxLines = 500
                    crashReportSource = "Android"
                    appVersion = "0.13.0"
                    appMarketingVersion = "0.13.0"
                    oomKillerEnabled = false
                    oomKillerDisabled = true
                },
            )
            Log.i(TAG, "libbox setup ok base=${filesDir.absolutePath}")
            val configFile = File(filesDir, CONFIG_FILE)
            if (!configFile.isFile) {
                throw IllegalStateException("missing VPN config: ${configFile.absolutePath}")
            }
            val config = configFile.bufferedReader().use { it.readText() }
            Log.i(TAG, "config loaded (${config.length} bytes)")
            materializeRuleSets()
            val physicalDns = physicalDnsServers()
            val configWithDns = applyRuleDir(patchLocalDnsConfig(config, physicalDns))
            val server = CommandServer(this, this)
            Log.i(TAG, "command server created")
            server.start()
            Log.i(TAG, "command server started")
            server.startOrReloadService(configWithDns, OverrideOptions())
            Log.i(TAG, "startOrReloadService returned")
            commandServer = server
            currentConfigWithDns = configWithDns
            currentDnsSignature = dnsSignature(physicalDns)
            active = tunPfd != null
            lastError = if (active) "" else "libbox started without opening TUN"
            startTrafficClient()
            Log.i(TAG, "libbox started active=$active")
        } catch (e: Exception) {
            active = false
            lastError = e.message ?: e.toString()
            Log.e(TAG, "libbox start failed: $lastError", e)
            runCatching { commandServer?.close() }
            commandServer = null
            closeTun()
        }
    }

    private fun stopBox() {
        stopTrafficClient()
        runCatching { commandServer?.closeService() }
        runCatching { commandServer?.close() }
        commandServer = null
        closeTun()
        active = false
        lastError = ""
        Log.i(TAG, "libbox stopped")
    }

    private fun stopTrafficClient() {
        runCatching { commandClient?.disconnect() }
        commandClient = null
        synchronized(trafficLock) { trafficHandler = null }
    }

    private fun startTrafficClient() {
        stopTrafficClient()
        val handler = TrafficHandler()
        val options = CommandClientOptions().apply {
            statusInterval = 1_000_000_000L
            addCommand(Libbox.CommandStatus)
        }
        val client = runCatching { Libbox.newCommandClient(handler, options) }.getOrNull() ?: return
        synchronized(trafficLock) { trafficHandler = handler }
        commandClient = client
        Thread({
            try {
                client.connect()
                Log.i(TAG, "traffic client connected")
            } catch (e: Exception) {
                Log.w(TAG, "traffic client failed: ${e.message}")
            }
        }, "EasyNetTrafficClient").start()
    }

    private class TrafficHandler : CommandClientHandler {
        @Volatile var available = false
        @Volatile var uplink = 0L
        @Volatile var downlink = 0L
        @Volatile var uplinkTotal = 0L
        @Volatile var downlinkTotal = 0L

        override fun writeStatus(message: StatusMessage?) {
            if (message == null) return
            available = message.getTrafficAvailable()
            uplink = message.getUplink()
            downlink = message.getDownlink()
            uplinkTotal = message.getUplinkTotal()
            downlinkTotal = message.getDownlinkTotal()
        }

        override fun clearLogs() {}
        override fun connected() {}
        override fun disconnected(message: String?) {}
        override fun initializeClashMode(modeList: StringIterator?, currentMode: String?) {}
        override fun setDefaultLogLevel(level: Int) {}
        override fun updateClashMode(newMode: String?) {}
        override fun writeConnectionEvents(events: ConnectionEvents?) {}
        override fun writeGroups(message: OutboundGroupIterator?) {}
        override fun writeLogs(messageList: LogIterator?) {}
        override fun writeOutbounds(message: OutboundGroupItemIterator?) {}
    }

    private fun closeTun() {
        runCatching { tunPfd?.close() }
        tunPfd = null
    }

    override fun onRevoke() {
        stopBox()
        stopSelf()
    }

    override fun onDestroy() {
        unregisterNetworkMonitor()
        stopBox()
        stopForeground(true)
        super.onDestroy()
    }

    // ---- PlatformInterface ----

    override fun usePlatformAutoDetectInterfaceControl(): Boolean = true

    override fun autoDetectInterfaceControl(fd: Int) {
        protect(fd)
    }

    override fun useProcFS(): Boolean = false

    override fun openTun(options: TunOptions): Int {
        Log.i(TAG, "openTun called mtu=${options.mtu} autoRoute=${options.autoRoute}")
        if (prepare(this) != null) error("android: missing vpn permission")
        val builder = Builder()
            .setSession("EasyNet")
            .setMtu(options.mtu)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            builder.setMetered(false)
        }

        for (prefix in options.inet4Address.toList()) {
            builder.addAddress(prefix.address(), prefix.prefix())
        }
        for (prefix in options.inet6Address.toList()) {
            builder.addAddress(prefix.address(), prefix.prefix())
        }

        if (options.autoRoute) {
            val dnsMode = options.dnsMode?.value
            if (dnsMode != null && dnsMode != Libbox.DNSModeDisabled) {
                for (dns in options.dnsServerAddress.toList()) {
                    builder.addDnsServer(dns)
                }
            }
            val v4Routes = options.inet4RouteAddress.toList().ifEmpty { options.inet4RouteRange.toList() }
            if (v4Routes.isNotEmpty()) {
                for (prefix in v4Routes) builder.addRoute(prefix.address(), prefix.prefix())
            } else if (options.inet4Address.toList().isNotEmpty()) {
                builder.addRoute("0.0.0.0", 0)
            }
            val v6Routes = options.inet6RouteAddress.toList().ifEmpty { options.inet6RouteRange.toList() }
            if (v6Routes.isNotEmpty()) {
                for (prefix in v6Routes) builder.addRoute(prefix.address(), prefix.prefix())
            } else if (options.inet6Address.toList().isNotEmpty()) {
                builder.addRoute("::", 0)
            }
            for (pkg in options.includePackage.toList()) {
                try {
                    builder.addAllowedApplication(pkg)
                } catch (_: PackageManager.NameNotFoundException) {
                }
            }
            for (pkg in options.excludePackage.toList()) {
                try {
                    builder.addDisallowedApplication(pkg)
                } catch (_: PackageManager.NameNotFoundException) {
                }
            }
            applyAppSplit(builder)
        }

        runCatching { tunPfd?.close() }
        tunPfd = null
        val pfd = builder.establish() ?: error("android: Builder.establish returned null")
        tunPfd = pfd
        Log.i(TAG, "TUN established fd=${pfd.fd}")
        return pfd.fd
    }

    private fun applyAppSplit(builder: Builder) {
        val prefs = getSharedPreferences(PREFS_NAME, MODE_PRIVATE)
        val mode = prefs.getString(KEY_APP_SPLIT_MODE, "off") ?: "off"
        val packages = prefs.getStringSet(KEY_APP_SPLIT_PACKAGES, emptySet())?.toList().orEmpty()
        if (mode == "off" || packages.isEmpty()) return
        for (pkg in packages) {
            runCatching {
                if (mode == "only") {
                    builder.addAllowedApplication(pkg)
                } else if (mode == "exclude") {
                    builder.addDisallowedApplication(pkg)
                }
            }.onFailure { Log.w(TAG, "app split skip $pkg: ${it.message}") }
        }
        Log.i(TAG, "app split applied mode=$mode packages=${packages.size}")
    }

    override fun findConnectionOwner(
        ipProtocol: Int,
        sourceAddress: String,
        sourcePort: Int,
        destinationAddress: String,
        destinationPort: Int,
    ): ConnectionOwner {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val cm = getSystemService(ConnectivityManager::class.java)
            val uid = cm.getConnectionOwnerUid(
                ipProtocol,
                InetSocketAddress(sourceAddress, sourcePort),
                InetSocketAddress(destinationAddress, destinationPort),
            )
            if (uid == android.os.Process.INVALID_UID) error("android: connection owner not found")
            return ConnectionOwner().apply {
                userId = uid
                userName = ""
            }
        }
        error("android: connection owner lookup needs API 29+")
    }

    override fun startDefaultInterfaceMonitor(listener: InterfaceUpdateListener?) {
        Log.i(TAG, "startDefaultInterfaceMonitor")
        if (listener == null) return
        defaultListener = listener
        updateDefaultInterface(listener)
        registerNetworkMonitor()
    }

    override fun closeDefaultInterfaceMonitor(listener: InterfaceUpdateListener?) {
        if (defaultListener === listener) {
            defaultListener = null
            unregisterNetworkMonitor()
        }
    }

    private fun registerNetworkMonitor() {
        if (networkCallback != null) return
        val cm = getSystemService(ConnectivityManager::class.java) ?: return
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = onPhysicalNetworkChanged()
            override fun onLinkPropertiesChanged(network: Network, linkProperties: LinkProperties) =
                onPhysicalNetworkChanged()
            override fun onLost(network: Network) = onPhysicalNetworkChanged()
        }
        val request = NetworkRequest.Builder()
            .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            .build()
        runCatching {
            cm.registerNetworkCallback(request, callback)
            networkCallback = callback
            Log.i(TAG, "network monitor registered")
        }.onFailure { Log.w(TAG, "network monitor registration failed: ${it.message}") }
    }

    private fun unregisterNetworkMonitor() {
        val callback = networkCallback ?: return
        networkCallback = null
        runCatching {
            getSystemService(ConnectivityManager::class.java)?.unregisterNetworkCallback(callback)
        }
    }

    private fun onPhysicalNetworkChanged() {
        val listener = defaultListener
        if (listener != null) updateDefaultInterface(listener)
        if (!active) return
        val servers = physicalDnsServers()
        val signature = dnsSignature(servers)
        if (signature.isEmpty() || signature == currentDnsSignature) return
        synchronized(dnsReloadLock) {
            if (!active || commandServer == null || dnsReloading) return
            val configFile = File(filesDir, CONFIG_FILE)
            if (!configFile.isFile) return
            val original = runCatching { configFile.bufferedReader().use { it.readText() } }.getOrNull() ?: return
            val patched = applyRuleDir(patchLocalDnsConfig(original, servers))
            if (patched == currentConfigWithDns) {
                currentDnsSignature = signature
                return
            }
            val server = commandServer ?: return
            dnsReloading = true
            Thread({
                try {
                    Log.i(TAG, "physical DNS changed -> reloading libbox (${servers.mapNotNull { it.hostAddress }.joinToString(",")})")
                    server.startOrReloadService(patched, OverrideOptions())
                    synchronized(dnsReloadLock) {
                        currentConfigWithDns = patched
                        currentDnsSignature = signature
                    }
                    Log.i(TAG, "libbox reloaded with refreshed physical DNS")
                } catch (e: Exception) {
                    Log.w(TAG, "libbox reload after DNS change failed: ${e.message}")
                } finally {
                    dnsReloading = false
                }
            }, "EasyNetVpnDnsReload").start()
        }
    }

    private fun physicalNetwork(cm: ConnectivityManager): Network? {
        val active = cm.activeNetwork
        val activeCaps = active?.let { cm.getNetworkCapabilities(it) }
        if (active != null && activeCaps != null &&
            activeCaps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) &&
            !activeCaps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)
        ) {
            return active
        }
        return cm.allNetworks.firstOrNull { network ->
            val caps = cm.getNetworkCapabilities(network) ?: return@firstOrNull false
            caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) &&
                !caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)
        }
    }

    private fun updateDefaultInterface(listener: InterfaceUpdateListener) {
        try {
            val cm = getSystemService(ConnectivityManager::class.java)
            val network = physicalNetwork(cm) ?: return
            val lp = cm.getLinkProperties(network) ?: return
            val name = lp.interfaceName ?: return
            val jni = JavaNetworkInterface.getByName(name) ?: return
            val caps = cm.getNetworkCapabilities(network)
            val expensive = caps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) == false
            Log.i(TAG, "default interface: $name index=${jni.index} expensive=$expensive")
            listener.updateDefaultInterface(name, jni.index, expensive, false)
        } catch (e: Exception) {
            Log.w(TAG, "updateDefaultInterface failed: ${e.message}")
        }
    }

    override fun getInterfaces(): NetworkInterfaceIterator {
        val cm = getSystemService(ConnectivityManager::class.java)
        val result = mutableListOf<LibboxNetworkInterface>()
        for (network in cm.allNetworks) {
            val lp = cm.getLinkProperties(network) ?: continue
            val caps = cm.getNetworkCapabilities(network) ?: continue
            val name = lp.interfaceName ?: continue
            val jni = JavaNetworkInterface.getByName(name) ?: continue
            val iface = LibboxNetworkInterface()
            iface.name = name
            iface.index = jni.index
            iface.mtu = runCatching { jni.mtu }.getOrDefault(1500)
            iface.addresses = StringArray(
                jni.interfaceAddresses.map { ifaceAddress ->
                    val address = ifaceAddress.address
                    val host = if (address is Inet6Address) {
                        Inet6Address.getByAddress(address.address).hostAddress
                    } else {
                        address.hostAddress
                    }
                    "$host/${ifaceAddress.networkPrefixLength}"
                }.iterator(),
            )
            iface.dnsServer = StringArray(lp.dnsServers.mapNotNull { it.hostAddress }.iterator())
            iface.gateway = StringArray(
                lp.routes
                    .filter { it.destination.prefixLength == 0 }
                    .mapNotNull { it.gateway }
                    .filterNot { it.isAnyLocalAddress }
                    .mapNotNull { it.hostAddress }
                    .iterator(),
            )
            iface.type = when {
                caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> Libbox.InterfaceTypeWIFI
                caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> Libbox.InterfaceTypeCellular
                caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> Libbox.InterfaceTypeEthernet
                else -> Libbox.InterfaceTypeOther
            }
            var flags = 0
            if (caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)) {
                flags = OsConstants.IFF_UP or OsConstants.IFF_RUNNING
            }
            if (jni.isLoopback) flags = flags or OsConstants.IFF_LOOPBACK
            if (jni.isPointToPoint) flags = flags or OsConstants.IFF_POINTOPOINT
            if (jni.supportsMulticast()) flags = flags or OsConstants.IFF_MULTICAST
            iface.flags = flags
            iface.metered = !caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
            result.add(iface)
        }
        return InterfaceArray(result.iterator())
    }

    override fun localDNSTransport(): LocalDNSTransport? = null

    private fun rulesDir(): File = File(File(filesDir, "libbox"), "rules").apply { mkdirs() }

    private fun applyRuleDir(config: String): String =
        config.replace(RULE_DIR_PLACEHOLDER, rulesDir().absolutePath)

    /**
     * Writes prefetched rule-set bytes passed by the app host into the
     * extension's private working directory. The config references the files
     * through RULE_DIR_PLACEHOLDER, which applyRuleDir replaces here.
     */
    private fun materializeRuleSets() {
        val dir = rulesDir()
        val raw = runCatching {
            File(filesDir, RULES_FILE).takeIf { it.isFile }?.readText()
        }.getOrNull() ?: return
        val map = runCatching { JSONObject(raw) }.getOrNull() ?: return
        var count = 0
        for (tag in map.keys()) {
            if (!Regex("^[A-Za-z0-9_-]{1,64}$").matches(tag)) continue
            val encoded = map.optString(tag, "")
            val bytes = runCatching { Base64.decode(encoded, Base64.NO_WRAP) }.getOrNull() ?: continue
            if (bytes.isEmpty()) continue
            runCatching {
                val file = File(dir, "$tag.srs")
                file.writeBytes(bytes)
                file.setReadable(false, false)
                file.setWritable(false, false)
                file.setExecutable(false, false)
                file.setReadable(true, true)
                file.setWritable(true, true)
                count++
            }.onFailure { Log.w(TAG, "rule-set cache write failed for $tag: ${it.message}") }
        }
        Log.i(TAG, "materialized $count rule set(s) for libbox")
    }

    /**
     * Android has no /etc/resolv.conf for libbox's Go resolver. Replace any
     * "local" DNS server entry with the physical network's DNS address so
     * remote rule-sets resolve before TUN starts and split CN-domain DNS works.
     */
    private fun patchLocalDnsConfig(
        config: String,
        servers: List<InetAddress> = physicalDnsServers(),
    ): String {
        val dnsServer = servers.firstOrNull { it is Inet4Address } ?: servers.firstOrNull() ?: return config
        return try {
            val root = JSONObject(config)
            val dns = root.optJSONObject("dns") ?: return config
            val dnsServers = dns.optJSONArray("servers") ?: return config
            var changed = false
            for (index in 0 until dnsServers.length()) {
                val entry = dnsServers.optJSONObject(index) ?: continue
                if (entry.optString("type") == "local") {
                    entry.put("type", "udp")
                    entry.put("server", dnsServer.hostAddress ?: return config)
                    entry.put("server_port", 53)
                    entry.remove("detour")
                    entry.remove("domain_resolver")
                    changed = true
                }
            }
            if (changed) {
                Log.i(TAG, "patched local DNS server -> ${dnsServer.hostAddress}")
                root.toString()
            } else {
                config
            }
        } catch (_: Throwable) {
            config
        }
    }

    private fun dnsSignature(servers: List<InetAddress>): String =
        servers.mapNotNull { it.hostAddress }.sorted().joinToString(",")

    private fun physicalDnsServers(): List<InetAddress> {
        val cm = getSystemService(ConnectivityManager::class.java) ?: return emptyList()
        val seen = LinkedHashSet<String>()
        val result = ArrayList<InetAddress>()
        for (network in cm.allNetworks) {
            val caps = cm.getNetworkCapabilities(network) ?: continue
            if (!caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)) continue
            if (caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) continue
            val lp = cm.getLinkProperties(network) ?: continue
            for (dns in lp.dnsServers) {
                if (dns.isAnyLocalAddress || dns.isLoopbackAddress || dns.isLinkLocalAddress) continue
                val host = dns.hostAddress ?: continue
                if (seen.add(host)) result.add(dns)
            }
        }
        return result
    }

    override fun underNetworkExtension(): Boolean = false

    override fun includeAllNetworks(): Boolean = false

    override fun clearDNSCache() {}

    override fun readWIFIState(): WIFIState? = null

    override fun sendNotification(notification: Notification?) {}

    override fun cancelNotification(identifier: String?, typeID: Int) {}

    override fun startNeighborMonitor(listener: NeighborUpdateListener?) {}

    override fun closeNeighborMonitor(listener: NeighborUpdateListener?) {}

    override fun registerMyInterface(name: String?) {}

    override fun usePlatformShell(): Boolean = false

    override fun checkPlatformShell() {}

    override fun openShellSession(
        user: PlatformUser?,
        command: String?,
        environ: StringIterator?,
        term: String?,
        rows: Int,
        cols: Int,
    ): ShellSession = throw UnsupportedOperationException("shell is not supported in this spike")

    override fun lookupUser(username: String?): PlatformUser =
        throw UnsupportedOperationException("lookupUser is not supported in this spike")

    override fun lookupSFTPServer(): String =
        throw UnsupportedOperationException("SFTP is not supported in this spike")

    override fun readSystemSSHHostKey(): String =
        throw UnsupportedOperationException("SSH is not supported in this spike")

    override fun tailscaleHostname(): String = "android-easynet"

    override fun usePlatformBridge(): Boolean = false

    override fun createBridge(options: BridgeOptions?): BridgeSession =
        throw UnsupportedOperationException("bridge is not supported in this spike")

    // ---- CommandServerHandler ----

    override fun serviceStop() {
        Log.i(TAG, "libbox requested service stop")
    }

    override fun serviceReload() {
        Log.i(TAG, "libbox requested service reload")
    }

    override fun getSystemProxyStatus(): SystemProxyStatus =
        SystemProxyStatus().apply {
            available = false
            enabled = false
        }

    override fun setSystemProxyEnabled(enabled: Boolean) {}

    override fun triggerNativeCrash() {}

    override fun writeDebugMessage(message: String?) {
        Log.d(TAG, "libbox: $message")
    }

    override fun connectSSHAgent(): Int = 0

    // ---- helpers ----

    private fun RoutePrefixIterator.toList(): List<RoutePrefix> {
        val out = mutableListOf<RoutePrefix>()
        while (hasNext()) out.add(next())
        return out
    }

    private fun StringIterator.toList(): List<String> {
        val out = mutableListOf<String>()
        while (hasNext()) out.add(next())
        return out
    }

    private class StringArray(private val iterator: Iterator<String>) : StringIterator {
        override fun hasNext(): Boolean = iterator.hasNext()

        override fun next(): String = iterator.next()

        override fun len(): Int = 0
    }

    private class InterfaceArray(
        private val iterator: Iterator<LibboxNetworkInterface>,
    ) : NetworkInterfaceIterator {
        override fun hasNext(): Boolean = iterator.hasNext()

        override fun next(): LibboxNetworkInterface = iterator.next()
    }

    companion object {
        private const val TAG = "EasyNetVpnService"
        private const val CONFIG_FILE = "vpn-config.json"
        private const val RULES_FILE = "vpn-rules.json"
        private const val RULE_DIR_PLACEHOLDER = "__EASYNET_RULES_DIR__"
        private const val CHANNEL_ID = "easynet_vpn"
        private const val NOTIFICATION_ID = 4201
        const val ACTION_START = "com.easynet.android.action.START"
        const val ACTION_STOP = "com.easynet.android.action.STOP"
        const val ACTION_CONNECT = "com.easynet.android.action.CONNECT"
        const val ACTION_DISCONNECT = "com.easynet.android.action.DISCONNECT"
        const val ACTION_TOGGLE = "com.easynet.android.action.TOGGLE"
        const val PREFS_NAME = "easynet"
        const val KEY_LAST_SERVER = "last_server"
        const val KEY_APP_SPLIT_MODE = "app_split_mode"
        const val KEY_APP_SPLIT_PACKAGES = "app_split_packages"

        @Volatile
        var active: Boolean = false

        @Volatile
        var starting: Boolean = false

        @Volatile
        var lastError: String = ""

        private val trafficLock = Any()

        @Volatile
        private var trafficHandler: TrafficHandler? = null

        fun trafficSnapshot(): Map<String, Any?> {
            val handler = synchronized(trafficLock) { trafficHandler }
            if (!active || handler == null) {
                return mapOf(
                    "available" to false,
                    "uplink" to 0L,
                    "downlink" to 0L,
                    "uplink_total" to 0L,
                    "downlink_total" to 0L,
                )
            }
            return mapOf(
                "available" to handler.available,
                "uplink" to handler.uplink,
                "downlink" to handler.downlink,
                "uplink_total" to handler.uplinkTotal,
                "downlink_total" to handler.downlinkTotal,
            )
        }
    }
}
