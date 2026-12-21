import Foundation

/// Shared navigation policy for the in-app Cloudflare OAuth browser.
/// PKCE, state, callback parsing and token exchange live in the Rust mobile
/// bridge (`dns.oauth_begin` / `dns.oauth_complete`).
enum CloudflareOAuthPolicy {
    static func isAllowedPage(_ url: URL) -> Bool {
        guard let scheme = url.scheme?.lowercased() else { return false }
        if scheme == "about" { return true }
        // Cloudflare login may cross SSO / identity providers; keep embedded
        // navigation HTTPS-only. The loopback callback is intercepted first.
        return scheme == "https"
    }

    static func isCallbackURL(_ url: URL, redirectURI: URL) -> Bool {
        guard let actual = URLComponents(url: url, resolvingAgainstBaseURL: false),
              let expected = URLComponents(url: redirectURI, resolvingAgainstBaseURL: false)
        else { return false }
        return actual.scheme?.lowercased() == expected.scheme?.lowercased()
            && actual.host?.lowercased() == expected.host?.lowercased()
            && actual.port == expected.port
            && actual.path == expected.path
    }

    static func isDashboardLanding(_ url: URL) -> Bool {
        let path = url.path
        if path.isEmpty || path == "/" || path == "/home" { return true }
        let first = path.split(separator: "/").first.map(String.init) ?? ""
        return first.count == 32 && first.allSatisfy { $0.isHexDigit }
    }
}
