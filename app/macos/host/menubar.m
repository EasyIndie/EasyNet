#import <AppKit/AppKit.h>

typedef void (*easynet_menu_action_callback)(const char *action, const char *arg1, const char *arg2);

static easynet_menu_action_callback g_action_callback = NULL;
static NSStatusItem *g_status_item = nil;
static NSMenu *g_menu = nil;
static BOOL g_chinese = YES;
static NSDictionary *g_model = nil;
static BOOL g_menu_open = NO;
static NSDictionary *g_deferred_model = nil;

static void update_menu_on_main(NSDictionary *model);

@interface EasyNetMenuTarget : NSObject <NSMenuDelegate>
- (void)performMenuAction:(NSMenuItem *)sender;
@end

@implementation EasyNetMenuTarget
- (void)menuWillOpen:(NSMenu *)menu {
    (void)menu;
    g_menu_open = YES;
}

- (void)menuDidClose:(NSMenu *)menu {
    (void)menu;
    g_menu_open = NO;
    if (g_deferred_model) {
        NSDictionary *pending = g_deferred_model;
        g_deferred_model = nil;
        update_menu_on_main(pending);
    }
}

- (void)performMenuAction:(NSMenuItem *)sender {
    if (!g_action_callback) return;
    NSDictionary *payload = [sender.representedObject isKindOfClass:[NSDictionary class]]
        ? sender.representedObject : @{};
    NSString *action = payload[@"action"] ?: @"";
    NSString *arg1 = payload[@"arg1"] ?: @"";
    NSString *arg2 = payload[@"arg2"] ?: @"";
    g_action_callback(action.UTF8String, arg1.UTF8String, arg2.UTF8String);
}
@end

static EasyNetMenuTarget *g_target = nil;

static NSString *localized(NSString *zh, NSString *en) {
    return g_chinese ? zh : en;
}

static NSImage *symbol(NSString *name) {
    NSImage *image = [NSImage imageWithSystemSymbolName:name accessibilityDescription:@"EasyNet"];
    if (image) image.template = YES;
    return image;
}

