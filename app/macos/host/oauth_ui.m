#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>
#import <Foundation/Foundation.h>

static char *copy_json(NSDictionary *payload) {
    NSData *data = [NSJSONSerialization dataWithJSONObject:payload options:0 error:nil];
    if (!data) return strdup("{\"ok\":false,\"error\":\"json encode failed\"}");
    NSString *text = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
    return text ? strdup(text.UTF8String) : strdup("{\"ok\":false,\"error\":\"json encode failed\"}");
}

static char *oauth_error(NSString *message) {
    return copy_json(@{
        @"ok": @NO,
        @"error": message.length ? message : @"Cloudflare 登录失败",
    });
}

@interface EasyNetOAuthWindow : NSWindow
@property (nonatomic, copy) dispatch_block_t onCancel;
@end

@implementation EasyNetOAuthWindow
- (void)cancelOperation:(id)sender {
    (void)sender;
    if (self.onCancel) self.onCancel();
}
@end

@interface EasyNetOAuthController : NSObject <NSWindowDelegate, WKNavigationDelegate, WKUIDelegate>
@property (nonatomic, strong) NSURL *authURL;
@property (nonatomic, strong) NSURL *redirectURL;
@property (nonatomic, strong) WKWebView *webView;
@property (nonatomic, strong) EasyNetOAuthWindow *window;
@property (nonatomic, strong) NSProgressIndicator *spinner;
@property (nonatomic, assign) BOOL finished;
@property (nonatomic, assign) BOOL success;
@property (nonatomic, copy) NSString *resultValue;
@property (nonatomic, copy) NSString *errorMessage;
@property (nonatomic, assign) NSInteger recoveryAttempts;
@property (nonatomic, assign) BOOL recoveryInFlight;
@end

@implementation EasyNetOAuthController

- (instancetype)initWithAuthURL:(NSURL *)authURL redirectURL:(NSURL *)redirectURL {
    self = [super init];
    if (self) {
        _authURL = authURL;
        _redirectURL = redirectURL;
    }
    return self;
}

- (void)dealloc {
    @try {
        [self.webView removeObserver:self forKeyPath:@"URL"];
    } @catch (__unused NSException *exception) {
    }
}

- (BOOL)isAllowedPage:(NSURL *)url {
    NSString *scheme = url.scheme.lowercaseString;
    if ([scheme isEqualToString:@"about"]) return YES;
    return [scheme isEqualToString:@"https"];
}

- (BOOL)isCallbackURL:(NSURL *)url {
    NSURLComponents *actual = [NSURLComponents componentsWithURL:url resolvingAgainstBaseURL:NO];
    NSURLComponents *expected = [NSURLComponents componentsWithURL:self.redirectURL resolvingAgainstBaseURL:NO];
    if (!actual || !expected) return NO;
    return [actual.scheme.lowercaseString isEqualToString:expected.scheme.lowercaseString]
        && [actual.host.lowercaseString isEqualToString:expected.host.lowercaseString]
        && (actual.port == expected.port || [actual.port isEqualToNumber:expected.port])
        && [actual.path isEqualToString:expected.path];
}

- (BOOL)isDashboardLanding:(NSURL *)url {
    NSString *path = url.path ?: @"";
    if (path.length == 0 || [path isEqualToString:@"/"] || [path isEqualToString:@"/home"]) return YES;
    NSString *first = [path stringByTrimmingCharactersInSet:[NSCharacterSet characterSetWithCharactersInString:@"/"]];
    NSRange slash = [first rangeOfString:@"/"];
    if (slash.location != NSNotFound) first = [first substringToIndex:slash.location];
    if (first.length != 32) return NO;
    NSCharacterSet *hex = [NSCharacterSet characterSetWithCharactersInString:@"0123456789abcdefABCDEF"];
    return [first rangeOfCharacterFromSet:[hex invertedSet]].location == NSNotFound;
}

- (void)stopModal {
    [self.webView stopLoading];
    self.window.delegate = nil;
    [self.window orderOut:nil];
    [NSApp stopModalWithCode:0];
    NSEvent *event = [NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                        location:NSZeroPoint
                                   modifierFlags:0
                                       timestamp:0
                                    windowNumber:0
                                         context:nil
                                         subtype:0
                                           data1:0
                                           data2:0];
    [NSApp postEvent:event atStart:YES];
}

