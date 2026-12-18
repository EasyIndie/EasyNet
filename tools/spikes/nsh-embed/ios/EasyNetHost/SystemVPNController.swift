import Foundation
import NetworkExtension

/// Drives the real Packet Tunnel extension through NETunnelProviderManager.
final class SystemVPNController: NSObject, VPNControlling {
    let hostName: String
    var onStatusChange: (() -> Void)?
    private(set) var status: String = VPNTunnelContract.disconnected
    private(set) var detail: String = "VPN idle"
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
            await self?.loadManager()
            await MainActor.run {
                self?.refreshFromManager()
            }
        }
    }

    deinit {
        if let observer {
            NotificationCenter.default.removeObserver(observer)
        }
    }

    private func loadConfig() throws -> String {
        guard let url = Bundle.main.url(
            forResource: "easynet-config",
            withExtension: "json",
            subdirectory: "nsh"
        ) else {
            throw NSError(domain: "EasyNet", code: 10, userInfo: [
                NSLocalizedDescriptionKey: "missing nsh/easynet-config.json in app bundle",
            ])
        }
        return try String(contentsOf: url, encoding: .utf8)
    }

    private func loadManager() async {
        do {
            let managers = try await NETunnelProviderManager.loadAllFromPreferences()
            if let existing = managers.first(where: {
                ($0.protocolConfiguration as? NETunnelProviderProtocol)?.providerBundleIdentifier
                    == VPNTunnelContract.providerBundleID
            }) {
                manager = existing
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
        print("EASYNET_VPN status=\(status) detail=\(detail)")
        DispatchQueue.main.async { [weak self] in
            self?.onStatusChange?()
        }
    }

    func payload() -> [String: Any] {
        [
            VPNTunnelContract.statusKey: status,
            VPNTunnelContract.hostKey: hostName,
            VPNTunnelContract.detailKey: detail,
        ]
    }

    func refreshPayload() -> [String: Any] {
        refreshFromManager()
        return payload()
    }

    func start() async -> [String: Any] {
        do {
            let config = try loadConfig()
            let manager = try await ensureManager()
            let proto = NETunnelProviderProtocol()
            proto.providerBundleIdentifier = VPNTunnelContract.providerBundleID
            proto.serverAddress = "EasyNet"
            proto.providerConfiguration = ["configContent": config]
            manager.protocolConfiguration = proto
            manager.localizedDescription = "EasyNet Spike"
            manager.isEnabled = true
            try await manager.saveToPreferences()
            try await manager.loadFromPreferences()
            self.manager = manager
            try manager.connection.startVPNTunnel()
            detail = "startVPNTunnel called"
        } catch {
            status = "error"
            detail = error.localizedDescription
            print("EASYNET_VPN start_error=\(error.localizedDescription)")
        }
        return refreshPayload()
    }

    func stop() async -> [String: Any] {
        manager?.connection.stopVPNTunnel()
        detail = "stopVPNTunnel called"
        return refreshPayload()
    }
}
