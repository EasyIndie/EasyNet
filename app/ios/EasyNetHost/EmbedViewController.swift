import UIKit
import NativeShell


/// Coalesces high-frequency deployment log chunks before sending them to NSH.
private final class DeployLogBatcher {
    private let lock = NSLock()
    private let flushOnMain: (String) -> Void
    private var pending = ""
    private var timer: DispatchWorkItem?

    init(flush: @escaping (String) -> Void) {
        self.flushOnMain = flush
    }

    func append(_ chunk: String) {
        guard !chunk.isEmpty else { return }
        lock.lock()
        pending += chunk
        if pending.utf16.count >= 32_000 {
            let chunk = pending
            pending = ""
            lock.unlock()
            send(chunk)
            return
        }
        if timer == nil {
            let item = DispatchWorkItem { [weak self] in self?.drain() }
            timer = item
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.06, execute: item)
        }
        lock.unlock()
    }

    private func drain() {
        lock.lock()
        timer = nil
        let chunk = pending
        pending = ""
        lock.unlock()
        if !chunk.isEmpty { send(chunk) }
    }

    func flush() {
        drain()
    }

    private func send(_ chunk: String) {
        DispatchQueue.main.async { [weak self] in
            self?.flushOnMain(chunk)
        }
    }
}

final class EmbedViewController: UIViewController, UIDocumentPickerDelegate {
    private var saveReply: CheckedContinuation<Bool, Never>?

    @MainActor
    private func saveDocument(_ name: String, text: String) async throws -> Bool {
        guard !name.isEmpty, !name.contains("/"), !text.isEmpty, saveReply == nil, presentedViewController == nil else {
            throw NSError(domain: "EasyNet", code: 42)
        }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let url = dir.appendingPathComponent(name)
        try Data(text.utf8).write(to: url, options: [.withoutOverwriting, .completeFileProtection])
        return await withCheckedContinuation { continuation in
            saveReply = continuation
            let picker = UIDocumentPickerViewController(forExporting: [url], asCopy: true)
            picker.delegate = self
            picker.isModalInPresentation = true
            present(picker, animated: true)
        }
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        saveReply?.resume(returning: false)
        saveReply = nil
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        saveReply?.resume(returning: !urls.isEmpty)
        saveReply = nil
    }

    private let appView = NshAppView()
    private let core = CoreBridge.shared
    private lazy var cloudflareOAuth = CloudflareOAuth(anchorProvider: { [weak self] in
        self?.view.window
    })
    private var cloudflareOAuthSupported: Bool {
        if #available(iOS 16.4, *) { return true }
        return false
    }
    private var cloudflareOAuthReason: String {
        cloudflareOAuthSupported ? "" : "ios_webkit_legacy"
    }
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

        appView.translatesAutoresizingMaskIntoConstraints = false
        appView.onError = { message in NSLog("EasyNetNSH error: \(message)") }

        view.addSubview(appView)
        NSLayoutConstraint.activate([
            appView.topAnchor.constraint(equalTo: view.topAnchor),
            appView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            appView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            appView.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])

        appView.params = [
            "host": vpn.hostName,
            "mode": "tun",
            "state_dir": core.stateDir,
            "source_dir": core.sourceDir,
            "cloudflare_oauth": cloudflareOAuthSupported ? "1" : "0",
            "cloudflare_oauth_reason": cloudflareOAuthReason,
            "locale": Locale.preferredLanguages.first ?? Locale.current.identifier,
        ]
        vpn.onStatusChange = { [weak self] in
            guard let self else { return }
            self.appView.send("vpn.status", self.vpnPayload())
        }
        registerHandlers()

        #if DEBUG
        if let devServer = launchArgument("--easynet-dev-server"),
           let url = URL(string: devServer)
        {
            do {
                try appView.connectDevServer(url)
                NSLog("EasyNetNSH connected dev server: \(url.absoluteString)")
            } catch {
                NSLog("EasyNetNSH cannot connect dev server: \(error.localizedDescription)")
            }
        } else {
            loadBundledUI()
        }
        runAutotestIfNeeded()
        #else
        loadBundledUI()
        #endif
    }

