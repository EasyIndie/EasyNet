#import <AppKit/AppKit.h>

typedef void (*easynet_menu_action_callback)(const char *action, const char *arg1, const char *arg2);

static easynet_menu_action_callback g_action_callback = NULL;
static NSStatusItem *g_status_item = nil;
static NSMenu *g_menu = nil;
static BOOL g_chinese = YES;
static NSDictionary *g_model = nil;

@interface EasyNetMenuTarget : NSObject
- (void)performMenuAction:(NSMenuItem *)sender;
@end

@implementation EasyNetMenuTarget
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
    BOOL busy = [status isEqualToString:@"connecting"] || [status isEqualToString:@"disconnecting"];
    BOOL failed = [status isEqualToString:@"error"];

    if (connected) {
        [[NSColor blackColor] setFill];
        [shield fill];
        CGContextRef cg = context.CGContext;
        CGContextSaveGState(cg);
        CGContextSetBlendMode(cg, kCGBlendModeClear);
        [[NSColor whiteColor] setStroke];
        NSBezierPath *check = [NSBezierPath bezierPath];
        [check moveToPoint:NSMakePoint(5.3, 9.2)];
        [check lineToPoint:NSMakePoint(7.9, 11.7)];
        [check lineToPoint:NSMakePoint(12.8, 6.5)];
        check.lineWidth = 2.05;
        check.lineCapStyle = NSLineCapStyleRound;
        check.lineJoinStyle = NSLineJoinStyleRound;
        [check stroke];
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
            [[NSColor blackColor] setStroke];
            NSBezierPath *arc = [NSBezierPath bezierPath];
            [arc appendBezierPathWithArcWithCenter:NSMakePoint(9.0, 9.2)
                                            radius:3.2
                                        startAngle:-50.0
                                          endAngle:225.0
                                         clockwise:NO];
            arc.lineWidth = 1.75;
            arc.lineCapStyle = NSLineCapStyleRound;
            [arc stroke];
            [[NSColor blackColor] setFill];
            [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(11.7, 11.5, 1.8, 1.8)] fill];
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

