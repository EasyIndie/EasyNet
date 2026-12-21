import Foundation

/// Swift wrapper over the shared C OAuth navigation policy used by both iOS
/// and macOS hosts.
enum CloudflareOAuthPolicy {
    static func isAllowedPage(_ url: URL) -> Bool {
        url.absoluteString.withCString { easynet_cloudflare_oauth_policy_is_allowed_url($0) != 0 }
    }

    static func isCallbackURL(_ url: URL, redirectURI: URL) -> Bool {
        url.absoluteString.withCString { actual in
            redirectURI.absoluteString.withCString { expected in
                easynet_cloudflare_oauth_policy_is_callback_url(actual, expected) != 0
            }
        }
    }

    static func isDashboardLanding(_ url: URL) -> Bool {
        url.absoluteString.withCString { easynet_cloudflare_oauth_policy_is_dashboard_landing($0) != 0 }
    }
}
