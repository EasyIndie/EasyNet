import CryptoKit
import Foundation
import Security
import UIKit
import WebKit

/// Local loopback Cloudflare OAuth (Authorization Code + PKCE, no client secret).
/// Cloudflare requires an http(s) redirect URI. The in-app web view intercepts
/// the loopback callback directly before any network request is made.
///
/// Cloudflare's dashboard sign-in can land on the dashboard home after a fresh
/// login instead of returning to the pending OAuth challenge. When that happens
/// this controller reloads the original authorization URL with the new session
/// cookies, so the user still completes the whole flow in one presentation.
@MainActor
final class CloudflareOAuth: NSObject {
    static let clientID = "b01f9c9d743547bf7c6385ca45fa8af2"
    static let redirectURI = "http://127.0.0.1:52731/oauth/cloudflare"
    private static let authEndpoint = "https://dash.cloudflare.com/oauth2/auth"
    private static let scope = "zone.read dns.read dns.write offline_access"

    struct Authorization {
        let code: String
        let codeVerifier: String
    }

    static func debugLog(_ message: String) {
        let line = "\(Date().timeIntervalSince1970) \(message)\n"
        if let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first {
            let url = dir.appendingPathComponent("oauth-debug.log")
            if let data = line.data(using: .utf8) {
                if FileManager.default.fileExists(atPath: url.path) {
                    if let handle = try? FileHandle(forWritingTo: url) {
                        defer { try? handle.close() }
                        try? handle.seekToEnd()
                        try? handle.write(contentsOf: data)
                    }
                } else {
                    try? data.write(to: url, options: .atomic)
                }
            }
        }
    }

    private let anchorProvider: () -> UIWindow?
    private var presentedController: UIViewController?
    private var continuation: CheckedContinuation<Authorization, Error>?
    private var expectedState = ""
    private var codeVerifier = ""
    private var finished = false

    init(anchorProvider: @escaping () -> UIWindow?) {
        self.anchorProvider = anchorProvider
        super.init()
    }

    func authorize() async throws -> Authorization {
        guard continuation == nil else {
            throw NSError(domain: "EasyNetOAuth", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录已在进行中",
            ])
        }
        let verifier = Self.randomURLSafe(64)
        let challenge = Self.sha256Base64URL(verifier)
        let state = Self.randomURLSafe(24)
        codeVerifier = verifier
        expectedState = state
        finished = false
        let authURL = try buildAuthURL(challenge: challenge, state: state)
        CloudflareOAuth.debugLog("start auth host=\(authURL.host ?? "") path=\(authURL.path) scope=\(Self.scope)")
        return try await withCheckedThrowingContinuation { continuation in
            self.continuation = continuation
            guard let presenter = Self.topViewController(from: anchorProvider()) else {
                finish(.failure(NSError(domain: "EasyNetOAuth", code: 2, userInfo: [
                    NSLocalizedDescriptionKey: "无法打开 Cloudflare 登录页",
                ])))
                return
            }
            let controller = OAuthWebViewController(
                authURL: authURL,
                redirectURL: URL(string: Self.redirectURI)!,
                onCallback: { [weak self] url in
                    self?.handleCallback(url)
                },
                onFailure: { [weak self] error in
                    self?.finish(.failure(error))
                },
                onCancel: { [weak self] in
                    self?.finish(.failure(NSError(domain: "EasyNetOAuth", code: 5, userInfo: [
                        NSLocalizedDescriptionKey: "已取消 Cloudflare 登录",
                    ])))
                }
            )
            let navigation = UINavigationController(rootViewController: controller)
            navigation.modalPresentationStyle = .pageSheet
            self.presentedController = navigation
            presenter.present(navigation, animated: true)
        }
    }

    private func buildAuthURL(challenge: String, state: String) throws -> URL {
        var components = URLComponents(string: Self.authEndpoint)!
        components.queryItems = [
            URLQueryItem(name: "response_type", value: "code"),
            URLQueryItem(name: "client_id", value: Self.clientID),
            URLQueryItem(name: "redirect_uri", value: Self.redirectURI),
            URLQueryItem(name: "scope", value: Self.scope),
            URLQueryItem(name: "code_challenge", value: challenge),
            URLQueryItem(name: "code_challenge_method", value: "S256"),
            URLQueryItem(name: "state", value: state),
        ]
        guard let url = components.url else {
            throw NSError(domain: "EasyNetOAuth", code: 4, userInfo: [
                NSLocalizedDescriptionKey: "无法生成 Cloudflare 登录地址",
            ])
        }
        return url
    }

    private func handleCallback(_ url: URL) {
        var items: [String: String] = [:]
        for item in URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems ?? [] {
            // Keep the first occurrence; duplicate query keys must never crash
            // the OAuth callback parser.
            if items[item.name] == nil {
                items[item.name] = item.value ?? ""
            }
        }
        if let error = items["error"], !error.isEmpty {
            let detail = items["error_description"].flatMap { $0.isEmpty ? nil : $0 } ?? error
            CloudflareOAuth.debugLog("callback error=\(error) detail=\(detail)")
            NSLog("EasyNetOAuth: callback error=%@ detail=%@", error, detail)
            finish(.failure(NSError(domain: "EasyNetOAuth", code: 8, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录失败：\(detail)",
            ])))
            return
        }
        guard let code = items["code"], !code.isEmpty else {
            CloudflareOAuth.debugLog("callback missing code")
            NSLog("EasyNetOAuth: callback missing code")
            finish(.failure(NSError(domain: "EasyNetOAuth", code: 9, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 未返回授权码，请重试",
            ])))
            return
        }
        guard items["state"] == expectedState else {
            CloudflareOAuth.debugLog("callback state mismatch")
            NSLog("EasyNetOAuth: callback state mismatch")
            finish(.failure(NSError(domain: "EasyNetOAuth", code: 10, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录校验失败（state 不匹配），请重试",
            ])))
            return
        }
        CloudflareOAuth.debugLog("callback received authorization code len=\(code.count)")
        NSLog("EasyNetOAuth: callback received authorization code (len=%d)", code.count)
        finish(.success(Authorization(code: code, codeVerifier: codeVerifier)))
    }

    private func finish(_ result: Result<Authorization, Error>) {
        guard !finished else { return }
        finished = true
        if case .failure(let error) = result {
            CloudflareOAuth.debugLog("finish failure=\(error.localizedDescription)")
            NSLog("EasyNetOAuth: finish failure: %@", error.localizedDescription)
        } else {
            CloudflareOAuth.debugLog("finish success")
        }
        let active = presentedController
        presentedController = nil
        if let active, active.presentingViewController != nil {
            active.dismiss(animated: true)
        }
        let pending = continuation
        continuation = nil
        switch result {
        case .success(let authorization):
            pending?.resume(returning: authorization)
        case .failure(let error):
            pending?.resume(throwing: error)
        }
    }

    static func clearWebsiteData() async {
        let store = WKWebsiteDataStore.default()
        await store.removeData(
            ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(),
            modifiedSince: .distantPast
        )
    }

    private static func topViewController(from window: UIWindow?) -> UIViewController? {
        guard let root = window?.rootViewController else { return nil }
        var top = root
        while let presented = top.presentedViewController {
            top = presented
        }
        return top
    }

    private static func randomURLSafe(_ byteCount: Int) -> String {
        var bytes = [UInt8](repeating: 0, count: byteCount)
        _ = SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes)
        return Data(bytes).base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }

    private static func sha256Base64URL(_ text: String) -> String {
        let digest = SHA256.hash(data: Data(text.utf8))
        return Data(digest).base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }
}

