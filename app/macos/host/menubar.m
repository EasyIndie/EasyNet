#import <AppKit/AppKit.h>

typedef void (*easynet_menu_callback)(void);

static easynet_menu_callback g_toggle_callback = NULL;
static easynet_menu_callback g_show_callback = NULL;
static easynet_menu_callback g_quit_callback = NULL;

static NSStatusItem *g_status_item = nil;
static NSMenuItem *g_status_menu_item = nil;
static NSMenuItem *g_toggle_menu_item = nil;
static BOOL g_chinese = YES;
static BOOL g_connected = NO;
static BOOL g_busy = NO;
static NSString *g_server = @"";

@interface EasyNetMenuTarget : NSObject
- (void)toggleClicked:(id)sender;
- (void)showClicked:(id)sender;
- (void)quitClicked:(id)sender;
@end

@implementation EasyNetMenuTarget
- (void)toggleClicked:(id)sender {
    (void)sender;
    if (g_toggle_callback) g_toggle_callback();
}
- (void)showClicked:(id)sender {
    (void)sender;
    if (g_show_callback) g_show_callback();
}
- (void)quitClicked:(id)sender {
    (void)sender;
    if (g_quit_callback) g_quit_callback();
}
@end

static EasyNetMenuTarget *g_target = nil;

static NSImage *menu_symbol(NSString *name, NSString *description) {
    NSImage *image = [NSImage imageWithSystemSymbolName:name accessibilityDescription:description];
    if (image) image.template = YES;
    return image;
}

static void update_menu_on_main(NSString *status, NSString *server, NSString *detail, BOOL busy) {
    if (!g_status_item || !g_status_menu_item || !g_toggle_menu_item) return;
    BOOL connected = [status isEqualToString:@"connected"];
    BOOL connecting = [status isEqualToString:@"connecting"] || [status isEqualToString:@"disconnecting"];
    BOOL failed = [status isEqualToString:@"error"];
    g_connected = connected;
    g_busy = busy || connecting;
    g_server = server ?: @"";

    NSString *status_text;
    if (connected) {
        status_text = g_chinese
            ? (g_server.length ? [NSString stringWithFormat:@"已连接 · %@", g_server] : @"已连接")
            : (g_server.length ? [NSString stringWithFormat:@"Connected · %@", g_server] : @"Connected");
    } else if (connecting || busy) {
        status_text = g_chinese ? @"正在连接…" : @"Connecting…";
    } else if (failed) {
        NSString *reason = detail.length ? detail : (g_chinese ? @"VPN 连接失败" : @"VPN connection failed");
        status_text = g_chinese ? [NSString stringWithFormat:@"连接失败：%@", reason] : [NSString stringWithFormat:@"Connection failed: %@", reason];
    } else {
        status_text = g_chinese ? @"未连接" : @"Not connected";
    }
    g_status_menu_item.title = status_text;

    NSString *symbol = connected ? @"lock.shield.fill" : (failed ? @"exclamationmark.triangle" : (connecting ? @"arrow.triangle.2.circlepath" : @"lock.shield"));
    NSStatusBarButton *button = g_status_item.button;
    button.image = menu_symbol(symbol, @"EasyNet");
    button.imagePosition = NSImageLeading;
    button.title = connected ? (g_chinese ? @" 已连接" : @" On") : (connecting ? (g_chinese ? @" 连接中" : @" …") : (failed ? (g_chinese ? @" 失败" : @" Error") : @""));
    button.toolTip = [NSString stringWithFormat:@"EasyNet · %@", status_text];
    button.accessibilityLabel = status_text;

    if (connected || connecting) {
        g_toggle_menu_item.title = g_chinese ? @"断开连接" : @"Disconnect";
    } else if (g_server.length) {
        g_toggle_menu_item.title = g_chinese
            ? [NSString stringWithFormat:@"连接到 %@", g_server]
            : [NSString stringWithFormat:@"Connect to %@", g_server];
    } else {
        g_toggle_menu_item.title = g_chinese ? @"连接 VPN" : @"Connect VPN";
    }
    g_toggle_menu_item.enabled = !busy || connected;
}