#if DEBUG
    private func runIntentAutotest() async {
        guard #available(iOS 16.0, *) else {
            NSLog("EASYNET_INTENT unavailable")
            return
        }
        do {
            _ = try await EasyNetConnectIntent().perform()
            NSLog("EASYNET_INTENT connect=ok")
            try await Task.sleep(nanoseconds: 3_000_000_000)
            let check = SystemVPNController(hostName: "intent-check")
            let connected = check.refreshPayload()
            NSLog("EASYNET_INTENT after_connect=\(connected)")
            _ = try await EasyNetDisconnectIntent().perform()
            NSLog("EASYNET_INTENT disconnect=ok")
            try await Task.sleep(nanoseconds: 2_000_000_000)
            let stopped = check.refreshPayload()
            NSLog("EASYNET_INTENT after_disconnect=\(stopped)")
        } catch {
            NSLog("EASYNET_INTENT error=\(error.localizedDescription)")
        }
    }
#endif

    private func loadBundledUI() {
        if let url = Bundle.main.url(forResource: "bundle", withExtension: "nshc", subdirectory: "nsh") {
            do {
                try appView.loadBundle(at: url)
            } catch {
                NSLog("EasyNetNSH cannot load bundle: \(error.localizedDescription)")
            }
        } else {
            NSLog("EasyNetNSH missing bundle.nshc in main bundle")
        }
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

    private func devicePayload() async -> [String: Any] {
        let onDemand = await vpn.onDemand()
        return [
            "platform": "ios",
            "app_split": ["supported": false, "reason": "ios_managed_only"],
            "on_demand": onDemand,
            "shortcuts": ["supported": true, "mode": "shortcuts"],
            "proxy": ["supported": false, "mode": "cli", "hint": "desktop_cli_only"],
        ]
    }

    private func callCore(_ method: String, _ data: Any?) async throws -> Any? {
        let args = data as? [String: Any] ?? [:]
        let result: [String: Any]
        if method == "deploy.start" || method == "deploy.quick" {
            let id = args["id"] as? String ?? ""
            let batcher = DeployLogBatcher { [weak self] chunk in
                self?.appView.send("deploy.log", ["server": id, "text": chunk])
            }
            result = try await core.callWithEventsAsync(method, args) { chunk in
                batcher.append(chunk)
            }
            batcher.flush()
        } else {
            result = try await core.callAsync(method, args)
        }
        if method == "dns.logout" {
            Task { await CloudflareOAuth.clearWebsiteData() }
        }
        return mapResult(result)
    }

    private func registerHandlers() {
        let coreMethods = [
            "servers.list", "server.add", "server.remove", "server.probe",
            "server.trust", "server.check", "server.status", "server.traffic", "server.restart", "server.upgrade", "server.logs", "server.verify",
            "profile.fetch", "routing.set", "routing.status", "routing.enable", "routing.set_rules", "routing.set_dns",
            "subscription.server_links",
            "profiles.list", "profiles.import", "profiles.refresh",
            "profiles.select_node", "profiles.test_latency", "profiles.delete", "profiles.export",
            "ssh.status", "ssh.import_key", "ssh.remove_key",
            "ssh.generate_key", "deploy.quick",
            "cloud.status", "cloud.accounts", "cloud.auth", "cloud.plans", "cloud.regions",
            "cloud.os", "cloud.instances", "cloud.managed", "cloud.create",
            "cloud.destroy", "cloud.logout", "cloud.traffic", "backup.export", "backup.import", "profile.hysteria",
            "backup.readiness", "backup.list", "backup.create", "backup.restore",
            "dns.status", "dns.auth", "dns.records", "dns.set", "dns.logout",
            "billing.fetch",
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
        appView.handle("qr.scan") { [weak self] _ in
            guard let self else { return nil }
            let value = try await self.scanQRCode()
            return ["text": value]
        }
        appView.handle("file.save") { [weak self] data in
            guard let self, let args = data as? [String: Any], let name = args["name"] as? String,
                  let text = args["text"] as? String else { throw NSError(domain: "EasyNet", code: 41) }
            return ["saved": try await self.saveDocument(name, text: text)]
        }
        appView.handle("clipboard.write") { data in
            guard let text = (data as? [String: Any])?["text"] as? String, !text.isEmpty else {
                throw NSError(domain: "EasyNet", code: 30, userInfo: [
                    NSLocalizedDescriptionKey: "missing text",
                ])
            }
            UIPasteboard.general.string = text
            return ["message": "copied"]
        }
        appView.handle("app.info") { [weak self] _ in
            guard let self else { return nil }
            return [
                "host": self.vpn.hostName,
                "mode": "tun",
                "state_dir": self.core.stateDir,
                "source_dir": self.core.sourceDir,
                "locale": Locale.preferredLanguages.first ?? Locale.current.identifier,
                "cloudflare_oauth": self.cloudflareOAuthSupported ? "1" : "0",
                "cloudflare_oauth_reason": self.cloudflareOAuthReason,
                "vpn": self.vpnPayload(),
            ]
        }
        appView.handle("dns.oauth_login") { [weak self] data in
            guard let self else { return nil }
            var beginArgs: [String: Any] = [:]
            if let input = data as? [String: Any] {
                if let account = input["account"] as? String, !account.isEmpty {
                    beginArgs["account"] = account
                }
                if let label = input["label"] as? String, !label.isEmpty {
                    beginArgs["label"] = label
                }
            }
            let begun = try await self.core.callAsync("dns.oauth_begin", beginArgs)
            do {
                guard let authURLString = begun["auth_url"] as? String,
                      let redirectString = begun["redirect_uri"] as? String,
                      let authURL = URL(string: authURLString),
                      let redirectURL = URL(string: redirectString)
                else {
                    throw NSError(domain: "EasyNetOAuth", code: 2, userInfo: [
                        NSLocalizedDescriptionKey: "无法生成 Cloudflare 登录地址",
                    ])
                }
                let callbackURL = try await self.cloudflareOAuth.authorize(
                    authURL: authURL,
                    redirectURI: redirectURL
                )
                let result = try await self.core.callAsync("dns.oauth_complete", [
                    "callback_url": callbackURL.absoluteString,
                ])
                return self.mapResult(result)
            } catch {
                _ = try? await self.core.callAsync("dns.oauth_cancel", [:])
                throw error
            }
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
            let ruleSets = prepared["rule_sets"] as? [String: String] ?? [:]
            let payload = await self.vpn.start(config: config, server: id, ruleSets: ruleSets)
            self.appView.send("vpn.status", payload)
            return payload
        }
        appView.handle("vpn.disconnect") { [weak self] _ in
            guard let self else { return nil }
            let payload = await self.vpn.stop()
            self.appView.send("vpn.status", payload)
            return payload
        }
        appView.handle("traffic.status") { [weak self] _ in
            guard let self else { return nil }
            return await self.vpn.traffic()
        }
        appView.handle("vpn.device") { [weak self] _ in
            guard let self else { return nil }
            return await self.devicePayload()
        }
        appView.handle("vpn.set_app_split") { _ in
            throw NSError(domain: "EasyNet", code: 52, userInfo: [
                NSLocalizedDescriptionKey: "iOS 不支持按 App 分流；需使用托管配置或按需连接",
            ])
        }
        appView.handle("vpn.set_on_demand") { [weak self] data in
            guard let self else { return nil }
            guard let enabled = (data as? [String: Any])?["enabled"] as? Bool else {
                throw NSError(domain: "EasyNet", code: 53, userInfo: [
                    NSLocalizedDescriptionKey: "missing enabled flag",
                ])
            }
            _ = try await self.vpn.setOnDemand(enabled)
            return await self.devicePayload()
        }
        appView.handle("bridge.ready") { data in
            let host = (data as? [String: Any])?["host"] as? String ?? "unknown"
            NSLog("EasyNetNSH bridge.ready from \(host)")
            return nil
        }
        appView.handle("bridge.event") { data in
            NSLog("EasyNetNSH bridge.event: \(String(describing: data))")
            return nil
        }
    }

    @MainActor
    private func scanQRCode() async throws -> String {
        try await withCheckedThrowingContinuation { continuation in
            let scanner = QRScannerViewController { result in
                switch result {
                case .success(let value):
                    continuation.resume(returning: value)
                case .failure(let error):
                    continuation.resume(throwing: error)
                }
            }
            let navigation = UINavigationController(rootViewController: scanner)
            navigation.modalPresentationStyle = .fullScreen
            self.present(navigation, animated: true)
        }
    }

#if DEBUG
    private func launchArgument(_ flag: String) -> String? {
        let args = ProcessInfo.processInfo.arguments
        guard let index = args.firstIndex(of: flag), index + 1 < args.count else { return nil }
        return args[index + 1]
    }

    private func runAutotestIfNeeded() {
#if DEBUG
        if ProcessInfo.processInfo.arguments.contains("--easynet-stop-only") {
            Task { @MainActor in
                let all = await SystemVPNController(hostName: "debug").stopAllVPNManagersForDebug()
                let payload = await self.vpn.stop()
                NSLog("EASYNET_STOP_ONLY all=\(all) payload=\(payload)")
            }
            return
        }
        if ProcessInfo.processInfo.arguments.contains("--easynet-intent-autotest") {
            Task { @MainActor in
                await self.runIntentAutotest()
                NSLog("EASYNET_INTENT done")
            }
            return
        }
#endif
        if let subscriptionURL = launchArgument("--easynet-subscription-url") {
            Task { @MainActor in
                await self.runSubscriptionAutotest(url: subscriptionURL)
                NSLog("EASYNET_SUB_AUTOTEST done")
            }
            return
        }
        let wizardMode = launchArgument("--easynet-wizard-mode")
        guard ProcessInfo.processInfo.arguments.contains("--easynet-autotest") || wizardMode != nil else { return }
        let server = launchArgument("--easynet-server") ?? "test"
        let host = launchArgument("--easynet-host")
        let keyBase64 = launchArgument("--easynet-key-base64")
        let opsTest = ProcessInfo.processInfo.arguments.contains("--easynet-ops-autotest")
        let vultrKeyBase64 = launchArgument("--easynet-vultr-key-base64")
        let dnsTokenBase64 = launchArgument("--easynet-cloudflare-token-base64")
        let dnsDomain = launchArgument("--easynet-dns-domain")
        let dnsHost = launchArgument("--easynet-dns-host")
        let dnsIp = launchArgument("--easynet-dns-ip")
        let routingMode = launchArgument("--easynet-routing-mode")
        let customRulesJSON = launchArgument("--easynet-custom-rules-json")
        let dnsMode = launchArgument("--easynet-dns-mode")
        let dnsUrl = launchArgument("--easynet-dns-url")
        Task { @MainActor in
            if let wizardMode {
                do {
                    try await self.runWizardAutotest(
                        mode: wizardMode,
                        server: launchArgument("--easynet-wizard-server") ?? "beta",
                        domain: launchArgument("--easynet-wizard-domain"),
                        vultrKeyBase64: vultrKeyBase64,
                        plan: launchArgument("--easynet-wizard-plan") ?? "vc2-1c-0.5gb",
                        region: launchArgument("--easynet-wizard-region") ?? "ewr",
                        osName: launchArgument("--easynet-wizard-os") ?? "Debian 13 x64 (trixie)"
                    )
                } catch {
                    NSLog("EASYNET_WIZARD error=\(error.localizedDescription)")
                }
                NSLog("EASYNET_WIZARD done")
                return
            }
            NSLog("EASYNET_AUTOTEST start server=\(server)")
            do {
                for method in ["cloud.status", "cloud.managed", "dns.status"] {
                    do {
                        let result = try await core.callAsync(method)
                        NSLog("EASYNET_AUTOTEST \(method)=\(result)")
                    } catch {
                        NSLog("EASYNET_AUTOTEST \(method)_error=\(error.localizedDescription)")
                    }
                }
                if opsTest {
                    do {
                        try await runOpsAutotest(
                            vultrKeyBase64: vultrKeyBase64,
                            dnsTokenBase64: dnsTokenBase64,
                            dnsDomain: dnsDomain,
                            dnsHost: dnsHost,
                            dnsIp: dnsIp
                        )
                    } catch {
                        NSLog("EASYNET_OPS error=\(error.localizedDescription)")
                    }
                }
                if let url = URL(string: "https://myip.ipip.net") {
                    let started = Date()
                    do {
                        var request = URLRequest(url: url)
                        request.timeoutInterval = 12
                        let (data, _) = try await URLSession.shared.data(for: request)
                        let ip = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                        NSLog("EASYNET_AUTOTEST https ip=\(ip) elapsed=\(Date().timeIntervalSince(started))")
                    } catch {
                        NSLog("EASYNET_AUTOTEST https_error=\(error.localizedDescription) elapsed=\(Date().timeIntervalSince(started))")
                    }
                }
                if let keyBase64, let keyData = Data(base64Encoded: keyBase64),
                   let key = String(data: keyData, encoding: .utf8)
                {
                    _ = try await core.callAsync("ssh.import_key", ["key": key])
                    NSLog("EASYNET_AUTOTEST ssh key imported")
                }
                let listed = try await core.callAsync("servers.list")
                let servers = listed["servers"] as? [[String: Any]] ?? []
                if !servers.contains(where: { $0["id"] as? String == server }) {
                    guard let host, !host.isEmpty else {
                        throw NSError(domain: "EasyNet", code: 30, userInfo: [
                            NSLocalizedDescriptionKey: "missing --easynet-host for a new server",
                        ])
                    }
                    _ = try await core.callAsync("server.add", [
                        "id": server, "host": host, "port": 22, "user": "root",
                    ])
                    NSLog("EASYNET_AUTOTEST added \(server)")
                }
                let probe = try await core.callAsync("server.probe", ["id": server])
                if (probe["trust"] as? String) != "trusted" {
                    guard let fingerprint = probe["fingerprint"] as? String else {
                        throw NSError(domain: "EasyNet", code: 31, userInfo: [
                            NSLocalizedDescriptionKey: "missing host key fingerprint",
                        ])
                    }
                    _ = try await core.callAsync("server.trust", [
                        "id": server, "fingerprint": fingerprint,
                    ])
                    NSLog("EASYNET_AUTOTEST trusted \(fingerprint)")
                }
                let fetched = try await core.callAsync("profile.fetch", ["id": server])
                NSLog("EASYNET_AUTOTEST profile=\(fetched["message"] as? String ?? "")")
                if opsTest {
                    do {
                        let before = try await core.callAsync("backup.list", ["id": server])
                        let beforeCount = (before["backups"] as? [[String: Any]])?.count ?? 0
                        NSLog("EASYNET_OPS backup.list.before=\(beforeCount)")
                        let created = try await core.callAsync("backup.create", ["id": server])
                        NSLog("EASYNET_OPS backup.create=\(created["message"] as? String ?? "")")
                        let after = try await core.callAsync("backup.list", ["id": server])
                        let afterCount = (after["backups"] as? [[String: Any]])?.count ?? 0
                        NSLog("EASYNET_OPS backup.list.after=\(afterCount)")
                        let dns = try await core.callAsync("dns.status")
                        let zones = (dns["zones"] as? [[String: Any]])?.count ?? 0
                        NSLog("EASYNET_OPS dns.status configured=\(dns["configured"] ?? "") zones=\(zones)")
                    } catch {
                        NSLog("EASYNET_OPS backup_dns_error=\(error.localizedDescription)")
                    }
                }
                if let routingMode, !routingMode.isEmpty {
                    let result = try await core.callAsync("routing.set", ["id": server, "mode": routingMode])
                    NSLog("EASYNET_AUTOTEST routing_mode=\(result["message"] as? String ?? routingMode)")
                }
                if let customRulesJSON,
                   let data = customRulesJSON.data(using: .utf8),
                   let rules = try JSONSerialization.jsonObject(with: data) as? [[String: Any]]
                {
                    let result = try await core.callAsync("routing.set_rules", ["id": server, "rules": rules])
                    NSLog("EASYNET_AUTOTEST custom_rules=\(rules.count) message=\(result["message"] as? String ?? "")")
                }
                if let dnsMode, !dnsMode.isEmpty {
                    let result = try await core.callAsync("routing.set_dns", [
                        "id": server, "mode": dnsMode, "remote_url": dnsUrl ?? "",
                    ])
                    NSLog("EASYNET_AUTOTEST dns=\(dnsMode) message=\(result["message"] as? String ?? "")")
                }
                let prepared = try await core.callAsync("vpn.prepare", ["id": server])
                guard let config = prepared["config"] as? String, !config.isEmpty else {
                    throw NSError(domain: "EasyNet", code: 32, userInfo: [
                        NSLocalizedDescriptionKey: "empty VPN config",
                    ])
                }
                let ruleSets = prepared["rule_sets"] as? [String: String] ?? [:]
                NSLog("EASYNET_AUTOTEST prepared bytes=\(config.utf8.count) rule_sets=\(ruleSets.count) warnings=\((prepared["warnings"] as? [String])?.count ?? 0)")
                _ = await vpn.start(config: config, server: server, ruleSets: ruleSets)
                var connected = false
                for _ in 0..<40 {
                    try await Task.sleep(nanoseconds: 500_000_000)
                    let payload = vpn.refreshPayload()
                    let status = payload[VPNTunnelContract.statusKey] as? String ?? ""
                    let detail = payload[VPNTunnelContract.detailKey] as? String ?? ""
                    NSLog("EASYNET_AUTOTEST status=\(status) detail=\(detail)")
                    if status == VPNTunnelContract.connected {
                        connected = true
                        break
                    }
                    if status == "error" { break }
                }
                if connected {
                    try await Task.sleep(nanoseconds: 2_500_000_000)
                    let traffic = await vpn.traffic()
                    NSLog("EASYNET_AUTOTEST traffic=\(traffic)")
                    let odBefore = await vpn.onDemand()
                    do {
                        _ = try await vpn.setOnDemand(true)
                        let odOn = await vpn.onDemand()
                        _ = try await vpn.setOnDemand(false)
                        let odOff = await vpn.onDemand()
                        NSLog("EASYNET_AUTOTEST on_demand before=\(odBefore) on=\(odOn) off=\(odOff)")
                    } catch {
                        NSLog("EASYNET_AUTOTEST on_demand_error=\(error.localizedDescription)")
                    }
                    if let url = URL(string: "https://myip.ipip.net") {
                        do {
                            var request = URLRequest(url: url)
                            request.timeoutInterval = 12
                            let (data, _) = try await URLSession.shared.data(for: request)
                            let ip = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                            NSLog("EASYNET_AUTOTEST ip=\(ip)")
                        } catch {
                            NSLog("EASYNET_AUTOTEST http_error=\(error.localizedDescription)")
                        }
                    }
                    try await Task.sleep(nanoseconds: 1_000_000_000)
                    let traffic2 = await vpn.traffic()
                    NSLog("EASYNET_AUTOTEST traffic_after=\(traffic2)")
                    _ = await vpn.stop()
                    try await Task.sleep(nanoseconds: 1_500_000_000)
                    let payload = vpn.refreshPayload()
                    NSLog("EASYNET_AUTOTEST stopped status=\(payload[VPNTunnelContract.statusKey] as? String ?? "")")
                } else {
                    NSLog("EASYNET_AUTOTEST failed to connect")
                    _ = await vpn.stop()
                }
            } catch {
                NSLog("EASYNET_AUTOTEST error=\(error.localizedDescription)")
                _ = await vpn.stop()
            }
            NSLog("EASYNET_AUTOTEST done")
        }
    }

    private func runSubscriptionAutotest(url: String) async {
        do {
            let imported = try await core.callAsync("profiles.import", ["url": url])
            let profile = imported["profile"] as? [String: Any] ?? [:]
            let id = profile["id"] as? String ?? ""
            NSLog(
                "EASYNET_SUB_AUTOTEST import id=\(id) nodes=\(profile["node_count"] ?? 0) supported=\(profile["supported_node_count"] ?? 0) skipped=\((profile["warnings"] as? [Any])?.count ?? 0)"
            )
            if id.isEmpty {
                throw NSError(domain: "EasyNet", code: 50, userInfo: [
                    NSLocalizedDescriptionKey: "subscription import returned no profile id",
                ])
            }
            let refreshed = try await core.callAsync("profiles.refresh", ["id": id])
            let refreshedProfile = refreshed["profile"] as? [String: Any] ?? [:]
            NSLog("EASYNET_SUB_AUTOTEST refresh nodes=\(refreshedProfile["node_count"] ?? 0)")
            let exported = try await core.callAsync("profiles.export", ["id": id])
            let links = exported["links"] as? [[String: Any]] ?? []
            NSLog("EASYNET_SUB_AUTOTEST export links=\(links.count)")
            let prepared = try await core.callAsync("vpn.prepare", ["id": id])
            let config = prepared["config"] as? String ?? ""
            let engine = prepared["engine"] as? String ?? ""
            NSLog("EASYNET_SUB_AUTOTEST prepare engine=\(engine) bytes=\(config.utf8.count)")
            guard !config.isEmpty else {
                throw NSError(domain: "EasyNet", code: 51, userInfo: [
                    NSLocalizedDescriptionKey: "empty prepared profile config",
                ])
            }
            let ruleSets = prepared["rule_sets"] as? [String: String] ?? [:]
            _ = await vpn.start(config: config, server: id, ruleSets: ruleSets)
            var connected = false
            for _ in 0..<40 {
                try await Task.sleep(nanoseconds: 500_000_000)
                let payload = vpn.refreshPayload()
                let status = payload[VPNTunnelContract.statusKey] as? String ?? ""
                if status == VPNTunnelContract.connected {
                    connected = true
                    break
                }
                if status == "error" { break }
            }
            if connected {
                let url = URL(string: "https://api.ipify.org")!
                let (data, _) = try await URLSession.shared.data(from: url)
                let ip = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                NSLog("EASYNET_SUB_AUTOTEST ip=\(ip)")
                _ = await vpn.stop()
                try await Task.sleep(nanoseconds: 1_000_000_000)
            } else {
                NSLog("EASYNET_SUB_AUTOTEST failed to connect")
                _ = await vpn.stop()
            }
            let deleted = try await core.callAsync("profiles.delete", ["id": id])
            let remaining = (deleted["profiles"] as? [[String: Any]])?.count ?? 0
            NSLog("EASYNET_SUB_AUTOTEST delete remaining=\(remaining)")
        } catch {
            NSLog("EASYNET_SUB_AUTOTEST error=\(error.localizedDescription)")
            _ = await vpn.stop()
        }
    }

    private static var coreSourceDirForAutotest: String { CoreBridge.shared.sourceDir }

    private func runWizardAutotest(
        mode: String,
        server: String,
        domain: String?,
        vultrKeyBase64: String?,
        plan: String,
        region: String,
        osName: String
    ) async throws {
        switch mode {
        case "create":
            let ssh = try await core.callAsync("ssh.status")
            if !(ssh["configured"] as? Bool ?? false) {
                let key = try await core.callAsync("ssh.generate_key")
                NSLog("EASYNET_WIZARD ssh.generate_key configured=\(key["configured"] ?? "") generated=\(key["generated"] ?? "")")
            } else {
                NSLog("EASYNET_WIZARD ssh already configured")
            }
            if let vultrKeyBase64,
               let keyData = Data(base64Encoded: vultrKeyBase64),
               let key = String(data: keyData, encoding: .utf8)?
                   .trimmingCharacters(in: .whitespacesAndNewlines),
               !key.isEmpty
            {
                let auth = try await core.callAsync("cloud.auth", ["provider": "vultr", "key": key])
                NSLog("EASYNET_WIZARD cloud.auth=\(auth["message"] as? String ?? "ok")")
            }
            let status = try await core.callAsync("cloud.status", ["provider": "vultr"])
            NSLog("EASYNET_WIZARD cloud.status configured=\(status["configured"] ?? "")")
            let result = try await core.callAsync("cloud.create", [
                "id": server,
                "provider": "vultr",
                "plan": plan,
                "region": region,
                "os_name": osName,
                "label": "EasyNet-\(server)",
                "confirmed": true,
            ])
            let ip = result["ip"] as? String ?? ""
            let instance = result["instance_id"] as? String ?? ""
            let count = (result["servers"] as? [[String: Any]])?.count ?? 0
            NSLog("EASYNET_WIZARD create server=\(server) ip=\(ip) instance=\(instance) servers=\(count) message=\(result["message"] as? String ?? "")")
        case "deploy":
            guard let domain, !domain.isEmpty else {
                throw NSError(domain: "EasyNet", code: 40, userInfo: [
                    NSLocalizedDescriptionKey: "missing --easynet-wizard-domain",
                ])
            }
            let result = try await core.callAsync("deploy.quick", [
                "id": server, "domain": domain, "profile": "balanced",
                "source": Self.coreSourceDirForAutotest,
            ])
            let servers = result["servers"] as? [[String: Any]] ?? []
            let fetched = servers.first(where: { ($0["id"] as? String) == server })?["profile_fetched"] as? Bool ?? false
            NSLog("EASYNET_WIZARD deploy server=\(server) domain=\(domain) profile_fetched=\(fetched) message=\(result["message"] as? String ?? "")")
            let prepared = try await core.callAsync("vpn.prepare", ["id": server])
            let config = prepared["config"] as? String ?? ""
            NSLog("EASYNET_WIZARD vpn.prepare server=\(server) config_bytes=\(config.utf8.count)")
        case "destroy":
            let result = try await core.callAsync("cloud.destroy", ["id": server, "confirmed": true])
            NSLog("EASYNET_WIZARD destroy server=\(server) message=\(result["message"] as? String ?? "")")
            do {
                let removed = try await core.callAsync("server.remove", ["id": server])
                let remaining = (removed["servers"] as? [[String: Any]])?.count ?? 0
                NSLog("EASYNET_WIZARD server.remove remaining=\(remaining)")
            } catch {
                NSLog("EASYNET_WIZARD server.remove error=\(error.localizedDescription)")
            }
        default:
            throw NSError(domain: "EasyNet", code: 41, userInfo: [
                NSLocalizedDescriptionKey: "unknown --easynet-wizard-mode \(mode)",
            ])
        }
    }

    private func runOpsAutotest(
        vultrKeyBase64: String?,
        dnsTokenBase64: String?,
        dnsDomain: String?,
        dnsHost: String?,
        dnsIp: String?
    ) async throws {
        let initial = try await core.callAsync("cloud.status")
        NSLog("EASYNET_OPS cloud.status configured=\(initial["configured"] ?? "unknown")")
        if let vultrKeyBase64,
           let keyData = Data(base64Encoded: vultrKeyBase64),
           let key = String(data: keyData, encoding: .utf8)?
               .trimmingCharacters(in: .whitespacesAndNewlines),
           !key.isEmpty
        {
            let auth = try await core.callAsync("cloud.auth", ["provider": "vultr", "key": key])
            NSLog("EASYNET_OPS cloud.auth=\(auth["message"] as? String ?? "ok")")
            let status = try await core.callAsync("cloud.status")
            NSLog("EASYNET_OPS cloud.status.after_auth configured=\(status["configured"] ?? "unknown")")
            let plans = try await core.callAsync("cloud.plans", ["limit": 5])
            NSLog("EASYNET_OPS cloud.plans count=\((plans["plans"] as? [[String: Any]])?.count ?? 0)")
            let instances = try await core.callAsync("cloud.instances")
            NSLog("EASYNET_OPS cloud.instances count=\((instances["instances"] as? [[String: Any]])?.count ?? 0)")
            let managed = try await core.callAsync("cloud.managed")
            NSLog("EASYNET_OPS cloud.managed count=\((managed["instances"] as? [[String: Any]])?.count ?? 0)")
        }
        if let dnsTokenBase64,
           let tokenData = Data(base64Encoded: dnsTokenBase64),
           let token = String(data: tokenData, encoding: .utf8)?
               .trimmingCharacters(in: .whitespacesAndNewlines),
           !token.isEmpty,
           let dnsDomain, !dnsDomain.isEmpty,
           let dnsHost, !dnsHost.isEmpty,
           let dnsIp, !dnsIp.isEmpty
        {
            let auth = try await core.callAsync("dns.auth", [
                "provider": "cloudflare", "domain": dnsDomain, "token": token,
            ])
            NSLog("EASYNET_OPS dns.auth=\(auth["message"] as? String ?? "ok")")
            let status = try await core.callAsync("dns.status")
            let zones = (status["zones"] as? [[String: Any]])?.count ?? 0
            NSLog("EASYNET_OPS dns.status configured=\(status["configured"] ?? "unknown") zones=\(zones)")
            let records = try await core.callAsync("dns.records", ["host": dnsHost])
            let recs = records["records"] as? [[String: Any]] ?? []
            NSLog("EASYNET_OPS dns.records host=\(dnsHost) count=\(recs.count)")
            let applied = try await core.callAsync("dns.set", [
                "host": dnsHost, "ip": dnsIp, "confirmed": true,
            ])
            NSLog("EASYNET_OPS dns.set=\(applied["message"] as? String ?? "ok")")
        }
    }
#endif

}