private final class OAuthWebViewController: UIViewController, WKNavigationDelegate, WKUIDelegate, UIAdaptivePresentationControllerDelegate {
    private let authURL: URL
    private let redirectURL: URL
    private let onCallback: (URL) -> Void
    private let onFailure: (Error) -> Void
    private let onCancel: () -> Void
    private let webView: WKWebView
    private let spinner = UIActivityIndicatorView(style: .medium)
    private var recoveryAttempts = 0
    private var recoveryInFlight = false
    private let maxRecoveryAttempts = 2
    private var urlObservation: NSKeyValueObservation?

    init(
        authURL: URL,
        redirectURL: URL,
        onCallback: @escaping (URL) -> Void,
        onFailure: @escaping (Error) -> Void,
        onCancel: @escaping () -> Void
    ) {
        self.authURL = authURL
        self.redirectURL = redirectURL
        self.onCallback = onCallback
        self.onFailure = onFailure
        self.onCancel = onCancel
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        configuration.preferences.javaScriptCanOpenWindowsAutomatically = true
        self.webView = WKWebView(frame: .zero, configuration: configuration)
        super.init(nibName: nil, bundle: nil)
        title = "Cloudflare"
        navigationItem.leftBarButtonItem = UIBarButtonItem(barButtonSystemItem: .cancel, target: self, action: #selector(cancelTapped))
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not supported")
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground
        webView.translatesAutoresizingMaskIntoConstraints = false
        webView.navigationDelegate = self
        webView.uiDelegate = self
        webView.allowsBackForwardNavigationGestures = false
        view.addSubview(webView)
        NSLayoutConstraint.activate([
            webView.topAnchor.constraint(equalTo: view.topAnchor),
            webView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            webView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            webView.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])
        spinner.translatesAutoresizingMaskIntoConstraints = false
        spinner.hidesWhenStopped = true
        view.addSubview(spinner)
        NSLayoutConstraint.activate([
            spinner.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            spinner.centerYAnchor.constraint(equalTo: view.centerYAnchor),
        ])
        urlObservation = webView.observe(\.url, options: [.new]) { [weak self] webView, _ in
            DispatchQueue.main.async {
                self?.evaluateURL(webView.url)
            }
        }
        webView.load(URLRequest(url: authURL))
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        navigationController?.presentationController?.delegate = self
    }

    @objc private func cancelTapped() {
        onCancel()
    }

    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
        onCancel()
    }

