import AppKit
import CryptoKit
import Foundation
import Security
import WebKit

private let clientID = "b01f9c9d743547bf7c6385ca45fa8af2"
private let redirectURI = "http://127.0.0.1:52731/oauth/cloudflare"
private let authEndpoint = "https://dash.cloudflare.com/oauth2/auth"
private let scope = "zone.read dns.read dns.write offline_access"

private func writeStderr(_ message: String) {
    FileHandle.standardError.write(Data((message + "\n").utf8))
}

private func randomURLSafe(_ byteCount: Int) -> String {
    var bytes = [UInt8](repeating: 0, count: byteCount)
    _ = SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes)
    return Data(bytes).base64EncodedString()
        .replacingOccurrences(of: "+", with: "-")
        .replacingOccurrences(of: "/", with: "_")
        .replacingOccurrences(of: "=", with: "")
}

private func sha256Base64URL(_ text: String) -> String {
    let digest = SHA256.hash(data: Data(text.utf8))
    return Data(digest).base64EncodedString()
        .replacingOccurrences(of: "+", with: "-")
        .replacingOccurrences(of: "/", with: "_")
        .replacingOccurrences(of: "=", with: "")
}

final class OAuthWindow: NSWindow {
    var onCancel: (() -> Void)?
    override func cancelOperation(_ sender: Any?) {
        onCancel?()
    }
}

final class OAuthDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate, WKNavigationDelegate, WKUIDelegate {
    private let authURL: URL
    private let redirectURL: URL
    private var webView: WKWebView?
    private var window: OAuthWindow?
    private var finished = false
    private var recoveryAttempts = 0
    private var recoveryInFlight = false
    private let maxRecoveryAttempts = 2
    private var urlObservation: NSKeyValueObservation?
    private var spinner: NSProgressIndicator?
    private let codeVerifier: String
    private let expectedState: String

    override init() {
        let verifier = randomURLSafe(64)
        let state = randomURLSafe(24)
        let challenge = sha256Base64URL(verifier)
        var components = URLComponents(string: authEndpoint)!
        components.queryItems = [
            URLQueryItem(name: "response_type", value: "code"),
            URLQueryItem(name: "client_id", value: clientID),
            URLQueryItem(name: "redirect_uri", value: redirectURI),
            URLQueryItem(name: "scope", value: scope),
            URLQueryItem(name: "code_challenge", value: challenge),
            URLQueryItem(name: "code_challenge_method", value: "S256"),
            URLQueryItem(name: "state", value: state),
        ]
        self.authURL = components.url!
        self.redirectURL = URL(string: redirectURI)!
        self.codeVerifier = verifier
        self.expectedState = state
        super.init()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.accessory)
        let window = OAuthWindow(
            contentRect: NSRect(x: 0, y: 0, width: 520, height: 680),
            styleMask: [.titled, .closable, .resizable],
            backing: .buffered,
            defer: false
        )
        window.title = "Cloudflare"
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.onCancel = { [weak self] in self?.cancel() }
        window.minSize = NSSize(width: 420, height: 520)

        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        configuration.preferences.javaScriptCanOpenWindowsAutomatically = true
        let webView = WKWebView(frame: .zero, configuration: configuration)
        webView.navigationDelegate = self
        webView.uiDelegate = self
        webView.autoresizingMask = [.width, .height]
        webView.frame = window.contentView?.bounds ?? .zero
        window.contentView?.addSubview(webView)

        let progress = NSProgressIndicator(frame: NSRect(x: 0, y: 0, width: 24, height: 24))
        progress.style = .spinning
        progress.controlSize = .small
        progress.isIndeterminate = true
        progress.isHidden = false
        progress.translatesAutoresizingMaskIntoConstraints = false
        window.contentView?.addSubview(progress)
        if let content = window.contentView {
            NSLayoutConstraint.activate([
                progress.centerXAnchor.constraint(equalTo: content.centerXAnchor),
                progress.centerYAnchor.constraint(equalTo: content.centerYAnchor),
            ])
        }
        self.spinner = progress
        progress.startAnimation(nil)

