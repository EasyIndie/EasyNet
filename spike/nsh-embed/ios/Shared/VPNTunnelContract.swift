import Foundation

/// Shared contract between the host app and its Packet Tunnel extension.
enum VPNTunnelContract {
    static let providerBundleID = "com.joker.easynet.host.tunnel"
    static let statusKey = "status"
    static let hostKey = "host"
    static let detailKey = "detail"
    static let connected = "connected"
    static let disconnected = "disconnected"
}

/// The interface the embedded NSH UI talks to through `host.call("vpn.*")`.
protocol VPNControlling: AnyObject {
    var status: String { get }
    var detail: String { get }
    var hostName: String { get }
    var onStatusChange: (() -> Void)? { get set }
    func payload() -> [String: Any]
    func refreshPayload() -> [String: Any]
    func start() async -> [String: Any]
    func stop() async -> [String: Any]
}

/// Simulator-only controller so the NSH embedding can be previewed without a
/// Network Extension entitlement.
final class MockVPNController: VPNControlling {
    let hostName: String
    var onStatusChange: (() -> Void)?
    private(set) var status: String = VPNTunnelContract.disconnected
    private(set) var detail: String = "Mock VpnService idle"

    init(hostName: String) {
        self.hostName = hostName
    }

    func payload() -> [String: Any] {
        [VPNTunnelContract.statusKey: status,
         VPNTunnelContract.hostKey: hostName,
         VPNTunnelContract.detailKey: detail]
    }

    func refreshPayload() -> [String: Any] {
        payload()
    }

    func start() async -> [String: Any] {
        status = VPNTunnelContract.connected
        detail = "Mock tunnel connected"
        onStatusChange?()
        return refreshPayload()
    }

    func stop() async -> [String: Any] {
        status = VPNTunnelContract.disconnected
        detail = "Mock tunnel stopped"
        onStatusChange?()
        return refreshPayload()
    }
}
