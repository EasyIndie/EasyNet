import Foundation
import Libbox
import Network
@preconcurrency import NetworkExtension
import os

final class PacketTunnelProvider: NEPacketTunnelProvider,
    LibboxPlatformInterfaceProtocol,
    LibboxCommandServerHandlerProtocol,
    LibboxCommandClientHandlerProtocol
{
    private let log = Logger(
        subsystem: Bundle.main.bundleIdentifier ?? "com.easynet.apple.tunnel",
        category: "tunnel"
    )
    private var commandServer: LibboxCommandServer?
    private var commandClient: LibboxCommandClient?
    private let trafficLock = NSLock()
    private var trafficAvailable = false
    private var trafficUplink: Int64 = 0
    private var trafficDownlink: Int64 = 0
    private var trafficUplinkTotal: Int64 = 0
    private var trafficDownlinkTotal: Int64 = 0
    private var networkSettings: NEPacketTunnelNetworkSettings?
    private var pathMonitor: NWPathMonitor?
    private var lastNetworkPath: String = ""
    private var lastNetworkRefresh: TimeInterval = 0

    private static let maxLogBytes = 256 * 1024
    private static let logQueue = DispatchQueue(label: "com.easynet.app.tunnel.log", qos: .utility)

    private func extLog(_ message: String) {
        NSLog("EasyNetTunnel %@", message)
        #if os(iOS)
        let line = "\(Date().timeIntervalSince1970) \(message)\n"
        guard let data = line.data(using: .utf8) else { return }
        Self.logQueue.async {
            let fm = FileManager.default
            guard let docs = fm.urls(for: .documentDirectory, in: .userDomainMask).first else { return }
            let url = docs.appendingPathComponent("EasyNetTunnel.log")
            if let attrs = try? fm.attributesOfItem(atPath: url.path),
               let size = attrs[.size] as? NSNumber,
               size.intValue + data.count > Self.maxLogBytes
            {
                try? fm.removeItem(at: url)
            }
            if fm.fileExists(atPath: url.path), let handle = try? FileHandle(forWritingTo: url) {
                _ = try? handle.seekToEnd()
                try? handle.write(contentsOf: data)
                try? handle.close()
            } else {
                try? data.write(to: url, options: [.atomic])
                var values = URLResourceValues()
                values.isExcludedFromBackup = true
                var mutableURL = url
                try? mutableURL.setResourceValues(values)
                try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
            }
        }
        #endif
    }

    override func startTunnel(
        options: [String: NSObject]?,
        completionHandler: @escaping (Error?) -> Void
    ) {
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            self?.startTunnelBackground(options: options, completionHandler: completionHandler)
        }
    }

    private func startTunnelBackground(
        options: [String: NSObject]?,
        completionHandler: @escaping (Error?) -> Void
    ) {
        extLog("startTunnel")
        guard let config = tunnelConfig(options: options) else {
            extLog("missing configContent")
            completionHandler(NSError(domain: "EasyNet", code: 10, userInfo: [
                NSLocalizedDescriptionKey: "missing configContent in tunnel options",
            ]))
            return
        }
        do {
            let effectiveConfig = try materializeRuleSets(config)
            let fm = FileManager.default
            // Keep command.sock under the short container tmp path: the full
            // Application Support path exceeds macOS's 104-byte sun_path limit.
            var tmp = NSTemporaryDirectory()
            if tmp.hasPrefix("/private/") {
                tmp.removeFirst("/private".count)
            }
            if !tmp.hasSuffix("/") {
                tmp += "/"
            }
            let working = (tmp as NSString).appendingPathComponent("working")
            try fm.createDirectory(atPath: working, withIntermediateDirectories: true)

            let setupOptions = LibboxSetupOptions()
            setupOptions.basePath = tmp
            setupOptions.workingPath = working
            setupOptions.tempPath = tmp
            setupOptions.crashReportSource = "NetworkExtension"
            setupOptions.logMaxLines = 500
            setupOptions.debug = false
            setupOptions.oomKillerEnabled = false
            setupOptions.oomKillerDisabled = true
            var setupError: NSError?
            if !LibboxSetup(setupOptions, &setupError) {
                throw setupError ?? NSError(domain: "EasyNet", code: 11, userInfo: [
                    NSLocalizedDescriptionKey: "libbox setup failed",
                ])
            }
            extLog("libbox setup ok base=\(tmp)")

            var serverError: NSError?
            guard let server = LibboxNewCommandServer(self, self, &serverError) else {
                throw serverError ?? NSError(domain: "EasyNet", code: 12, userInfo: [
                    NSLocalizedDescriptionKey: "cannot create command server",
                ])
            }
            try server.start()
            extLog("command server started")
            let override = LibboxOverrideOptions()
            override.autoRedirect = false
            try server.startOrReloadService(effectiveConfig, options: override)
            commandServer = server
            startTrafficClient()
            extLog("libbox started")
            completionHandler(nil)
        } catch {
            extLog("start failed: \(error)")
            completionHandler(error)
        }
    }

    private func materializeRuleSets(_ config: String) throws -> String {
        let placeholder = "__EASYNET_RULES_DIR__"
        guard config.contains(placeholder) else { return config }
        guard let proto = protocolConfiguration as? NETunnelProviderProtocol,
              let ruleSets = proto.providerConfiguration?["ruleSets"] as? [String: String],
              !ruleSets.isEmpty
        else {
            throw NSError(domain: "EasyNet", code: 13, userInfo: [
                NSLocalizedDescriptionKey: "missing embedded rule sets for placeholder config",
            ])
        }
        var tmp = NSTemporaryDirectory()
        if tmp.hasPrefix("/private/") {
            tmp.removeFirst("/private".count)
        }
        if !tmp.hasSuffix("/") {
            tmp += "/"
        }
        let rulesDir = (tmp as NSString).appendingPathComponent("rules")
        let fm = FileManager.default
        try? fm.removeItem(atPath: rulesDir)
        try fm.createDirectory(
            atPath: rulesDir,
            withIntermediateDirectories: true,
            attributes: [.posixPermissions: 0o700]
        )
        for (tag, encoded) in ruleSets {
            guard tag.range(of: "^[A-Za-z0-9_-]{1,64}$", options: .regularExpression) != nil,
                  let data = Data(base64Encoded: encoded),
                  !data.isEmpty
            else {
                throw NSError(domain: "EasyNet", code: 14, userInfo: [
                    NSLocalizedDescriptionKey: "invalid embedded rule set \(tag)",
                ])
            }
            let path = (rulesDir as NSString).appendingPathComponent("\(tag).srs")
            try data.write(to: URL(fileURLWithPath: path), options: [.atomic])
            try fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: path)
        }
        extLog("materialized \(ruleSets.count) rule set(s)")
        return config.replacingOccurrences(of: placeholder, with: rulesDir)
    }

    private func tunnelConfig(options: [String: NSObject]?) -> String? {
        if let proto = protocolConfiguration as? NETunnelProviderProtocol,
           let config = proto.providerConfiguration?["configContent"] as? String,
           !config.isEmpty
        {
            return config
        }
        if let config = options?["configContent"] as? String, !config.isEmpty {
            return config
        }
        return nil
    }

    override func stopTunnel(
        with reason: NEProviderStopReason,
        completionHandler: @escaping () -> Void
    ) {
        stopTrafficClient()
        try? commandServer?.closeService()
        commandServer?.close()
        commandServer = nil
        pathMonitor?.cancel()
        pathMonitor = nil
        networkSettings = nil
        log.info("libbox stopped")
        completionHandler()
    }

    override func handleAppMessage(_ messageData: Data, completionHandler: ((Data?) -> Void)?) {
        if let request = String(data: messageData, encoding: .utf8)?
            .trimmingCharacters(in: .whitespacesAndNewlines), request == "traffic"
        {
            completionHandler?(trafficResponseData())
            return
        }
        completionHandler?(messageData)
    }

    private func startTrafficClient() {
        stopTrafficClient()
        let options = LibboxCommandClientOptions()
        options.statusInterval = 1_000_000_000
        options.addCommand(LibboxCommandStatus)
        guard let client = LibboxNewCommandClient(self, options) else {
            extLog("traffic client create failed")
            return
        }
        commandClient = client
        DispatchQueue.global(qos: .utility).async { [weak self] in
            do {
                try client.connect()
                self?.extLog("traffic client connected")
            } catch {
                self?.extLog("traffic client failed: \(error)")
            }
        }
    }

    private func stopTrafficClient() {
        try? commandClient?.disconnect()
        commandClient = nil
        trafficLock.lock()
        trafficAvailable = false
        trafficUplink = 0
        trafficDownlink = 0
        trafficUplinkTotal = 0
        trafficDownlinkTotal = 0
        trafficLock.unlock()
    }

    private func trafficResponseData() -> Data? {
        trafficLock.lock()
        let payload: [String: Any] = [
            "available": trafficAvailable,
            "uplink": NSNumber(value: trafficUplink),
            "downlink": NSNumber(value: trafficDownlink),
            "uplink_total": NSNumber(value: trafficUplinkTotal),
            "downlink_total": NSNumber(value: trafficDownlinkTotal),
        ]
        trafficLock.unlock()
        return try? JSONSerialization.data(withJSONObject: payload)
    }

    // MARK: - LibboxCommandClientHandler

    func clearLogs() {}
    func connected() {}
    func disconnected(_ message: String?) {}
    func initializeClashMode(_ modeList: LibboxStringIteratorProtocol?, currentMode: String?) {}
    func setDefaultLogLevel(_ level: Int32) {}
    func updateClashMode(_ newMode: String?) {}
    func write(_ events: LibboxConnectionEvents?) {}
    func writeGroups(_ message: LibboxOutboundGroupIteratorProtocol?) {}
    func writeLogs(_ messageList: LibboxLogIteratorProtocol?) {}
    func writeOutbounds(_ message: LibboxOutboundGroupItemIteratorProtocol?) {}

    func writeStatus(_ message: LibboxStatusMessage?) {
        guard let message else { return }
        trafficLock.lock()
        trafficAvailable = message.trafficAvailable
        trafficUplink = message.uplink
        trafficDownlink = message.downlink
        trafficUplinkTotal = message.uplinkTotal
        trafficDownlinkTotal = message.downlinkTotal
        trafficLock.unlock()
    }

    override func sleep() async {
        commandServer?.pause()
    }

    override func wake() {
        commandServer?.wake()
    }

    // MARK: - LibboxPlatformInterface

    func openTun(_ options: LibboxTunOptionsProtocol?, ret0_: UnsafeMutablePointer<Int32>?) throws {
        let fd = try runBlocking { [self] in
            try await openTunImpl(options)
        }
        ret0_?.pointee = fd
    }

    private func openTunImpl(_ options: LibboxTunOptionsProtocol?) async throws -> Int32 {
        extLog("openTun called")
        guard let options else {
            throw NSError(domain: "EasyNet", code: 20, userInfo: [
                NSLocalizedDescriptionKey: "missing TunOptions",
            ])
        }
        let settings = NEPacketTunnelNetworkSettings(tunnelRemoteAddress: "127.0.0.1")
        settings.mtu = NSNumber(value: options.getMTU())
        let inet4 = collectRoutes(options.getInet4Address())
        let inet6 = collectRoutes(options.getInet6Address())
        let inet4Addresses = inet4.map { $0.address() }
        let inet4Masks = inet4.map { $0.mask() }
        let inet6Addresses = inet6.map { $0.address() }
        let inet6Prefixes = inet6.map { NSNumber(value: $0.prefix()) }

        if options.getAutoRoute() {
            let ipv4Settings = NEIPv4Settings(addresses: inet4Addresses, subnetMasks: inet4Masks)
            let v4RouteAddress = collectRoutes(options.getInet4RouteAddress())
            let v4RouteRange = collectRoutes(options.getInet4RouteRange())
            let v4Routes = v4RouteAddress.isEmpty ? v4RouteRange : v4RouteAddress
            if v4Routes.isEmpty {
                ipv4Settings.includedRoutes = inet4Addresses.isEmpty ? [] : [NEIPv4Route.default()]
            } else {
                ipv4Settings.includedRoutes = v4Routes.map {
                    NEIPv4Route(destinationAddress: $0.address(), subnetMask: $0.mask())
                }
            }
            ipv4Settings.excludedRoutes = collectRoutes(options.getInet4RouteExcludeAddress()).map {
                NEIPv4Route(destinationAddress: $0.address(), subnetMask: $0.mask())
            }
            settings.ipv4Settings = ipv4Settings

            let ipv6Settings = NEIPv6Settings(addresses: inet6Addresses, networkPrefixLengths: inet6Prefixes)
            let v6RouteAddress = collectRoutes(options.getInet6RouteAddress())
            let v6RouteRange = collectRoutes(options.getInet6RouteRange())
            let v6Routes = v6RouteAddress.isEmpty ? v6RouteRange : v6RouteAddress
            if v6Routes.isEmpty {
                ipv6Settings.includedRoutes = inet6Addresses.isEmpty ? [] : [NEIPv6Route.default()]
            } else {
                ipv6Settings.includedRoutes = v6Routes.map {
                    NEIPv6Route(destinationAddress: $0.address(), networkPrefixLength: NSNumber(value: $0.prefix()))
                }
            }
            ipv6Settings.excludedRoutes = collectRoutes(options.getInet6RouteExcludeAddress()).map {
                NEIPv6Route(destinationAddress: $0.address(), networkPrefixLength: NSNumber(value: $0.prefix()))
            }
            settings.ipv6Settings = ipv6Settings

            var dnsServers: [String] = []
            if let mode = options.getDNSMode()?.value, mode != LibboxDNSModeDisabled {
                dnsServers = collectStrings(try options.getDNSServerAddress())
            }
            if !dnsServers.isEmpty {
                settings.dnsSettings = NEDNSSettings(servers: dnsServers)
            }
        } else {
            if !inet4Addresses.isEmpty {
                let ipv4Settings = NEIPv4Settings(addresses: inet4Addresses, subnetMasks: inet4Masks)
                ipv4Settings.includedRoutes = []
                settings.ipv4Settings = ipv4Settings
            }
            if !inet6Addresses.isEmpty {
                settings.ipv6Settings = NEIPv6Settings(addresses: inet6Addresses, networkPrefixLengths: inet6Prefixes)
            }
        }

        networkSettings = settings
        do {
            try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
                DispatchQueue.main.async {
                    self.setTunnelNetworkSettings(settings) { error in
                        if let error {
                            continuation.resume(throwing: error)
                        } else {
                            continuation.resume()
                        }
                    }
                }
            }
        } catch {
            extLog("setTunnelNetworkSettings failed: \(error)")
            throw error
        }

        if let fd = packetFlow.value(forKeyPath: "socket.fileDescriptor") as? Int32 {
            extLog("TUN fd=\(fd) (kvc)")
            return fd
        }
        let tunFd = LibboxGetTunnelFileDescriptor()
        if tunFd != -1 {
            extLog("TUN fd=\(tunFd) (libbox)")
            return tunFd
        }
        extLog("missing TUN fd")
        throw NSError(domain: "EasyNet", code: 21, userInfo: [
            NSLocalizedDescriptionKey: "missing packetFlow socket.fileDescriptor",
        ])
    }

    func usePlatformAutoDetectControl() -> Bool {
        false
    }

    func autoDetectControl(_ fd: Int32) throws {
        // iOS Network Extension owns the tunnel interface; outbound sockets use
        // the system's default interface without protect().
    }

    func underAppStore() -> Bool {
        false
    }

    func findConnectionOwner(
        _ ipProtocol: Int32,
        sourceAddress: String?,
        sourcePort: Int32,
        destinationAddress: String?,
        destinationPort: Int32
    ) throws -> LibboxConnectionOwner {
        throw NSError(domain: "EasyNet", code: 22, userInfo: [
            NSLocalizedDescriptionKey: "connection owner lookup is not supported",
        ])
    }

    func startDefaultInterfaceMonitor(_ listener: LibboxInterfaceUpdateListenerProtocol?) throws {
        guard let listener else { return }
        let monitor = NWPathMonitor()
        pathMonitor = monitor
        monitor.pathUpdateHandler = { [weak self] (path: Network.NWPath) in
            let description = self?.describe(path) ?? ""
            let signature = self?.physicalNetworkSignature(path) ?? ""
            let previous = self?.lastNetworkPath ?? ""
            self?.lastNetworkPath = signature
            listener.updateNetworkPath(description)
            if path.status != .unsatisfied, let iface = path.availableInterfaces.first {
                listener.updateDefaultInterface(
                    iface.name,
                    interfaceIndex: Int32(iface.index),
                    isExpensive: path.isExpensive,
                    isConstrained: path.isConstrained
                )
            } else {
                listener.updateDefaultInterface("", interfaceIndex: -1, isExpensive: false, isConstrained: false)
            }
            // Refresh the system resolver state (and libbox DNS cache) after a
            // physical Wi-Fi/cellular handover. Ignore tunnel interface changes
            // caused by clearDNSCache() reasserting the network settings, or
            // reasserting would retrigger itself in a loop.
            if !previous.isEmpty, previous != signature, path.status == .satisfied {
                let now = Date().timeIntervalSince1970
                if now - (self?.lastNetworkRefresh ?? 0) < 5.0 {
                    return
                }
                self?.lastNetworkRefresh = now
                self?.extLog("network path changed, refreshing DNS settings")
                DispatchQueue.global(qos: .utility).asyncAfter(deadline: .now() + 0.4) { [weak self] in
                    self?.clearDNSCache()
                }
            }
        }
        monitor.start(queue: DispatchQueue.global())
    }

    func closeDefaultInterfaceMonitor(_ listener: LibboxInterfaceUpdateListenerProtocol?) throws {
        pathMonitor?.cancel()
        pathMonitor = nil
        lastNetworkPath = ""
        lastNetworkRefresh = 0
    }

    private func physicalNetworkSignature(_ path: Network.NWPath) -> String {
        let status: String
        switch path.status {
        case .satisfied: status = "satisfied"
        case .unsatisfied: status = "unsatisfied"
        case .requiresConnection: status = "requiresConnection"
        @unknown default: status = "unknown"
        }
        let interfaces = path.availableInterfaces
            .filter { $0.type == .wifi || $0.type == .cellular || $0.type == .wiredEthernet }
            .map { "\($0.name)#\($0.index)/\($0.type)" }
            .joined(separator: ",")
        return "\(status) interfaces=\(interfaces)"
    }

    private func describe(_ path: Network.NWPath) -> String {
        let status: String
        switch path.status {
        case .satisfied: status = "satisfied"
        case .unsatisfied: status = "unsatisfied"
        case .requiresConnection: status = "requiresConnection"
        @unknown default: status = "unknown"
        }
        let interfaces = path.availableInterfaces.map { "\($0.name)#\($0.index)/\($0.type)" }.joined(separator: ",")
        return "\(status) interfaces=\(interfaces) ipv4=\(path.supportsIPv4) ipv6=\(path.supportsIPv6)"
    }

    func getInterfaces() throws -> LibboxNetworkInterfaceIteratorProtocol {
        guard let monitor = pathMonitor else {
            return NetworkInterfaceArray([])
        }
        let path = monitor.currentPath
        if path.status == .unsatisfied {
            return NetworkInterfaceArray([])
        }
        let interfaces: [LibboxNetworkInterface] = path.availableInterfaces.map { iface in
            let item = LibboxNetworkInterface()
            item.index = Int32(iface.index)
            item.mtu = 0
            item.name = iface.name
            item.addresses = StringArray([])
            item.flags = 0
            switch iface.type {
            case .wifi: item.type = LibboxInterfaceTypeWIFI
            case .cellular: item.type = LibboxInterfaceTypeCellular
            case .wiredEthernet: item.type = LibboxInterfaceTypeEthernet
            default: item.type = LibboxInterfaceTypeOther
            }
            item.dnsServer = StringArray([])
            item.gateway = StringArray([])
            item.metered = false
            return item
        }
        return NetworkInterfaceArray(interfaces)
    }

    func localDNSTransport() -> LibboxLocalDNSTransportProtocol? {
        nil
    }

    func underNetworkExtension() -> Bool {
        true
    }

    func includeAllNetworks() -> Bool {
        false
    }

    func clearDNSCache() {
        guard let settings = networkSettings else { return }
        reasserting = true
        setTunnelNetworkSettings(nil) { [weak self] _ in
            self?.setTunnelNetworkSettings(settings) { _ in
                self?.reasserting = false
            }
        }
    }

    func readWIFIState() -> LibboxWIFIState? {
        LibboxWIFIState("", wifiBSSID: "")
    }

    func send(_ notification: LibboxNotification?) throws {}

    func cancelNotification(_ identifier: String?, typeID: Int32) throws {}

    func startNeighborMonitor(_ listener: LibboxNeighborUpdateListenerProtocol?) throws {}

    func closeNeighborMonitor(_ listener: LibboxNeighborUpdateListenerProtocol?) throws {}

    func registerMyInterface(_ name: String?) {}

    func usePlatformShell() -> Bool {
        false
    }

    func checkPlatformShell() throws {}

    func openShellSession(
        _ user: LibboxPlatformUser?,
        command: String?,
        environ: LibboxStringIteratorProtocol?,
        term: String?,
        rows: Int32,
        cols: Int32
    ) throws -> LibboxShellSessionProtocol {
        throw NSError(domain: "EasyNet", code: 23, userInfo: [
            NSLocalizedDescriptionKey: "shell is not supported",
        ])
    }

    func lookupUser(_ username: String?) throws -> LibboxPlatformUser {
        throw NSError(domain: "EasyNet", code: 24, userInfo: [
            NSLocalizedDescriptionKey: "lookupUser is not supported",
        ])
    }

    func lookupSFTPServer(_ error: NSErrorPointer) -> String {
        error?.pointee = NSError(domain: "EasyNet", code: 25, userInfo: [
            NSLocalizedDescriptionKey: "SFTP is not supported",
        ])
        return ""
    }

    func readSystemSSHHostKey(_ error: NSErrorPointer) -> String {
        error?.pointee = NSError(domain: "EasyNet", code: 26, userInfo: [
            NSLocalizedDescriptionKey: "SSH is not supported",
        ])
        return ""
    }

    func tailscaleHostname() -> String {
        "easynet-apple"
    }

    func usePlatformBridge() -> Bool {
        false
    }

    func createBridge(_ options: LibboxBridgeOptions?) throws -> LibboxBridgeSessionProtocol {
        throw NSError(domain: "EasyNet", code: 27, userInfo: [
            NSLocalizedDescriptionKey: "bridge is not supported",
        ])
    }

    // MARK: - LibboxCommandServerHandler

    func serviceStop() throws {
        log.info("libbox requested service stop")
    }

    func serviceReload() throws {
        log.info("libbox requested service reload")
    }

    func getSystemProxyStatus() throws -> LibboxSystemProxyStatus {
        let status = LibboxSystemProxyStatus()
        status.available = false
        status.enabled = false
        return status
    }

    func setSystemProxyEnabled(_ enabled: Bool) throws {}

    func triggerNativeCrash() throws {}

    func writeDebugMessage(_ message: String?) {
        #if DEBUG
        if let message {
            extLog("libbox: \(message)")
        }
        #else
        _ = message
        #endif
    }

    func connectSSHAgent(_ ret0_: UnsafeMutablePointer<Int32>?) throws {
        throw NSError(domain: "EasyNet", code: 28, userInfo: [
            NSLocalizedDescriptionKey: "SSH agent is not supported",
        ])
    }

    // MARK: - helpers

    private func collectRoutes(_ iterator: LibboxRoutePrefixIteratorProtocol?) -> [LibboxRoutePrefix] {
        guard let iterator else { return [] }
        var routes: [LibboxRoutePrefix] = []
        while iterator.hasNext() {
            if let route = iterator.next() {
                routes.append(route)
            }
        }
        return routes
    }

    private func collectStrings(_ iterator: LibboxStringIteratorProtocol?) -> [String] {
        guard let iterator else { return [] }
        var values: [String] = []
        while iterator.hasNext() {
            values.append(iterator.next())
        }
        return values
    }

    private func runBlocking<T>(_ block: @escaping () async throws -> T) throws -> T {
        let semaphore = DispatchSemaphore(value: 0)
        var result: Result<T, Error>?
        Task {
            do {
                result = .success(try await block())
            } catch {
                result = .failure(error)
            }
            semaphore.signal()
        }
        semaphore.wait()
        guard let result else {
            throw NSError(domain: "EasyNet", code: 29, userInfo: [
                NSLocalizedDescriptionKey: "async task produced no result",
            ])
        }
        return try result.get()
    }

    private final class StringArray: NSObject, LibboxStringIteratorProtocol {
        private let values: [String]
        private var index = 0

        init(_ values: [String]) {
            self.values = values
        }

        func hasNext() -> Bool { index < values.count }
        func len() -> Int32 { Int32(values.count) }
        func next() -> String {
            let value = values[index]
            index += 1
            return value
        }
    }

    private final class NetworkInterfaceArray: NSObject, LibboxNetworkInterfaceIteratorProtocol {
        private let values: [LibboxNetworkInterface]
        private var index = 0

        init(_ values: [LibboxNetworkInterface]) {
            self.values = values
        }

        func hasNext() -> Bool { index < values.count }
        func next() -> LibboxNetworkInterface? {
            let value = values[index]
            index += 1
            return value
        }
    }
}
