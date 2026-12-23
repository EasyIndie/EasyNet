import Foundation
import NetworkExtension

/// Drives the real Packet Tunnel extension through NETunnelProviderManager.
final class SystemVPNController: NSObject, VPNControlling, @unchecked Sendable {
    let hostName: String
    var onStatusChange: (() -> Void)?
    private(set) var status: String = VPNTunnelContract.disconnected
    private(set) var detail: String = "VPN idle"
    private(set) var serverID: String?
    private var manager: NETunnelProviderManager?
    private var observer: NSObjectProtocol?
    private var loadTask: Task<Void, Never>?

    init(hostName: String) {
        self.hostName = hostName
        super.init()
        observer = NotificationCenter.default.addObserver(
            forName: .NEVPNStatusDidChange,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            self?.refreshFromManager()
        }
        loadTask = Task { [weak self] in
            guard let controller = self else { return }
            await controller.loadManager()
            await MainActor.run {
                controller.refreshFromManager()
            }
        }
    }

    private func ensureLoaded() async {
        await loadTask?.value
    }

    deinit {
        if let observer {
            NotificationCenter.default.removeObserver(observer)
        }
    }

    private func loadManager() async {
        do {
            let managers = try await NETunnelProviderManager.loadAllFromPreferences()
            if let existing = managers.first(where: {
                ($0.protocolConfiguration as? NETunnelProviderProtocol)?.providerBundleIdentifier
                    == VPNTunnelContract.providerBundleID
            }) {
                manager = existing
                if let proto = existing.protocolConfiguration as? NETunnelProviderProtocol,
                   let server = proto.providerConfiguration?[VPNTunnelContract.serverKey] as? String
                {
                    serverID = server
                }
            } else {
                manager = NETunnelProviderManager()
            }
        } catch {
            detail = "load preferences failed: \(error.localizedDescription)"
        }
    }

    private func ensureManager() async throws -> NETunnelProviderManager {
        if manager == nil {
            await loadManager()
        }
        guard let manager else {
            throw NSError(domain: "EasyNet", code: 11, userInfo: [
                NSLocalizedDescriptionKey: "cannot create VPN manager",
            ])
        }
        return manager
    }

    private func computeStatus() -> (String, String) {
        guard let manager else {
            return (VPNTunnelContract.disconnected, "VPN manager not loaded")
        }
        switch manager.connection.status {
        case .connected:
            return (VPNTunnelContract.connected, "Packet Tunnel connected")
        case .connecting, .reasserting:
            return ("connecting", "Packet Tunnel connecting")
        case .disconnecting:
            return ("disconnecting", "Packet Tunnel disconnecting")
        case .disconnected, .invalid:
            return (VPNTunnelContract.disconnected, "Packet Tunnel disconnected")
        @unknown default:
            return (VPNTunnelContract.disconnected, "unknown VPN status")
        }
    }

    private func refreshFromManager() {
        let (newStatus, newDetail) = computeStatus()
        let changed = newStatus != status || newDetail != detail
        status = newStatus
        detail = newDetail
        guard changed else { return }
        NSLog("EasyNetVPN status=\(status) detail=\(detail)")
        DispatchQueue.main.async { [weak self] in
            self?.onStatusChange?()
        }
    }

    func payload() -> [String: Any] {
        [
            VPNTunnelContract.statusKey: status,
            VPNTunnelContract.modeKey: "tun",
            VPNTunnelContract.hostKey: hostName,
            VPNTunnelContract.detailKey: detail,
            VPNTunnelContract.serverKey: serverID ?? NSNull(),
        ]
    }

    func refreshPayload() -> [String: Any] {
        refreshFromManager()
        return payload()
    }

    func start(config: String, server: String, ruleSets: [String: String]) async -> [String: Any] {
        await ensureLoaded()
        do {
            let manager = try await ensureManager()
            let onDemandEnabled = manager.isOnDemandEnabled
            let onDemandRules = manager.onDemandRules
            // Only one tunnel can be active: when switching servers (or
            // reconnecting), stop the previous tunnel and wait for it to go
            // down before installing the new configuration.
            let connection = manager.connection
            if connection.status != .disconnected && connection.status != .invalid {
                connection.stopVPNTunnel()
                let deadline = Date().addingTimeInterval(5)
                while Date() < deadline {
                    let current = connection.status
                    if current == .disconnected || current == .invalid { break }
                    try? await Task.sleep(nanoseconds: 100_000_000)
                }
                if connection.status != .disconnected && connection.status != .invalid {
                    status = "error"
                    detail = "could not stop the previous VPN connection before switching servers"
                    serverID = nil
                    return payload()
                }
                serverID = nil
            }
            let proto = NETunnelProviderProtocol()
            proto.providerBundleIdentifier = VPNTunnelContract.providerBundleID
            proto.serverAddress = "EasyNet"
            proto.providerConfiguration = [
                "configContent": config,
                VPNTunnelContract.serverKey: server,
                "ruleSets": ruleSets,
            ]
            manager.protocolConfiguration = proto
            manager.localizedDescription = "EasyNet"
            manager.isEnabled = true
            manager.isOnDemandEnabled = onDemandEnabled
            if onDemandEnabled {
                manager.onDemandRules = (onDemandRules?.isEmpty == false)
                    ? onDemandRules
                    : [NEOnDemandRuleConnect()]
            }
            try await manager.saveToPreferences()
            try await manager.loadFromPreferences()
            self.manager = manager
            self.serverID = server
            try manager.connection.startVPNTunnel()
            detail = "startVPNTunnel called"
        } catch {
            status = "error"
            detail = error.localizedDescription
            serverID = nil
            NSLog("EasyNetVPN start_error=\(error.localizedDescription)")
            return payload()
        }
        return refreshPayload()
    }

