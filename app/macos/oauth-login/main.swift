import AppKit
import Foundation
import WebKit

private func writeStderr(_ message: String) {
    FileHandle.standardError.write(Data((message + "\n").utf8))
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

    init(authURL: URL, redirectURL: URL) {
        self.authURL = authURL
        self.redirectURL = redirectURL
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
        CloudflareOAuthPolicy.isAllowedPage(url)
    }

    private func isCallbackURL(_ url: URL) -> Bool {
        CloudflareOAuthPolicy.isCallbackURL(url, redirectURI: redirectURL)
    }

    private func evaluateURL(_ url: URL?) {
        guard !finished, let url, let host = url.host?.lowercased() else { return }
        if isCallbackURL(url) { return }
        guard host == "dash.cloudflare.com", CloudflareOAuthPolicy.isDashboardLanding(url) else {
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
            if isMainFrame { finishSuccess(callbackURL: url) }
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

    private func finishSuccess(callbackURL: URL) {
        guard !finished else { return }
        finished = true
        let payload: [String: String] = ["callback_url": callbackURL.absoluteString]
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

let arguments = Array(CommandLine.arguments.dropFirst())
guard arguments.count >= 2,
      let authURL = URL(string: arguments[0]),
      let redirectURL = URL(string: arguments[1])
else {
    writeStderr("无法生成 Cloudflare 登录地址")
    exit(2)
}
let app = NSApplication.shared
let delegate = OAuthDelegate(authURL: authURL, redirectURL: redirectURL)
app.delegate = delegate
app.run()