static void update_menu_on_main(NSDictionary *model) {
    if (!g_status_item || !g_menu) return;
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
    BOOL connecting = [status isEqualToString:@"connecting"] || [status isEqualToString:@"disconnecting"];
    BOOL failed = [status isEqualToString:@"error"];
    BOOL busy = connecting || [model[@"busy"] boolValue];

    NSString *status_headline;
    if (connected) status_headline = localized(@"已连接", @"Connected");
    else if (connecting || busy) status_headline = localized(@"正在连接…", @"Connecting…");
    else if (failed) status_headline = localized(@"连接失败", @"Connection failed");
    else status_headline = localized(@"未连接", @"Not connected");

    NSString *active_title = target_text(active);
    NSString *active_subtitle = [active[@"subtitle"] isKindOfClass:[NSString class]] ? active[@"subtitle"] : @"";
    NSString *active_node = [active[@"node"] isKindOfClass:[NSString class]] ? active[@"node"] : @"";
    NSString *selected_title = target_text(selected);
    NSString *selected_subtitle = [selected[@"subtitle"] isKindOfClass:[NSString class]] ? selected[@"subtitle"] : @"";
    NSString *selected_node = [selected[@"node"] isKindOfClass:[NSString class]] ? selected[@"node"] : @"";

    NSString *tooltip = status_headline;
    if ((connected || connecting) && active_title.length) {
        tooltip = active_node.length
            ? [NSString stringWithFormat:@"%@%@ · %@ · %@", @"EasyNet · ", status_headline, active_title, active_node]
            : [NSString stringWithFormat:@"%@%@ · %@", @"EasyNet · ", status_headline, active_title];
    } else if (failed && detail.length) {
        tooltip = [NSString stringWithFormat:@"EasyNet · %@ · %@", status_headline, detail];
    } else {
        tooltip = [NSString stringWithFormat:@"EasyNet · %@", status_headline];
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
    else if (connecting || busy) button.title = localized(@" 连接中", @" …");
    else if (failed) button.title = localized(@" 失败", @" Error");
    else button.title = @"";
    button.toolTip = tooltip;
    button.accessibilityLabel = tooltip;

    [g_menu removeAllItems];

    header_item(g_menu, status_headline, YES, NSColor.labelColor);
    if ((connected || connecting) && active_title.length) {
        NSString *active_line = active_subtitle.length
            ? [NSString stringWithFormat:@"%@ · %@", active_title, active_subtitle]
            : active_title;
        header_item(g_menu, localized([NSString stringWithFormat:@"目标：%@", active_line],
                                      [NSString stringWithFormat:@"Target: %@", active_line]), NO, NSColor.secondaryLabelColor);
        if (active_node.length) {
            header_item(g_menu, localized([NSString stringWithFormat:@"节点：%@", active_node],
                                          [NSString stringWithFormat:@"Node: %@", active_node]), NO, NSColor.secondaryLabelColor);
        }
    } else if (failed) {
        NSString *reason = detail.length ? detail : localized(@"请重试或打开 EasyNet 查看", @"Try again or open EasyNet");
        if (reason.length > 84) reason = [[reason substringToIndex:84] stringByAppendingString:@"…"];
        header_item(g_menu, reason, NO, NSColor.secondaryLabelColor);
    } else if (selected_title.length) {
        NSString *line = selected_node.length
            ? localized([NSString stringWithFormat:@"当前：%@ · %@", selected_title, selected_node],
                        [NSString stringWithFormat:@"Current: %@ · %@", selected_title, selected_node])
            : localized([NSString stringWithFormat:@"当前：%@", selected_title],
                        [NSString stringWithFormat:@"Current: %@", selected_title]);
        header_item(g_menu, line, NO, NSColor.secondaryLabelColor);
    }

    NSDictionary *toggle_action;
    NSString *toggle_title;
    BOOL toggle_enabled = YES;
    if (connected || connecting) {
        toggle_action = @{@"action": @"disconnect"};
        toggle_title = localized(@"断开连接", @"Disconnect");
    } else if (selected_title.length) {
        toggle_action = @{@"action": @"connect", @"arg1": selected[@"id"] ?: @""};
        NSString *selected_line = selected_node.length
            ? [NSString stringWithFormat:@"%@ · %@", selected_title, selected_node]
            : (selected_subtitle.length ? [NSString stringWithFormat:@"%@ · %@", selected_title, selected_subtitle] : selected_title);
        toggle_title = localized([NSString stringWithFormat:@"连接到 %@", selected_line],
                                 [NSString stringWithFormat:@"Connect to %@", selected_line]);
    } else {
        toggle_action = nil;
        toggle_title = localized(@"没有可用的服务器或订阅", @"No server or subscription available");
        toggle_enabled = NO;
    }
    add_item(g_menu, toggle_title,
             toggle_action,
             toggle_enabled && (!busy || connected),
             0,
             symbol(connected || connecting ? @"bolt.slash" : @"bolt"));

    [g_menu addItem:[NSMenuItem separatorItem]];

    // Servers submenu
    NSMenuItem *servers_root = add_item(g_menu, localized([NSString stringWithFormat:@"服务器（%lu）", (unsigned long)servers.count],
                                                          [NSString stringWithFormat:@"Servers (%lu)", (unsigned long)servers.count]),
                                        nil, YES, 0, symbol(@"server.rack"));
    NSMenu *servers_menu = [[NSMenu alloc] initWithTitle:@""];
    servers_menu.autoenablesItems = NO;
    if (servers.count == 0) {
        add_item(servers_menu, localized(@"暂无服务器", @"No servers"), nil, NO, 0, nil);
    } else {
        for (NSDictionary *server in servers) {
            NSString *title = server[@"title"] ?: @"";
            NSString *subtitle = server[@"subtitle"] ?: @"";
            NSString *line = subtitle.length ? [NSString stringWithFormat:@"%@ · %@", title, subtitle] : title;
            BOOL active = [server[@"active"] boolValue];
            BOOL ready = [server[@"ready"] boolValue];
            BOOL selected = [server[@"selected"] boolValue];
            NSInteger state = active ? NSControlStateValueOn : 0;
            NSString *suffix = !ready ? localized(@"（未部署）", @" (not deployed)") : (selected && !active ? localized(@"（当前）", @" (current)") : @"");
            add_item(servers_menu, [line stringByAppendingString:suffix],
                     @{@"action": @"connect", @"arg1": server[@"id"] ?: @""},
                     YES, state, nil);
        }
    }
    servers_root.submenu = servers_menu;

    // Subscriptions submenu with per-profile node submenus
    NSMenuItem *profiles_root = add_item(g_menu, localized([NSString stringWithFormat:@"订阅（%lu）", (unsigned long)profiles.count],
                                                           [NSString stringWithFormat:@"Subscriptions (%lu)", (unsigned long)profiles.count]),
                                         nil, YES, 0, symbol(@"dot.radiowaves.left.and.right"));
    NSMenu *profiles_menu = [[NSMenu alloc] initWithTitle:@""];
    profiles_menu.autoenablesItems = NO;
    if (profiles.count == 0) {
        add_item(profiles_menu, localized(@"暂无导入订阅", @"No imported subscriptions"), nil, NO, 0, nil);
    } else {
        for (NSDictionary *profile in profiles) {
            NSString *title = profile[@"title"] ?: @"";
            NSString *node = profile[@"node"] ?: @"";
            BOOL active = [profile[@"active"] boolValue];
            NSArray *nodes = profile[@"nodes"] ?: @[];
            NSString *profile_title = node.length ? [NSString stringWithFormat:@"%@ · %@", title, node] : title;
            NSMenuItem *profile_item = add_item(profiles_menu, profile_title, nil, YES, active ? NSControlStateValueOn : 0, nil);
            NSMenu *node_menu = [[NSMenu alloc] initWithTitle:@""];
            node_menu.autoenablesItems = NO;
            BOOL has_nodes = nodes.count > 0;
            if (active) {
                add_item(node_menu, localized(@"断开连接", @"Disconnect"),
                         @{@"action": @"disconnect"}, YES, 0, symbol(@"bolt.slash"));
            } else {
                add_item(node_menu, localized([NSString stringWithFormat:@"连接到 %@", title],
                                              [NSString stringWithFormat:@"Connect to %@", title]),
                         @{@"action": @"connect", @"arg1": profile[@"id"] ?: @""},
                         has_nodes, 0, symbol(@"bolt"));
            }
            if (node.length) {
                header_item(node_menu, localized([NSString stringWithFormat:@"当前节点：%@", node],
                                                 [NSString stringWithFormat:@"Current node: %@", node]),
                            NO, NSColor.secondaryLabelColor);
            } else if (!has_nodes) {
                header_item(node_menu, localized(@"没有可用节点", @"No supported nodes"), NO, NSColor.secondaryLabelColor);
            }
            if (has_nodes) {
                [node_menu addItem:[NSMenuItem separatorItem]];
                for (NSDictionary *node_item in nodes) {
                    NSString *node_name = node_item[@"name"] ?: node_item[@"id"] ?: @"";
                    BOOL selected = [node_item[@"selected"] boolValue];
                    add_item(node_menu,
                             node_name,
                             @{@"action": @"select_node",
                               @"arg1": profile[@"id"] ?: @"",
                               @"arg2": node_item[@"id"] ?: @""},
                             YES,
                             selected ? NSControlStateValueOn : 0,
                             nil);
                }
            }
            profile_item.submenu = node_menu;
        }
    }
    profiles_root.submenu = profiles_menu;

    [g_menu addItem:[NSMenuItem separatorItem]];

    add_item(g_menu, localized(@"打开 EasyNet", @"Open EasyNet"),
             @{@"action": @"show"}, YES, 0, symbol(@"macwindow"));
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
        g_status_item.menu = g_menu;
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