    func stop() async -> [String: Any] {
        await ensureLoaded()
        manager?.connection.stopVPNTunnel()
        serverID = nil
        detail = "stopVPNTunnel called"
        return refreshPayload()
    }

    func onDemand() async -> [String: Any] {
        await ensureLoaded()
        let enabled = manager?.isOnDemandEnabled ?? false
        return ["supported": true, "enabled": enabled]
    }

    func setOnDemand(_ enabled: Bool) async throws -> [String: Any] {
        await ensureLoaded()
        guard let manager,
              let proto = manager.protocolConfiguration as? NETunnelProviderProtocol,
              proto.providerBundleIdentifier == VPNTunnelContract.providerBundleID
        else {
            throw NSError(domain: "EasyNet", code: 21, userInfo: [
                NSLocalizedDescriptionKey: "请先连接一次以保存 VPN 配置，然后开启按需连接",
            ])
        }
        manager.isOnDemandEnabled = enabled
        manager.onDemandRules = enabled ? [NEOnDemandRuleConnect()] : nil
        try await manager.saveToPreferences()
        try await manager.loadFromPreferences()
        self.manager = manager
        return ["supported": true, "enabled": manager.isOnDemandEnabled]
    }

    func connectLast() async throws -> [String: Any] {
        await ensureLoaded()
        guard let server = serverID, !server.isEmpty else {
            throw NSError(domain: "EasyNet", code: 30, userInfo: [
                NSLocalizedDescriptionKey: "请先在 EasyNet 中连接一次，再使用快捷指令",
            ])
        }
        let prepared = try await CoreBridge.shared.callAsync("vpn.prepare", ["id": server])
        guard let config = prepared["config"] as? String, !config.isEmpty else {
            throw NSError(domain: "EasyNet", code: 31, userInfo: [
                NSLocalizedDescriptionKey: "EasyNet core returned an empty VPN config",
            ])
        }
        let ruleSets = prepared["rule_sets"] as? [String: String] ?? [:]
        let payload = await start(config: config, server: server, ruleSets: ruleSets)
        if (payload[VPNTunnelContract.statusKey] as? String) == VPNTunnelContract.error {
            throw NSError(domain: "EasyNet", code: 32, userInfo: [
                NSLocalizedDescriptionKey: payload[VPNTunnelContract.detailKey] as? String ?? "无法连接 EasyNet",
            ])
        }
        return payload
    }

    func disconnectStored() async -> [String: Any] {
        await ensureLoaded()
        return await stop()
    }

    func traffic() async -> [String: Any] {
        let unavailable: [String: Any] = [
            "available": false,
            "uplink": 0,
            "downlink": 0,
            "uplink_total": 0,
            "downlink_total": 0,
        ]
        guard let manager,
              let session = manager.connection as? NETunnelProviderSession,
              status == VPNTunnelContract.connected
        else {
            return unavailable
        }
        return await withCheckedContinuation { continuation in
            do {
                try session.sendProviderMessage(Data("traffic".utf8)) { response in
                    if let response,
                       let object = try? JSONSerialization.jsonObject(with: response) as? [String: Any]
                    {
                        continuation.resume(returning: object)
                    } else {
                        continuation.resume(returning: unavailable)
                    }
                }
            } catch {
                continuation.resume(returning: unavailable)
            }
        }
    }

#if DEBUG
    func stopAllVPNManagersForDebug() async -> [String: Any] {
        var results: [[String: Any]] = []
        do {
            let managers = try await NETunnelProviderManager.loadAllFromPreferences()
            for manager in managers {
                guard let proto = manager.protocolConfiguration as? NETunnelProviderProtocol,
                      proto.providerBundleIdentifier == VPNTunnelContract.providerBundleID
                else { continue }
                let before = manager.connection.status.rawValue
                manager.isOnDemandEnabled = false
                manager.onDemandRules = nil
                try? await manager.saveToPreferences()
                manager.connection.stopVPNTunnel()
                results.append([
                    "server": proto.providerConfiguration?[VPNTunnelContract.serverKey] as? String ?? "",
                    "before": before,
                    "after": manager.connection.status.rawValue,
                ])
            }
        } catch {
            return ["error": error.localizedDescription]
        }
        return ["count": results.count, "managers": results]
    }
#endif
}
