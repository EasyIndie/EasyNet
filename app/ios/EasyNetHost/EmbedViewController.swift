import UIKit
import NativeShell

final class EmbedViewController: UIViewController {
    private let appView = NshAppView()
    private let headerLabel = UILabel()
    private let bridgeLabel = UILabel()
    private let core = CoreBridge.shared
    private lazy var vpn: VPNControlling = {
        #if targetEnvironment(simulator)
        return MockVPNController(hostName: "ios-swift-sim")
        #else
        return SystemVPNController(hostName: "ios-swift")
        #endif
    }()

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground

        headerLabel.text = headerText()
        headerLabel.font = .preferredFont(forTextStyle: .headline)
        headerLabel.numberOfLines = 1

        bridgeLabel.text = "NSH bridge: loading"
        bridgeLabel.font = .preferredFont(forTextStyle: .caption1)
        bridgeLabel.textColor = .secondaryLabel

        let header = UIStackView(arrangedSubviews: [headerLabel, bridgeLabel])
        header.axis = .vertical
        header.spacing = 2
        header.isLayoutMarginsRelativeArrangement = true
        header.layoutMargins = UIEdgeInsets(top: 8, left: 16, bottom: 8, right: 16)
        header.translatesAutoresizingMaskIntoConstraints = false
        appView.translatesAutoresizingMaskIntoConstraints = false
        appView.onError = { message in NSLog("EasyNetNSH error: \(message)") }

        view.addSubview(header)
        view.addSubview(appView)
        NSLayoutConstraint.activate([
            header.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            header.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            header.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            appView.topAnchor.constraint(equalTo: header.bottomAnchor),
            appView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            appView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            appView.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])

        appView.params = [
            "host": vpn.hostName,
            "mode": "tun",
            "state_dir": core.stateDir,
            "source_dir": core.sourceDir,
        ]
        vpn.onStatusChange = { [weak self] in
            guard let self else { return }
            self.updateHeader()
            self.appView.send("vpn.status", self.vpnPayload())
        }
        registerHandlers()

        guard let url = Bundle.main.url(forResource: "bundle", withExtension: "nshc", subdirectory: "nsh") else {
            NSLog("EasyNetNSH missing bundle.nshc in main bundle")
            return
        }
        do {
            try appView.loadBundle(at: url)
        } catch {
            NSLog("EasyNetNSH cannot load bundle: \(error.localizedDescription)")
        }
        runAutotestIfNeeded()
    }

    private func headerText() -> String {
        "EasyNet · iOS · VPN: \(vpn.status)"
    }

    private func updateHeader() {
        headerLabel.text = headerText()
    }

    private func vpnPayload() -> [String: Any] {
        vpn.refreshPayload()
    }

    private func mapResult(_ result: [String: Any]) -> [String: Any] {
        var map = result
        if result["servers"] != nil {
            map["vpn"] = vpnPayload()
        }
        return map
    }

    private func callCore(_ method: String, _ data: Any?) async throws -> Any? {
        let args = data as? [String: Any] ?? [:]
        let result = try await core.callAsync(method, args)
        if method == "deploy.start" {
            let id = args["id"] as? String ?? ""
            let text = result["log"] as? String ?? ""
            appView.send("deploy.log", ["server": id, "text": text])
        }
        return mapResult(result)
    }

    private func registerHandlers() {
        let coreMethods = [
            "servers.list", "server.add", "server.remove", "server.probe",
            "server.trust", "server.check", "server.status", "server.logs",
            "profile.fetch", "ssh.status", "ssh.import_key", "ssh.remove_key",
        ]
        for method in coreMethods {
            appView.handle(method) { [weak self] data in
                guard let self else { return nil }
                return try await self.callCore(method, data)
            }
        }
        appView.handle("deploy.start") { [weak self] data in
            guard let self else { return nil }
            return try await self.callCore("deploy.start", data)
        }
        appView.handle("app.info") { [weak self] _ in
            guard let self else { return nil }
            return [
                "host": self.vpn.hostName,
                "mode": "tun",
                "state_dir": self.core.stateDir,
                "source_dir": self.core.sourceDir,
                "vpn": self.vpnPayload(),
            ]
        }
        appView.handle("vpn.status") { [weak self] _ in
            self?.vpnPayload() ?? [VPNTunnelContract.statusKey: "error"]
        }
        appView.handle("vpn.connect") { [weak self] data in
            guard let self else { return nil }
            guard let id = (data as? [String: Any])?["id"] as? String, !id.isEmpty else {
                throw NSError(domain: "EasyNet", code: 20, userInfo: [
                    NSLocalizedDescriptionKey: "missing server id",
                ])
            }
            let prepared = try await self.core.callAsync("vpn.prepare", ["id": id])
            guard let config = prepared["config"] as? String, !config.isEmpty else {
                throw NSError(domain: "EasyNet", code: 21, userInfo: [
                    NSLocalizedDescriptionKey: "EasyNet core returned an empty VPN config",
                ])
            }
            let payload = await self.vpn.start(config: config, server: id)
            self.updateHeader()
            self.appView.send("vpn.status", payload)
            return payload
        }
        appView.handle("vpn.disconnect") { [weak self] _ in
            guard let self else { return nil }
            let payload = await self.vpn.stop()
            self.updateHeader()
            self.appView.send("vpn.status", payload)
            return payload
        }
        appView.handle("bridge.ready") { [weak self] data in
            let host = (data as? [String: Any])?["host"] as? String ?? "unknown"
            self?.bridgeLabel.text = "NSH bridge: ready (\(host))"
            NSLog("EasyNetNSH bridge.ready from \(host)")
            return nil
        }
        appView.handle("bridge.event") { data in
            NSLog("EasyNetNSH bridge.event: \(String(describing: data))")
            return nil
        }
    }

    private func runAutotestIfNeeded() {
        guard ProcessInfo.processInfo.arguments.contains("--easynet-autotest") else { return }
        Task { @MainActor in
            NSLog("EASYNET_AUTOTEST start")
            do {
                let servers = try await core.callAsync("servers.list")
                NSLog("EASYNET_AUTOTEST servers=\(servers)")
                let ssh = try await core.callAsync("ssh.status")
                NSLog("EASYNET_AUTOTEST ssh=\(ssh)")
            } catch {
                NSLog("EASYNET_AUTOTEST error=\(error.localizedDescription)")
            }
            NSLog("EASYNET_AUTOTEST done")
        }
    }
}