- (void)finishSuccess:(NSURL *)callbackURL {
    if (self.finished) return;
    self.finished = YES;
    self.success = YES;
    self.resultValue = callbackURL.absoluteString;
    [self stopModal];
}

- (void)finishError:(NSString *)message {
    if (self.finished) return;
    self.finished = YES;
    self.success = NO;
    self.errorMessage = message;
    [self stopModal];
}

- (void)cancel {
    [self finishError:@"已取消 Cloudflare 登录"];
}

- (void)evaluateURL:(NSURL *)url {
    if (self.finished || !url) return;
    if ([self isCallbackURL:url]) return;
    NSString *host = url.host.lowercaseString;
    if (![host isEqualToString:@"dash.cloudflare.com"] || ![self isDashboardLanding:url]) {
        self.recoveryInFlight = NO;
        return;
    }
    if (self.recoveryInFlight) return;
    if (self.recoveryAttempts >= 2) {
        self.recoveryInFlight = YES;
        [self finishError:@"Cloudflare 登录后未返回授权页面，请重试或改用 API Token"];
        return;
    }
    self.recoveryInFlight = YES;
    self.recoveryAttempts += 1;
    [self.webView loadRequest:[NSURLRequest requestWithURL:self.authURL]];
}

- (void)observeValueForKeyPath:(NSString *)keyPath ofObject:(id)object change:(NSDictionary *)change context:(void *)context {
    (void)context;
    if (object == self.webView && [keyPath isEqualToString:@"URL"]) {
        dispatch_async(dispatch_get_main_queue(), ^{
            [self evaluateURL:self.webView.URL];
        });
    }
}

- (NSString *)runAndReturnJSON {
    self.window = [[EasyNetOAuthWindow alloc] initWithContentRect:NSMakeRect(0, 0, 520, 680)
                                                         styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskResizable
                                                           backing:NSBackingStoreBuffered
                                                             defer:NO];
    self.window.title = @"Cloudflare";
    self.window.releasedWhenClosed = NO;
    self.window.delegate = self;
    self.window.minSize = NSMakeSize(420, 520);
    __weak EasyNetOAuthController *weakSelf = self;
    ((EasyNetOAuthWindow *)self.window).onCancel = ^{
        [weakSelf cancel];
    };

    WKWebViewConfiguration *configuration = [[WKWebViewConfiguration alloc] init];
    configuration.websiteDataStore = [WKWebsiteDataStore nonPersistentDataStore];
    configuration.preferences.javaScriptCanOpenWindowsAutomatically = YES;
    self.webView = [[WKWebView alloc] initWithFrame:NSZeroRect configuration:configuration];
    self.webView.navigationDelegate = self;
    self.webView.UIDelegate = self;
    self.webView.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    self.webView.frame = self.window.contentView.bounds;
    [self.window.contentView addSubview:self.webView];

    self.spinner = [[NSProgressIndicator alloc] initWithFrame:NSMakeRect(0, 0, 24, 24)];
    self.spinner.style = NSProgressIndicatorStyleSpinning;
    self.spinner.controlSize = NSControlSizeSmall;
    self.spinner.indeterminate = YES;
    self.spinner.translatesAutoresizingMaskIntoConstraints = NO;
    [self.window.contentView addSubview:self.spinner];
    [NSLayoutConstraint activateConstraints:@[
        [self.spinner.centerXAnchor constraintEqualToAnchor:self.window.contentView.centerXAnchor],
        [self.spinner.centerYAnchor constraintEqualToAnchor:self.window.contentView.centerYAnchor],
    ]];
    [self.spinner startAnimation:nil];

    [self.webView addObserver:self forKeyPath:@"URL" options:NSKeyValueObservingOptionNew context:NULL];
    [self.window center];
    [self.window makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
    [self.webView loadRequest:[NSURLRequest requestWithURL:self.authURL]];
    [NSApp runModalForWindow:self.window];

    if (self.finished && self.success && self.resultValue.length) {
        return [self jsonStringForPayload:@{
            @"ok": @YES,
            @"callback_url": self.resultValue,
        }];
    }
    return [self jsonStringForPayload:@{
        @"ok": @NO,
        @"error": self.errorMessage.length ? self.errorMessage : @"Cloudflare 登录失败",
    }];
}

- (NSString *)jsonStringForPayload:(NSDictionary *)payload {
    NSData *data = [NSJSONSerialization dataWithJSONObject:payload options:0 error:nil];
    return data ? [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding] : @"{}";
}

- (void)windowWillClose:(NSNotification *)notification {
    (void)notification;
    [self cancel];
}

- (void)webView:(WKWebView *)webView didStartProvisionalNavigation:(WKNavigation *)navigation {
    (void)webView; (void)navigation;
    [self.spinner startAnimation:nil];
    self.spinner.hidden = NO;
}

- (void)webView:(WKWebView *)webView didFinishNavigation:(WKNavigation *)navigation {
    (void)webView; (void)navigation;
    [self.spinner stopAnimation:nil];
    self.spinner.hidden = YES;
    [self evaluateURL:webView.URL];
}

- (void)webView:(WKWebView *)webView didFailProvisionalNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    (void)webView; (void)navigation;
    if (error.domain == NSURLErrorDomain && error.code == NSURLErrorCancelled) return;
    [self.spinner stopAnimation:nil];
    self.spinner.hidden = YES;
    [self finishError:error.localizedDescription];
}