void easynet_menu_init(easynet_menu_callback toggle, easynet_menu_callback show, easynet_menu_callback quit) {
    g_toggle_callback = toggle;
    g_show_callback = show;
    g_quit_callback = quit;
    dispatch_async(dispatch_get_main_queue(), ^{
        NSArray<NSString *> *languages = [NSLocale preferredLanguages];
        NSString *first = languages.firstObject ?: @"";
        g_chinese = [first.lowercaseString hasPrefix:@"zh"];
        g_target = [[EasyNetMenuTarget alloc] init];
        g_status_item = [[NSStatusBar systemStatusBar] statusItemWithLength:NSVariableStatusItemLength];
        g_status_item.button.image = menu_symbol(@"lock.shield", @"EasyNet");
        g_status_item.button.imagePosition = NSImageLeading;
        g_status_item.button.title = @"";

        NSMenu *menu = [[NSMenu alloc] initWithTitle:@"EasyNet"];
        menu.autoenablesItems = NO;
        g_status_menu_item = [[NSMenuItem alloc] initWithTitle:(g_chinese ? @"未连接" : @"Not connected") action:nil keyEquivalent:@""];
        g_status_menu_item.enabled = NO;
        [menu addItem:g_status_menu_item];

        g_toggle_menu_item = [[NSMenuItem alloc] initWithTitle:(g_chinese ? @"连接 VPN" : @"Connect VPN") action:@selector(toggleClicked:) keyEquivalent:@""];
        g_toggle_menu_item.target = g_target;
        [menu addItem:g_toggle_menu_item];
        [menu addItem:[NSMenuItem separatorItem]];

        NSMenuItem *open_item = [[NSMenuItem alloc] initWithTitle:(g_chinese ? @"打开 EasyNet" : @"Open EasyNet") action:@selector(showClicked:) keyEquivalent:@""];
        open_item.target = g_target;
        [menu addItem:open_item];

        NSMenuItem *quit_item = [[NSMenuItem alloc] initWithTitle:(g_chinese ? @"退出 EasyNet" : @"Quit EasyNet") action:@selector(quitClicked:) keyEquivalent:@""];
        quit_item.target = g_target;
        [menu addItem:quit_item];
        g_status_item.menu = menu;
        g_status_item.visible = YES;
    });
}

void easynet_menu_update(const char *status, const char *server, const char *detail, int busy) {
    NSString *status_text = status ? [NSString stringWithUTF8String:status] : @"disconnected";
    NSString *server_text = server ? [NSString stringWithUTF8String:server] : @"";
    NSString *detail_text = detail ? [NSString stringWithUTF8String:detail] : @"";
    dispatch_async(dispatch_get_main_queue(), ^{
        update_menu_on_main(status_text, server_text, detail_text, busy != 0);
    });
}

static void fallback_show_window_on_main(NSApplication *app) {
    NSWindow *best = nil;
    for (NSWindow *window in app.windows) {
        if ([window.title isEqualToString:@"EasyNet"]) {
            best = window;
            break;
        }
        if (!best && window.contentView && ![window isKindOfClass:[NSPanel class]]) best = window;
    }
    if (best) {
        if (best.isMiniaturized) [best deminiaturize:nil];
        [best makeKeyAndOrderFront:nil];
    }
}

void easynet_app_show_window(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        NSApplication *app = [NSApplication sharedApplication];
        if ([app respondsToSelector:@selector(activateIgnoringOtherApps:)]) {
            [app activateIgnoringOtherApps:YES];
        }
        if ([app.delegate respondsToSelector:@selector(applicationShouldHandleReopen:hasVisibleWindows:)]) {
            [app.delegate applicationShouldHandleReopen:app hasVisibleWindows:NO];
        } else {
            fallback_show_window_on_main(app);
        }
    });
}

int easynet_clipboard_set(const char *text) {
    if (!text) return 0;
    NSString *value = [NSString stringWithUTF8String:text];
    if (!value) return 0;
    __block int ok = 0;
    void (^write)(void) = ^{
        NSPasteboard *pasteboard = [NSPasteboard generalPasteboard];
        [pasteboard clearContents];
        ok = [pasteboard setString:value forType:NSPasteboardTypeString] ? 1 : 0;
    };
    if ([NSThread isMainThread]) {
        write();
    } else {
        dispatch_sync(dispatch_get_main_queue(), write);
    }
    return ok;
}
