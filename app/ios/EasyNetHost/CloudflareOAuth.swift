import AuthenticationServices
import CryptoKit
import Foundation
import Network
import Security
import UIKit

/// Local loopback Cloudflare OAuth (Authorization Code + PKCE, no client secret).
/// Cloudflare requires an http(s) redirect URI, so the app temporarily listens on
/// 127.0.0.1:52731 and receives the authorization code without any remote page.
@MainActor
final class CloudflareOAuth: NSObject, ASWebAuthenticationPresentationContextProviding {
    static let clientID = "b01f9c9d743547bf7c6385ca45fa8af2"
    static let redirectURI = "http://127.0.0.1:52731/oauth/cloudflare"
    private static let port: UInt16 = 52731
    private static let authEndpoint = "https://dash.cloudflare.com/oauth2/auth"
    private static let scope = "zone.read dns.read dns.write"

    struct Authorization {
        let code: String
        let codeVerifier: String
    }

    private let anchorProvider: () -> ASPresentationAnchor
    private var listener: NWListener?
    private var session: ASWebAuthenticationSession?
    private var continuation: CheckedContinuation<Authorization, Error>?
    private var timeoutWork: DispatchWorkItem?
    private var expectedState = ""
    private var codeVerifier = ""
    private var finished = false

    init(anchorProvider: @escaping () -> ASPresentationAnchor) {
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
        return try await withCheckedThrowingContinuation { continuation in
            self.continuation = continuation
            do {
                try startListener()
                try startSession(challenge: challenge, state: state)
            } catch {
                finish(.failure(error))
            }
        }
    }

    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        anchorProvider()
    }

    private func startListener() throws {
        let parameters = NWParameters.tcp
        guard let port = NWEndpoint.Port(rawValue: Self.port) else {
            throw NSError(domain: "EasyNetOAuth", code: 2, userInfo: [
                NSLocalizedDescriptionKey: "无效的本地 OAuth 回调端口",
            ])
        }
        parameters.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: port)
        let listener = try NWListener(using: parameters)
        listener.newConnectionHandler = { [weak self] connection in
            Task { @MainActor in self?.receiveRequest(on: connection) }
        }
        listener.stateUpdateHandler = { [weak self] state in
            if case .failed(let error) = state {
                Task { @MainActor in
                    self?.finish(.failure(NSError(domain: "EasyNetOAuth", code: 3, userInfo: [
                        NSLocalizedDescriptionKey: "无法监听本地 OAuth 回调端口：\(error.localizedDescription)",
                    ])))
                }
            }
        }
        listener.start(queue: .main)
        self.listener = listener
    }

    private func startSession(challenge: String, state: String) throws {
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
        let session = ASWebAuthenticationSession(url: url, callbackURLScheme: "easynet") { [weak self] _, error in
            DispatchQueue.main.async {
                guard let self, !self.finished else { return }
                if let error {
                    if let authError = error as? ASWebAuthenticationSessionError,
                       authError.code == .canceledLogin {
                        self.finish(.failure(NSError(domain: "EasyNetOAuth", code: 5, userInfo: [
                            NSLocalizedDescriptionKey: "已取消 Cloudflare 登录",
                        ])))
                    } else {
                        self.finish(.failure(error))
                    }
                }
            }
        }
        session.presentationContextProvider = self
        session.prefersEphemeralWebBrowserSession = false
        self.session = session
        guard session.start() else {
            throw NSError(domain: "EasyNetOAuth", code: 6, userInfo: [
                NSLocalizedDescriptionKey: "无法打开 Cloudflare 登录页",
            ])
        }
        let work = DispatchWorkItem { [weak self] in
            self?.finish(.failure(NSError(domain: "EasyNetOAuth", code: 7, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录页加载超时：当前网络可能无法访问 dash.cloudflare.com，请改用 API Token 或稍后重试。",
            ])))
        }
        timeoutWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 30, execute: work)
    }

    private func receiveRequest(on connection: NWConnection, buffer: Data = Data()) {
        connection.stateUpdateHandler = { state in
            if case .failed = state { connection.cancel() }
        }
        connection.start(queue: .main)
        connection.receive(minimumIncompleteLength: 1, maximumLength: 16_384) { [weak self] data, _, isComplete, error in
            Task { @MainActor in
                var next = buffer
                if let data { next.append(data) }
                if next.count > 32_768 {
                    self?.respond(connection, status: "400 Bad Request", body: "Request too large")
                    return
                }
                if let text = String(data: next, encoding: .utf8), text.contains("\r\n\r\n") || isComplete || error != nil {
                    self?.handleRequest(text, connection: connection)
                } else {
                    self?.receiveRequest(on: connection, buffer: next)
                }
            }
        }
    }

    private func handleRequest(_ text: String, connection: NWConnection) {
        let firstLine = text.components(separatedBy: "\r\n").first ?? ""
        let parts = firstLine.split(separator: " ")
        guard parts.count >= 2, parts[0] == "GET",
              let components = URLComponents(string: "http://127.0.0.1:\(Self.port)\(parts[1])")
        else {
            respond(connection, status: "400 Bad Request", body: "Bad request")
            return
        }
        guard components.path == "/oauth/cloudflare" else {
            respond(connection, status: "404 Not Found", body: "Not found")
            return
        }
        let items = Dictionary(
            uniqueKeysWithValues: (components.queryItems ?? []).map { ($0.name, $0.value ?? "") }
        )
        if let error = items["error"], !error.isEmpty {
            let detail = items["error_description"].flatMap { $0.isEmpty ? nil : $0 } ?? error
            respond(connection, status: "200 OK", body: Self.finishHTML(message: "Cloudflare 登录未完成，请返回 EasyNet 重试。"))
            finish(.failure(NSError(domain: "EasyNetOAuth", code: 8, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录失败：\(detail)",
            ])))
            return
        }
        guard let code = items["code"], !code.isEmpty else {
            respond(connection, status: "400 Bad Request", body: "缺少授权码")
            finish(.failure(NSError(domain: "EasyNetOAuth", code: 9, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 未返回授权码，请重试",
            ])))
            return
        }
        guard items["state"] == expectedState else {
            respond(connection, status: "400 Bad Request", body: "State mismatch")
            finish(.failure(NSError(domain: "EasyNetOAuth", code: 10, userInfo: [
                NSLocalizedDescriptionKey: "Cloudflare 登录校验失败（state 不匹配），请重试",
            ])))
            return
        }
        respond(connection, status: "200 OK", body: Self.finishHTML(message: "Cloudflare 登录完成，可以返回 EasyNet。"))
        finish(.success(Authorization(code: code, codeVerifier: codeVerifier)))
    }

    private func respond(_ connection: NWConnection, status: String, body: String) {
        let html = body.hasPrefix("<!doctype") ? body : Self.pageHTML(message: body)
        let data = Data(html.utf8)
        let header = "HTTP/1.1 \(status)\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: \(data.count)\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
        var response = Data(header.utf8)
        response.append(data)
        connection.send(content: response, completion: .contentProcessed { _ in connection.cancel() })
    }

    private static func finishHTML(message: String) -> String {
        pageHTML(message: message)
    }

    private static func pageHTML(message: String) -> String {
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>EasyNet</title><style>body{font-family:-apple-system,BlinkMacSystemFont,\"PingFang SC\",sans-serif;background:#f2f2f7;color:#111;display:grid;place-items:center;min-height:100vh;margin:0}main{background:#fff;border-radius:16px;padding:24px;max-width:300px;text-align:center;box-shadow:0 8px 30px rgba(15,23,42,.1)}</style></head><body><main><h2>EasyNet Connect</h2><p>\(message)</p></main></body></html>"
    }

    private func finish(_ result: Result<Authorization, Error>) {
        guard !finished else { return }
        finished = true
        timeoutWork?.cancel()
        timeoutWork = nil
        listener?.cancel()
        listener = nil
        let activeSession = session
        session = nil
        let pending = continuation
        continuation = nil
        activeSession?.cancel()
        switch result {
        case .success(let authorization):
            pending?.resume(returning: authorization)
        case .failure(let error):
            pending?.resume(throwing: error)
        }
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