/// Custom template status icon: a soft shield with a state-specific inner mark.
static NSImage *status_icon(NSString *status) {
    const NSSize size = NSMakeSize(18, 18);
    NSImage *image = [[NSImage alloc] initWithSize:size];
    [image lockFocus];
    NSGraphicsContext *context = [NSGraphicsContext currentContext];
    [NSGraphicsContext saveGraphicsState];
    // AppKit's drawing origin is bottom-left; design coordinates below are
    // top-left based, so flip Y once for the whole icon.
    NSAffineTransform *flip = [NSAffineTransform transform];
    [flip translateXBy:0.0 yBy:size.height];
    [flip scaleXBy:1.0 yBy:-1.0];
    [flip concat];

    NSBezierPath *shield = [NSBezierPath bezierPath];
    [shield moveToPoint:NSMakePoint(9.0, 1.5)];
    [shield curveToPoint:NSMakePoint(15.1, 4.2)
           controlPoint1:NSMakePoint(11.3, 3.3)
           controlPoint2:NSMakePoint(13.3, 3.9)];
    [shield lineToPoint:NSMakePoint(15.1, 9.0)];
    [shield curveToPoint:NSMakePoint(9.0, 16.4)
           controlPoint1:NSMakePoint(15.1, 12.3)
           controlPoint2:NSMakePoint(12.6, 14.8)];
    [shield curveToPoint:NSMakePoint(2.9, 9.0)
           controlPoint1:NSMakePoint(5.4, 14.8)
           controlPoint2:NSMakePoint(2.9, 12.3)];
    [shield lineToPoint:NSMakePoint(2.9, 4.2)];
    [shield curveToPoint:NSMakePoint(9.0, 1.5)
           controlPoint1:NSMakePoint(4.7, 3.9)
           controlPoint2:NSMakePoint(6.7, 3.3)];
    [shield closePath];

    BOOL connected = [status isEqualToString:@"connected"];
    BOOL disconnecting = [status isEqualToString:@"disconnecting"];
    BOOL busy = [status isEqualToString:@"connecting"];
    BOOL failed = [status isEqualToString:@"error"];

    if (connected || disconnecting) {
        [[NSColor blackColor] setFill];
        [shield fill];
        CGContextRef cg = context.CGContext;
        CGContextSaveGState(cg);
        CGContextSetBlendMode(cg, kCGBlendModeClear);
        [[NSColor whiteColor] setStroke];
        NSBezierPath *cutout = [NSBezierPath bezierPath];
        if (connected) {
            [cutout moveToPoint:NSMakePoint(5.3, 9.2)];
            [cutout lineToPoint:NSMakePoint(7.9, 11.7)];
            [cutout lineToPoint:NSMakePoint(12.8, 6.5)];
        } else {
            // Filled shield with a clear dash: the connected form is draining.
            [cutout moveToPoint:NSMakePoint(7.1, 9.0)];
            [cutout lineToPoint:NSMakePoint(10.9, 9.0)];
            cutout.lineWidth = 2.0;
        }
        cutout.lineWidth = connected ? 2.05 : 2.0;
        cutout.lineCapStyle = NSLineCapStyleRound;
        cutout.lineJoinStyle = NSLineJoinStyleRound;
        [cutout stroke];
        CGContextRestoreGState(cg);
    } else {
        [[NSColor blackColor] setStroke];
        shield.lineWidth = 1.5;
        shield.lineJoinStyle = NSLineJoinStyleRound;
        [shield stroke];
        if (failed) {
            [[NSColor blackColor] setStroke];
            NSBezierPath *stem = [NSBezierPath bezierPath];
            [stem moveToPoint:NSMakePoint(9.0, 5.2)];
            [stem lineToPoint:NSMakePoint(9.0, 9.4)];
            stem.lineWidth = 1.8;
            stem.lineCapStyle = NSLineCapStyleRound;
            [stem stroke];
            [[NSColor blackColor] setFill];
            [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(8.05, 10.8, 1.9, 1.9)] fill];
        } else if (busy) {
            // Three progressive dots inside the shield: a calm, compact
            // "connecting" mark that matches the outline dash/check language.
            const CGFloat dotXs[3] = {6.1, 9.0, 11.9};
            const CGFloat dotAlphas[3] = {0.38, 0.68, 1.0};
            for (NSUInteger index = 0; index < 3; index++) {
                [[NSColor colorWithWhite:0.0 alpha:dotAlphas[index]] setFill];
                NSRect dotRect = NSMakeRect(dotXs[index] - 1.15, 7.85, 2.3, 2.3);
                [[NSBezierPath bezierPathWithOvalInRect:dotRect] fill];
            }
        } else {
            [[NSColor blackColor] setStroke];
            NSBezierPath *dash = [NSBezierPath bezierPath];
            [dash moveToPoint:NSMakePoint(7.2, 9.0)];
            [dash lineToPoint:NSMakePoint(10.8, 9.0)];
            dash.lineWidth = 1.8;
            dash.lineCapStyle = NSLineCapStyleRound;
            [dash stroke];
        }
    }
    [NSGraphicsContext restoreGraphicsState];
    [image unlockFocus];
    image.template = YES;
    return image;
}

static NSMenuItem *add_item(NSMenu *menu, NSString *title, NSDictionary *action, BOOL enabled, NSInteger state, NSImage *icon) {
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:title action:action ? @selector(performMenuAction:) : nil keyEquivalent:@""];
    if (action) {
        item.target = g_target;
        item.representedObject = action;
    }
    item.enabled = enabled;
    item.state = state;
    if (icon) item.image = icon;
    [menu addItem:item];
    return item;
}

