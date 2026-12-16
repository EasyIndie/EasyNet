import Foundation

/// Shared contract between the host app and its Packet Tunnel extension.
enum VPNTunnelContract {
    static let providerBundleID = "com.example.easynet.host.tunnel"
    static let statusKey = "status"
    static let hostKey = "host"
    static let connected = "connected"
    static let disconnected = "disconnected"
}

/// The interface the embedded NSH UI talks to through `host.call("vpn.*")`.
protocol VPNControlling: AnyObject {
    var status: String { get }
    var hostName: String { get }
    func start()
    func stop()
}

/// Spike-only controller: toggles state locally so the bridge can be verified
/// without a provisioning profile or the Network Extension entitlement.
final class MockVPNController: VPNControlling {
    let hostName: String
    private(set) var status: String = VPNTunnelContract.disconnected

    init(hostName: String) {
        self.hostName = hostName
    }

    func start() { status = VPNTunnelContract.connected }
    func stop() { status = VPNTunnelContract.disconnected }
}
