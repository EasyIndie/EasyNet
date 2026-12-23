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
        Task { [weak self] in
            guard let controller = self else { return }
            await controller.loadManager()
            await MainActor.run {
                controller.refreshFromManager()
            }
        }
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
        do {
            let manager = try await ensureManager()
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
        manager?.connection.stopVPNTunnel()
        serverID = nil
        detail = "stopVPNTunnel called"
        return refreshPayload()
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
}