static NSMenuItem *header_item(NSMenu *menu, NSString *title, BOOL bold, NSColor *color) {
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:title action:nil keyEquivalent:@""];
    NSFont *font = bold ? [NSFont systemFontOfSize:13 weight:NSFontWeightSemibold] : [NSFont systemFontOfSize:12 weight:NSFontWeightRegular];
    NSDictionary *attrs = @{
        NSFontAttributeName: font,
        NSForegroundColorAttributeName: color ?: NSColor.labelColor,
    };
    item.attributedTitle = [[NSAttributedString alloc] initWithString:title attributes:attrs];
    item.enabled = NO;
    [menu addItem:item];
    return item;
}

static NSString *target_text(NSDictionary *target) {
    if (![target isKindOfClass:[NSDictionary class]]) return @"";
    NSString *title = target[@"title"];
    return [title isKindOfClass:[NSString class]] ? title : @"";
}

static NSString *truncate_text(NSString *text, NSUInteger max_chars) {
    if (![text isKindOfClass:[NSString class]] || text.length <= max_chars) return text ?: @"";
    NSRange range = [text rangeOfComposedCharacterSequencesForRange:NSMakeRange(0, max_chars - 1)];
    return [[text substringToIndex:range.length] stringByAppendingString:@"…"];
}

static NSString *target_line(NSDictionary *target) {
    if (![target isKindOfClass:[NSDictionary class]]) return @"";
    NSString *title = target_text(target);
    if (!title.length) return @"";
    NSString *subtitle = [target[@"subtitle"] isKindOfClass:[NSString class]] ? target[@"subtitle"] : @"";
    NSString *node = [target[@"node"] isKindOfClass:[NSString class]] ? target[@"node"] : @"";
    NSMutableArray<NSString *> *parts = [NSMutableArray arrayWithObject:title];
    if (node.length) [parts addObject:node];
    else if (subtitle.length) [parts addObject:subtitle];
    return truncate_text([parts componentsJoinedByString:@" · "], 42);
}