        self.webView = webView
        self.window = window
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)

        urlObservation = webView.observe(\.url, options: [.new]) { [weak self] view, _ in
            DispatchQueue.main.async {
                self?.evaluateURL(view.url)
            }
        }
        webView.load(URLRequest(url: authURL))
    }

    func windowWillClose(_ notification: Notification) {
        cancel()
    }

    private func cancel() {
        finishFailure(NSError(domain: "EasyNetOAuth", code: 5, userInfo: [
            NSLocalizedDescriptionKey: "已取消 Cloudflare 登录",
        ]))
    }

    private func isAllowedPage(_ url: URL) -> Bool {
        guard let scheme = url.scheme?.lowercased() else { return false }
        if scheme == "about" { return true }
        return scheme == "https"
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

    private func isDashboardLanding(_ url: URL) -> Bool {
        let path = url.path
        if path.isEmpty || path == "/" || path == "/home" { return true }
        let first = path.split(separator: "/").first.map(String.init) ?? ""
        return first.count == 32 && first.allSatisfy { $0.isHexDigit }
    }

    private func evaluateURL(_ url: URL?) {
        guard !finished, let url, let host = url.host?.lowercased() else { return }
        if isCallbackURL(url) { return }
        guard host == "dash.cloudflare.com", isDashboardLanding(url) else {
            recoveryInFlight = false
            return
        }
        guard !recoveryInFlight else { return }
        guard recoveryAttempts < maxRecoveryAttempts else {
            recoveryInFlight = true
            finishFailure(NSError(domain: "EasyNetOAuth", code: 11, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录后未返回授权页面，请重试或改用 API Token",
            ]))
            return
        }
        recoveryInFlight = true
        recoveryAttempts += 1
        webView?.load(URLRequest(url: authURL))
    }

    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
        guard let url = navigationAction.request.url else {
            decisionHandler(.cancel)
            return
        }
        let isMainFrame = navigationAction.targetFrame?.isMainFrame ?? true
        if isCallbackURL(url) {
            decisionHandler(.cancel)
            if isMainFrame { handleCallback(url) }
            return
        }
        if !isAllowedPage(url) {
            decisionHandler(.cancel)
            if isMainFrame {
                finishFailure(NSError(domain: "EasyNetOAuth", code: 13, userInfo: [
                    NSLocalizedDescriptionKey: "Cloudflare 登录页尝试使用不安全的协议（\(url.scheme ?? "未知")）",
                ]))
            }
            return
        }
        if isMainFrame { evaluateURL(url) }
        decisionHandler(.allow)
    }

    func webView(
        _ webView: WKWebView,
        createWebViewWith configuration: WKWebViewConfiguration,
        for navigationAction: WKNavigationAction,
        windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
        if navigationAction.targetFrame == nil, let url = navigationAction.request.url, isAllowedPage(url) {
            webView.load(URLRequest(url: url))
        }
        return nil
    }

    func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
        spinner?.startAnimation(nil)
        spinner?.isHidden = false
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        spinner?.stopAnimation(nil)
        spinner?.isHidden = true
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
        if ns.domain == NSURLErrorDomain && ns.code == NSURLErrorCancelled { return }
        spinner?.stopAnimation(nil)
        spinner?.isHidden = true
        finishFailure(error)
    }

    private func handleCallback(_ url: URL) {
        var items: [String: String] = [:]
        for item in URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems ?? [] {
            if items[item.name] == nil {
                items[item.name] = item.value ?? ""
            }
        }
        if let error = items["error"], !error.isEmpty {
            let detail = items["error_description"].flatMap { $0.isEmpty ? nil : $0 } ?? error
            finishFailure(NSError(domain: "EasyNetOAuth", code: 8, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录失败：\(detail)",
            ]))
            return
        }
        guard let code = items["code"], !code.isEmpty else {
            finishFailure(NSError(domain: "EasyNetOAuth", code: 9, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 未返回授权码，请重试",
            ]))
            return
        }
        guard items["state"] == expectedState else {
            finishFailure(NSError(domain: "EasyNetOAuth", code: 10, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录校验失败（state 不匹配），请重试",
            ]))
            return
        }
        finishSuccess(code: code)
    }

    private func finishSuccess(code: String) {
        guard !finished else { return }
        finished = true
        let payload: [String: String] = ["code": code, "code_verifier": codeVerifier]
        let data = try? JSONSerialization.data(withJSONObject: payload, options: [])
        if let data, let text = String(data: data, encoding: .utf8) {
            FileHandle.standardOutput.write(Data((text + "\n").utf8))
        }
        closeWindow()
        exit(0)
    }

    private func finishFailure(_ error: Error) {
        guard !finished else { return }
        finished = true
        let message = error.localizedDescription
        writeStderr(message.isEmpty ? "Cloudflare 登录失败" : message)
        closeWindow()
        exit(1)
    }

    private func closeWindow() {
        urlObservation?.invalidate()
        urlObservation = nil
        window?.delegate = nil
        window?.orderOut(nil)
        webView?.stopLoading()
    }
}

let app = NSApplication.shared
let delegate = OAuthDelegate()
app.delegate = delegate
app.run()
