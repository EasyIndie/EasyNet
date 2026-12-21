import Foundation
import UIKit
import WebKit

/// In-app Cloudflare OAuth browser (Authorization Code + PKCE). PKCE, state
/// validation, callback parsing and token exchange live in the shared Rust
/// mobile bridge (`dns.oauth_begin` / `dns.oauth_complete`); this controller
/// only presents the login page and returns the loopback callback URL.
@MainActor
final class CloudflareOAuth: NSObject {
    private let anchorProvider: () -> UIWindow?
    private var presentedController: UIViewController?
    private var continuation: CheckedContinuation<URL, Error>?
    private var finished = false

    init(anchorProvider: @escaping () -> UIWindow?) {
        self.anchorProvider = anchorProvider
        super.init()
    }

    func authorize(authURL: URL, redirectURI: URL) async throws -> URL {
        guard continuation == nil else {
            throw NSError(domain: "EasyNetOAuth", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录已在进行中",
            ])
        }
        finished = false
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
                redirectURL: redirectURI,
                onCallback: { [weak self] url in
                    self?.finish(.success(url))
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

    private func finish(_ result: Result<URL, Error>) {
        guard !finished else { return }
        finished = true
        let active = presentedController
        presentedController = nil
        if let active, active.presentingViewController != nil {
            active.dismiss(animated: true)
        }
        let pending = continuation
        continuation = nil
        switch result {
        case .success(let callbackURL):
            pending?.resume(returning: callbackURL)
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

    fileprivate static func loadCssCompatScript() -> String? {
        guard let url = Bundle.main.url(forResource: "cloudflare_oauth_css_compat", withExtension: "js") else {
            return nil
        }
        return try? String(contentsOf: url, encoding: .utf8)
    }

    private static func topViewController(from window: UIWindow?) -> UIViewController? {
        guard let root = window?.rootViewController else { return nil }
        var top = root
        while let presented = top.presentedViewController {
            top = presented
        }
        return top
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
        if let script = CloudflareOAuth.loadCssCompatScript() {
            let userScript = WKUserScript(source: script, injectionTime: .atDocumentStart, forMainFrameOnly: false)
            configuration.userContentController.addUserScript(userScript)
        }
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
        CloudflareOAuthPolicy.isAllowedPage(url)
    }

    func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction, decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        guard let url = navigationAction.request.url else {
            decisionHandler(.cancel)
            return
        }
        let isMainFrame = navigationAction.targetFrame?.isMainFrame ?? true
        if isCallbackURL(url) {
            decisionHandler(.cancel)
            if isMainFrame {
                onCallback(url)
            }
            return
        }
        if !isAllowedPage(url) {
            decisionHandler(.cancel)
            if isMainFrame {
                onFailure(NSError(domain: "EasyNetOAuth", code: 13, userInfo: [
                    NSLocalizedDescriptionKey: "Cloudflare 登录页尝试使用不安全的协议（\(url.scheme ?? "未知")）",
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
        onFailure(error)
    }

    private func isCallbackURL(_ url: URL) -> Bool {
        CloudflareOAuthPolicy.isCallbackURL(url, redirectURI: redirectURL)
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
            onFailure(NSError(domain: "EasyNetOAuth", code: 11, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录后未返回授权页面，请重试或改用 API Token",
            ]))
            return
        }
        recoveryInFlight = true
        recoveryAttempts += 1
        webView.load(URLRequest(url: authURL))
    }

    private func isDashboardLanding(_ url: URL) -> Bool {
        CloudflareOAuthPolicy.isDashboardLanding(url)
    }
}