- (void)webView:(WKWebView *)webView didFailNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    (void)webView; (void)navigation;
    if (error.domain == NSURLErrorDomain && error.code == NSURLErrorCancelled) return;
    [self finishError:error.localizedDescription];
}

- (void)webView:(WKWebView *)webView
    decidePolicyForNavigationAction:(WKNavigationAction *)navigationAction
                    decisionHandler:(void (^)(WKNavigationActionPolicy))decisionHandler {
    NSURL *url = navigationAction.request.URL;
    if (!url) {
        decisionHandler(WKNavigationActionPolicyCancel);
        return;
    }
    BOOL isMainFrame = navigationAction.targetFrame ? navigationAction.targetFrame.isMainFrame : YES;
    if ([self isCallbackURL:url]) {
        decisionHandler(WKNavigationActionPolicyCancel);
        if (isMainFrame) [self finishSuccess:url];
        return;
    }
    if (![self isAllowedPage:url]) {
        decisionHandler(WKNavigationActionPolicyCancel);
        if (isMainFrame) {
            NSString *scheme = url.scheme ?: @"未知";
            [self finishError:[NSString stringWithFormat:@"Cloudflare 登录页尝试使用不安全的协议（%@）", scheme]];
        }
        return;
    }
    if (isMainFrame) [self evaluateURL:url];
    decisionHandler(WKNavigationActionPolicyAllow);
}

- (WKWebView *)webView:(WKWebView *)webView
    createWebViewWithConfiguration:(WKWebViewConfiguration *)configuration
               forNavigationAction:(WKNavigationAction *)navigationAction
                    windowFeatures:(WKWindowFeatures *)windowFeatures {
    (void)configuration; (void)windowFeatures;
    if (navigationAction.targetFrame == nil && navigationAction.request.URL && [self isAllowedPage:navigationAction.request.URL]) {
        [webView loadRequest:navigationAction.request];
    }
    return nil;
}

@end

char *easynet_oauth_present(const char *auth_url_c, const char *redirect_uri_c) {
    NSString *authString = auth_url_c ? [NSString stringWithUTF8String:auth_url_c] : @"";
    NSString *redirectString = redirect_uri_c ? [NSString stringWithUTF8String:redirect_uri_c] : @"";
    NSURL *authURL = [NSURL URLWithString:authString];
    NSURL *redirectURL = [NSURL URLWithString:redirectString];
    if (!authURL || ![authURL.scheme.lowercaseString isEqualToString:@"https"] || !redirectURL) {
        return oauth_error(@"无法生成 Cloudflare 登录地址");
    }
    __block NSString *json = nil;
    void (^run)(void) = ^{
        @autoreleasepool {
            EasyNetOAuthController *controller = [[EasyNetOAuthController alloc] initWithAuthURL:authURL redirectURL:redirectURL];
            json = [controller runAndReturnJSON];
        }
    };
    if ([NSThread isMainThread]) {
        run();
    } else {
        dispatch_sync(dispatch_get_main_queue(), run);
    }
    return strdup(json ? json.UTF8String : "{\"ok\":false,\"error\":\"Cloudflare 登录失败\"}");
}
