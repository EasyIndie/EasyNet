#import <Foundation/Foundation.h>
#import "cloudflare_oauth_policy.h"

static NSURL *policy_url(const char *value) {
    if (!value) return nil;
    NSString *text = [NSString stringWithUTF8String:value];
    if (!text.length) return nil;
    return [NSURL URLWithString:text];
}

int easynet_cloudflare_oauth_policy_is_allowed_url(const char *url) {
    NSURL *parsed = policy_url(url);
    NSString *scheme = parsed.scheme.lowercaseString;
    if ([scheme isEqualToString:@"about"]) return 1;
    return [scheme isEqualToString:@"https"] ? 1 : 0;
}

int easynet_cloudflare_oauth_policy_is_callback_url(const char *url, const char *redirect_uri) {
    NSURL *actualURL = policy_url(url);
    NSURL *expectedURL = policy_url(redirect_uri);
    if (!actualURL || !expectedURL) return 0;
    NSURLComponents *actual = [NSURLComponents componentsWithURL:actualURL resolvingAgainstBaseURL:NO];
    NSURLComponents *expected = [NSURLComponents componentsWithURL:expectedURL resolvingAgainstBaseURL:NO];
    if (!actual || !expected) return 0;
    BOOL samePort = (actual.port == expected.port) || (actual.port == nil && expected.port == nil);
    if (!samePort) return 0;
    return [actual.scheme.lowercaseString isEqualToString:expected.scheme.lowercaseString]
        && [actual.host.lowercaseString isEqualToString:expected.host.lowercaseString]
        && [actual.path isEqualToString:expected.path];
}

int easynet_cloudflare_oauth_policy_is_dashboard_landing(const char *url) {
    NSURL *parsed = policy_url(url);
    if (!parsed) return 0;
    NSString *path = parsed.path ?: @"";
    if (path.length == 0 || [path isEqualToString:@"/"] || [path isEqualToString:@"/home"]) return 1;
    NSString *first = [path stringByTrimmingCharactersInSet:[NSCharacterSet characterSetWithCharactersInString:@"/"]];
    NSRange slash = [first rangeOfString:@"/"];
    if (slash.location != NSNotFound) first = [first substringToIndex:slash.location];
    if (first.length != 32) return 0;
    NSCharacterSet *hex = [NSCharacterSet characterSetWithCharactersInString:@"0123456789abcdefABCDEF"];
    return [first rangeOfCharacterFromSet:[hex invertedSet]].location == NSNotFound ? 1 : 0;
}
