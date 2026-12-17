import UIKit
import NativeShell

final class EmbedViewController: UIViewController {
    private let appView = NshAppView()
    private let headerLabel = UILabel()
    private let bridgeLabel = UILabel()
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
        appView.onError = { message in print("nsh error: \(message)") }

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

        appView.params = ["host": vpn.hostName]
        vpn.onStatusChange = { [weak self] in
            guard let self else { return }
            self.updateHeader()
            self.appView.send("vpn.status", self.vpn.payload())
        }
        registerHandlers()

        guard let url = Bundle.main.url(forResource: "bundle", withExtension: "nshc", subdirectory: "nsh") else {
            print("missing bundle.nshc in main bundle")
            return
        }
        do {
            try appView.loadBundle(at: url)
        } catch {
            print("cannot load bundle: \(error)")
        }
        runAutotestIfNeeded()
    }

    private func runAutotestIfNeeded() {
        guard ProcessInfo.processInfo.arguments.contains("--easynet-autotest") else { return }
        Task { @MainActor in
            print("EASYNET_AUTOTEST starting")
            try? await Task.sleep(nanoseconds: 800_000_000)
            let started = await vpn.start()
            print("EASYNET_AUTOTEST start=\(started)")
            var connected = false
            for _ in 0..<40 {
                try? await Task.sleep(nanoseconds: 500_000_000)
                let payload = vpn.refreshPayload()
                let status = payload[VPNTunnelContract.statusKey] as? String ?? ""
                let detail = payload[VPNTunnelContract.detailKey] as? String ?? ""
                print("EASYNET_AUTOTEST status=\(status) detail=\(detail)")
                if status == VPNTunnelContract.connected {
                    connected = true
                    break
                }
                if status == "error" { break }
            }
            if connected {
                if let url = URL(string: "https://api.ipify.org") {
                    do {
                        let (data, _) = try await URLSession.shared.data(from: url)
                        print("EASYNET_AUTOTEST ip=\(String(data: data, encoding: .utf8) ?? "")")
                    } catch {
                        print("EASYNET_AUTOTEST http_error=\(error)")
                    }
                }
                let stopped = await vpn.stop()
                print("EASYNET_AUTOTEST stop=\(stopped)")
            }
            print("EASYNET_AUTOTEST done")
        }
    }

    private func headerText() -> String {
        "EasyNet Host (Swift) · VPN: \(vpn.status)"
    }

    private func updateHeader() {
        headerLabel.text = headerText()
    }

    private func registerHandlers() {
        appView.handle("vpn.status") { [weak self] _ in
            guard let self else {
                return [VPNTunnelContract.statusKey: "error"]
            }
            let payload = self.vpn.refreshPayload()
            self.updateHeader()
            return payload
        }
        appView.handle("vpn.start") { [weak self] _ in
            guard let self else {
                return [VPNTunnelContract.statusKey: "error"]
            }
            let payload = await self.vpn.start()
            self.updateHeader()
            self.appView.send("vpn.status", payload)
            return payload
        }
        appView.handle("vpn.stop") { [weak self] _ in
            guard let self else {
                return [VPNTunnelContract.statusKey: "error"]
            }
            let payload = await self.vpn.stop()
            self.updateHeader()
            self.appView.send("vpn.status", payload)
            return payload
        }
        appView.handle("bridge.ready") { [weak self] data in
            let host = (data as? [String: Any])?["host"] as? String ?? "unknown"
            self?.bridgeLabel.text = "NSH bridge: ready (\(host))"
            print("bridge.ready from \(host)")
            return nil
        }
        appView.handle("bridge.event") { data in
            print("bridge.event: \(String(describing: data))")
            return nil
        }
    }
}
