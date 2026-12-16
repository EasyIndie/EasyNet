import UIKit
import NativeShell

final class EmbedViewController: UIViewController {
    private let appView = NshAppView()
    private let headerLabel = UILabel()
    private let bridgeLabel = UILabel()
    private let vpn: VPNControlling = MockVPNController(hostName: "ios-swift")

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground

        headerLabel.text = "EasyNet Host (Swift) · VPN: \(vpn.status)"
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
    }

    private func statusPayload() -> [String: Any] {
        [VPNTunnelContract.statusKey: vpn.status, VPNTunnelContract.hostKey: vpn.hostName]
    }

    private func updateHeader() {
        headerLabel.text = "EasyNet Host (Swift) · VPN: \(vpn.status)"
    }

    private func registerHandlers() {
        appView.handle("vpn.status") { [weak self] _, reply in
            guard let self else { reply.reject("host gone"); return }
            reply.resolve(self.statusPayload())
        }
        appView.handle("vpn.start") { [weak self] _, reply in
            guard let self else { reply.reject("host gone"); return }
            self.vpn.start()
            self.updateHeader()
            reply.resolve(self.statusPayload())
        }
        appView.handle("vpn.stop") { [weak self] _, reply in
            guard let self else { reply.reject("host gone"); return }
            self.vpn.stop()
            self.updateHeader()
            reply.resolve(self.statusPayload())
        }
        appView.handle("bridge.ready") { [weak self] data, reply in
            let host = (data as? [String: Any])?["host"] as? String ?? "unknown"
            self?.bridgeLabel.text = "NSH bridge: ready (\(host))"
            print("bridge.ready from \(host)")
            reply.resolve(nil)
        }
    }
}
