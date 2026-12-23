import Foundation

/// Shared contract between the host app and its Packet Tunnel extension.
enum VPNTunnelContract {
    static let providerBundleID = "com.easynet.app.tunnel"
    static let statusKey = "status"
    static let hostKey = "host"
    static let detailKey = "detail"
    static let serverKey = "server"
    static let modeKey = "mode"
    static let connected = "connected"
    static let disconnected = "disconnected"
    static let error = "error"
}

/// The interface the embedded NSH UI talks to through `host.call("vpn.*")`.
protocol VPNControlling: AnyObject {
    var status: String { get }
    var detail: String { get }
    var hostName: String { get }
    var onStatusChange: (() -> Void)? { get set }
    func payload() -> [String: Any]
    func refreshPayload() -> [String: Any]
    func start(config: String, server: String, ruleSets: [String: String]) async -> [String: Any]
    func stop() async -> [String: Any]
    func traffic() async -> [String: Any]
    func onDemand() async -> [String: Any]
    func setOnDemand(_ enabled: Bool) async throws -> [String: Any]
}

extension VPNControlling {
    func onDemand() async -> [String: Any] {
        ["supported": false, "enabled": false]
    }

    func setOnDemand(_ enabled: Bool) async throws -> [String: Any] {
        throw NSError(domain: "EasyNet", code: 51, userInfo: [
            NSLocalizedDescriptionKey: "on-demand is not supported",
        ])
    }
}

/// Simulator-only controller so the NSH embedding can be previewed without a
/// Network Extension entitlement.
final class MockVPNController: VPNControlling {
    let hostName: String
    var onStatusChange: (() -> Void)?
    private(set) var status: String = VPNTunnelContract.disconnected
    private(set) var detail: String = "Mock VPN idle"
    private(set) var serverID: String?

    init(hostName: String) {
        self.hostName = hostName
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
        payload()
    }

    func start(config: String, server: String, ruleSets: [String: String]) async -> [String: Any] {
        serverID = server
        status = VPNTunnelContract.connected
        detail = "Mock tunnel connected (simulator)"
        onStatusChange?()
        return refreshPayload()
    }

    func stop() async -> [String: Any] {
        serverID = nil
        status = VPNTunnelContract.disconnected
        detail = "Mock tunnel stopped"
        onStatusChange?()
        return refreshPayload()
    }

    func traffic() async -> [String: Any] {
        ["available": false, "uplink": 0, "downlink": 0, "uplink_total": 0, "downlink_total": 0]
    }

    func onDemand() async -> [String: Any] {
        ["supported": true, "enabled": false]
    }

    func setOnDemand(_ enabled: Bool) async throws -> [String: Any] {
        ["supported": true, "enabled": enabled]
    }
}
