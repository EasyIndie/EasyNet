#ifndef EASYNET_CLOUDFLARE_OAUTH_POLICY_H
#define EASYNET_CLOUDFLARE_OAUTH_POLICY_H

#ifdef __cplusplus
extern "C" {
#endif

/// Shared navigation policy for the in-app Cloudflare OAuth browser.
/// Returns 1 for allowed URLs, 0 otherwise.
int easynet_cloudflare_oauth_policy_is_allowed_url(const char *url);
int easynet_cloudflare_oauth_policy_is_callback_url(const char *url, const char *redirect_uri);
int easynet_cloudflare_oauth_policy_is_dashboard_landing(const char *url);

#ifdef __cplusplus
}
#endif

#endif