    private func isAllowedPage(_ url: URL) -> Bool {
        guard let scheme = url.scheme?.lowercased() else { return false }
        if scheme == "about" { return true }
        guard scheme == "https", let host = url.host?.lowercased() else { return false }
        // Cloudflare Dashboard / OAuth / SSO identity endpoints, plus the
        // identity providers Cloudflare redirects to for "Sign in with Apple"
        // and Google SSO. All other navigation is rejected.
        if host == "oidc.iam.cfapi.net" || host == "cfapi.net" || host.hasSuffix(".cfapi.net") {
            return true
        }
        if host == "appleid.apple.com" || host == "idmsa.apple.com" || host == "accounts.google.com" {
            return true
        }
        return host == "dash.cloudflare.com"
            || host == "cloudflare.com"
            || host.hasSuffix(".cloudflare.com")
    }

    func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction, decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        guard let url = navigationAction.request.url else {
            decisionHandler(.cancel)
            return
        }
        let isMainFrame = navigationAction.targetFrame?.isMainFrame ?? true
        if isCallbackURL(url) {
            CloudflareOAuth.debugLog("intercept callback isMainFrame=\(isMainFrame) scheme=\(url.scheme ?? "") host=\(url.host ?? "") path=\(url.path)")
            decisionHandler(.cancel)
            if isMainFrame {
                onCallback(url)
            }
            return
        }
        if !isAllowedPage(url) {
            CloudflareOAuth.debugLog("blocked isMainFrame=\(isMainFrame) scheme=\(url.scheme ?? "") host=\(url.host ?? "") path=\(url.path)")
            decisionHandler(.cancel)
            if isMainFrame {
                NSLog("EasyNetOAuth: blocked navigation scheme=%@ host=%@ path=%@",
                      url.scheme ?? "", url.host ?? "", url.path)
                onFailure(NSError(domain: "EasyNetOAuth", code: 13, userInfo: [
                    NSLocalizedDescriptionKey: "Cloudflare 登录页尝试跳转到不受信任的站点（\(url.host ?? url.scheme ?? "未知")）",
                ]))
            }
            return
        }
        if isMainFrame {
            evaluateURL(url)
        }
        decisionHandler(.allow)
    }

    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        if navigationAction.targetFrame == nil, let url = navigationAction.request.url, isAllowedPage(url) {
            webView.load(URLRequest(url: url))
        }
        return nil
    }

    func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
        spinner.startAnimating()
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        spinner.stopAnimating()
        evaluateURL(webView.url)
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        handleNavigationError(error)
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        handleNavigationError(error)
    }

    private func handleNavigationError(_ error: Error) {
        let ns = error as NSError
        if ns.domain == NSURLErrorDomain && ns.code == NSURLErrorCancelled {
            return
        }
        spinner.stopAnimating()
        CloudflareOAuth.debugLog("navigation error domain=\(ns.domain) code=\(ns.code) desc=\(ns.localizedDescription)")
        NSLog("EasyNetOAuth: navigation error domain=%@ code=%d desc=%@",
              ns.domain, ns.code, ns.localizedDescription)
        onFailure(error)
    }

    private func isCallbackURL(_ url: URL) -> Bool {
        guard let actual = URLComponents(url: url, resolvingAgainstBaseURL: false),
              let expected = URLComponents(url: redirectURL, resolvingAgainstBaseURL: false)
        else { return false }
        return actual.scheme?.lowercased() == expected.scheme?.lowercased()
            && actual.host?.lowercased() == expected.host?.lowercased()
            && actual.port == expected.port
            && actual.path == expected.path
    }

    private func evaluateURL(_ url: URL?) {
        guard let url, let host = url.host?.lowercased() else { return }
        if isCallbackURL(url) { return }
        guard host == "dash.cloudflare.com", isDashboardLanding(url) else {
            recoveryInFlight = false
            return
        }
        guard !recoveryInFlight else { return }
        guard recoveryAttempts < maxRecoveryAttempts else {
            recoveryInFlight = true
            CloudflareOAuth.debugLog("recovery exhausted url=\(url.host ?? "") \(url.path)")
            NSLog("EasyNetOAuth: recovery attempts exhausted")
            onFailure(NSError(domain: "EasyNetOAuth", code: 11, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录后未返回授权页面，请重试或改用 API Token",
            ]))
            return
        }
        recoveryInFlight = true
        recoveryAttempts += 1
        CloudflareOAuth.debugLog("recovery attempt=\(recoveryAttempts) from=\(url.host ?? "") \(url.path)")
        webView.load(URLRequest(url: authURL))
    }

    private func isDashboardLanding(_ url: URL) -> Bool {
        let path = url.path
        if path.isEmpty || path == "/" || path == "/home" {
            return true
        }
        let first = path.split(separator: "/").first.map(String.init) ?? ""
        return first.count == 32 && first.allSatisfy { $0.isHexDigit }
    }
}