static void update_menu_on_main(NSDictionary *model) {
    if (!g_status_item || !g_menu) return;
    // Never rebuild the menu while it is tracking: rebuilding an open NSMenu
    // can dismiss it immediately, which makes the status item feel unclickable
    // when another app is active.
    if (g_menu_open) {
        g_deferred_model = model;
        return;
    }
    g_model = model;
    NSString *status = [model[@"status"] isKindOfClass:[NSString class]] ? model[@"status"] : @"disconnected";
    NSString *detail = [model[@"detail"] isKindOfClass:[NSString class]] ? model[@"detail"] : @"";
    id active_raw = model[@"active"];
    id selected_raw = model[@"selected"];
    NSDictionary *active = [active_raw isKindOfClass:[NSDictionary class]] ? active_raw : nil;
    NSDictionary *selected = [selected_raw isKindOfClass:[NSDictionary class]] ? selected_raw : nil;
    NSArray *servers = [model[@"servers"] isKindOfClass:[NSArray class]] ? model[@"servers"] : @[];
    NSArray *profiles = [model[@"profiles"] isKindOfClass:[NSArray class]] ? model[@"profiles"] : @[];

    BOOL connected = [status isEqualToString:@"connected"];
    BOOL connecting = [status isEqualToString:@"connecting"];
    BOOL disconnecting = [status isEqualToString:@"disconnecting"];
    BOOL failed = [status isEqualToString:@"error"];
    BOOL active_state = connected || connecting || disconnecting;

    NSString *status_headline;
    if (connected) status_headline = localized(@"已连接", @"Connected");
    else if (disconnecting) status_headline = localized(@"正在断开…", @"Disconnecting…");
    else if (connecting) status_headline = localized(@"正在连接…", @"Connecting…");
    else if (failed) status_headline = localized(@"连接失败", @"Connection failed");
    else status_headline = localized(@"未连接", @"Not connected");

    NSString *active_line = target_line(active);
    NSString *selected_line = target_line(selected);

    NSString *tooltip = [NSString stringWithFormat:@"EasyNet · %@", status_headline];
    if (active_state && active_line.length) {
        tooltip = [NSString stringWithFormat:@"EasyNet · %@ · %@", status_headline, active_line];
    } else if (failed && detail.length) {
        tooltip = [NSString stringWithFormat:@"EasyNet · %@ · %@", status_headline, truncate_text(detail, 80)];
    }

    NSStatusBarButton *button = g_status_item.button;
    button.image = status_icon(status);
    button.imagePosition = NSImageLeading;
    button.imageScaling = NSImageScaleNone;
    if (@available(macOS 11.0, *)) {
        button.imageHugsTitle = YES;
    }
    button.font = [NSFont systemFontOfSize:11 weight:NSFontWeightMedium];
    if (connected) button.title = localized(@" 已连接", @" On");
    else if (disconnecting) button.title = localized(@" 断开中", @" Off");
    else if (connecting) button.title = localized(@" 连接中", @" …");
    else if (failed) button.title = localized(@" 失败", @" Error");
    else button.title = @"";
    button.toolTip = tooltip;
    button.accessibilityLabel = tooltip;

    [g_menu removeAllItems];

    header_item(g_menu, status_headline, YES, NSColor.labelColor);
    if (active_state && active_line.length) {
        header_item(g_menu, active_line, NO, NSColor.secondaryLabelColor);
    } else if (failed) {
        NSString *reason = detail.length ? detail : localized(@"请重试或打开 EasyNet 查看", @"Try again or open EasyNet");
        header_item(g_menu, truncate_text(reason, 46), NO, NSColor.secondaryLabelColor);
    } else if (selected_line.length) {
        header_item(g_menu, selected_line, NO, NSColor.secondaryLabelColor);
    }

    // Keep window activation near the status header and isolate Quit at the
    // bottom with a separator so the two actions are far apart.
    add_item(g_menu, localized(@"打开 EasyNet", @"Open EasyNet"),
             @{@"action": @"show"}, YES, 0, symbol(@"macwindow"));

    BOOL has_servers = servers.count > 0;
    BOOL has_profiles = profiles.count > 0;
    [g_menu addItem:[NSMenuItem separatorItem]];
    if (!has_servers && !has_profiles) {
        header_item(g_menu, localized(@"没有可用的服务器或订阅", @"No server or subscription available"),
                    NO, NSColor.secondaryLabelColor);
    }

    if (has_servers) {
        header_item(g_menu, localized(@"服务器", @"Servers"), NO, NSColor.secondaryLabelColor);
        for (NSDictionary *server in servers) {
            NSString *title = [server[@"title"] isKindOfClass:[NSString class]] ? server[@"title"] : @"";
            NSString *subtitle = [server[@"subtitle"] isKindOfClass:[NSString class]] ? server[@"subtitle"] : @"";
            BOOL active = [server[@"active"] boolValue];
            BOOL ready = [server[@"ready"] boolValue];
            NSString *line = subtitle.length ? [NSString stringWithFormat:@"%@ · %@", title, subtitle] : title;
            if (!ready) line = [line stringByAppendingString:localized(@" · 未部署", @" · not deployed")];
            NSMenuItem *item = add_item(g_menu, truncate_text(line, 34),
                                         @{@"action": @"connect", @"arg1": server[@"id"] ?: @""},
                                         YES, active ? NSControlStateValueOn : 0, nil);
            item.indentationLevel = 1;
        }
    }

    if (has_profiles) {
        if (has_servers) [g_menu addItem:[NSMenuItem separatorItem]];
        for (NSDictionary *profile in profiles) {
            NSArray *nodes = [profile[@"nodes"] isKindOfClass:[NSArray class]] ? profile[@"nodes"] : @[];
            if (nodes.count == 0) continue;
            NSString *profile_title = [profile[@"title"] isKindOfClass:[NSString class]] ? profile[@"title"] : @"";
            BOOL profile_active = [profile[@"active"] boolValue];
            header_item(g_menu, truncate_text(profile_title, 28), NO, NSColor.secondaryLabelColor);
            for (NSDictionary *node_item in nodes) {
                NSString *node_name = [node_item[@"name"] isKindOfClass:[NSString class]] ? node_item[@"name"] : @"";
                BOOL node_selected = [node_item[@"selected"] boolValue];
                BOOL node_active = profile_active && node_selected && active_state;
                NSMenuItem *item = add_item(g_menu, truncate_text(node_name, 32),
                                             @{@"action": @"toggle_node",
                                               @"arg1": profile[@"id"] ?: @"",
                                               @"arg2": node_item[@"id"] ?: @""},
                                             YES,
                                             node_active ? NSControlStateValueOn : 0,
                                             nil);
                item.indentationLevel = 1;
            }
        }
    }

    [g_menu addItem:[NSMenuItem separatorItem]];
    add_item(g_menu, localized(@"退出 EasyNet", @"Quit EasyNet"),
             @{@"action": @"quit"}, YES, 0, symbol(@"power"));
}

void easynet_menu_init(easynet_menu_action_callback action) {
    g_action_callback = action;
    dispatch_async(dispatch_get_main_queue(), ^{
        NSString *first = [NSLocale preferredLanguages].firstObject ?: @"";
        g_chinese = [first.lowercaseString hasPrefix:@"zh"];
        g_target = [[EasyNetMenuTarget alloc] init];
        g_status_item = [[NSStatusBar systemStatusBar] statusItemWithLength:NSVariableStatusItemLength];
        g_status_item.button.image = status_icon(@"disconnected");
        g_status_item.button.imagePosition = NSImageLeading;
        g_status_item.button.title = @"";
        g_menu = [[NSMenu alloc] initWithTitle:@"EasyNet"];
        g_menu.autoenablesItems = NO;
        g_menu.delegate = (id<NSMenuDelegate>)g_target;
        g_status_item.menu = g_menu;
        // Populate a usable menu immediately so the first click works even
        // while the host is still loading state in the background.
        update_menu_on_main(@{
            @"status": @"disconnected",
            @"detail": @"",
            @"busy": @NO,
            @"servers": @[],
            @"profiles": @[],
        });
        g_status_item.visible = YES;
    });
}

void easynet_menu_update(const char *model_json) {
    if (!model_json) return;
    NSData *data = [NSData dataWithBytes:model_json length:strlen(model_json)];
    NSError *error = nil;
    id parsed = [NSJSONSerialization JSONObjectWithData:data options:0 error:&error];
    if (![parsed isKindOfClass:[NSDictionary class]]) return;
    NSDictionary *model = parsed;
    dispatch_async(dispatch_get_main_queue(), ^{
        update_menu_on_main(model);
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

#include <fcntl.h>
#include <unistd.h>

int easynet_save_file(const char *name, const unsigned char *bytes, size_t len) {
    __block int result = 0;
    void (^save)(void) = ^{
        NSSavePanel *panel = [NSSavePanel savePanel];
        panel.nameFieldStringValue = [NSString stringWithUTF8String:name];
        if ([panel runModal] != NSModalResponseOK) return;
        const char *path = panel.URL.fileSystemRepresentation;
        int fd = open(path, O_WRONLY | O_CREAT | O_EXCL, 0600);
        if (fd < 0) { result = -1; return; }
        ssize_t count = write(fd, bytes, len);
        result = (close(fd) == 0 && count == (ssize_t)len) ? 1 : -1;
        if (result < 0) unlink(path);
    };
    if ([NSThread isMainThread]) save();
    else dispatch_sync(dispatch_get_main_queue(), save);
    return result;
}
