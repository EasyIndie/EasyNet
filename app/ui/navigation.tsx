import { Image, PanResponder, Text, token, View } from "nsh";
import connectIcon from "./icons/connect.svg";
import serversIcon from "./icons/servers.svg";
import settingsIcon from "./icons/settings.svg";
import { Badge } from "./components";
import { tr, isAndroid, vpnBadgeLabel } from "./env";
import { adaptiveLayout, textSize } from "./layout";
import { servers, selected, vpn, tab, tabOrder, switchTab, connected } from "./state";
import type { TabId } from "./state";

export function Tabs(props: { variant: "desktop" | "landscape" | "floating" | "watch" }) {
  const items = [
    ["connect", "连接", "Connect", connectIcon],
    ["servers", "服务器", "Servers", serversIcon],
    ["settings", "设置", "Settings", settingsIcon],
  ] as const;
  let barWidth = 0;
  let dragStart = 0;
  let dragIndex = 0;
  let didDrag = false;
  const applyDrag = (dx: number) => {
    const step = barWidth > 0 ? barWidth / 3 : 110;
    const next = Math.max(0, Math.min(2, dragStart + Math.round(dx / step)));
    if (next === dragIndex && next === tabOrder.indexOf(tab())) return;
    dragIndex = next;
    if (tabOrder[next] !== tab()) switchTab(tabOrder[next]);
  };
  const responder = PanResponder.create({
    onStartShouldSetPanResponder: () => false,
    onMoveShouldSetPanResponder: (_e, g) => Math.abs(g.dx) > 8 && Math.abs(g.dx) > Math.abs(g.dy) * 1.2,
    onPanResponderGrant: () => {
      didDrag = true;
      dragIndex = dragStart;
      if (tabOrder[dragStart] !== tab()) switchTab(tabOrder[dragStart]);
    },
    onPanResponderMove: (_e, g) => applyDrag(g.dx),
    onPanResponderRelease: (_e, g) => {
      applyDrag(g.dx);
    },
    onPanResponderTerminate: () => {
      didDrag = false;
    },
    onPanResponderTerminationRequest: () => false,
    onShouldBlockNativeResponder: () => true,
  });
  const activeClass = props.variant === "desktop" ? "bg-primary/10" : props.variant === "landscape" || props.variant === "watch" ? "bg-primary/15" : (isAndroid ? "bg-primary/15" : "bg-primary/10");
  const tabHeight = () => {
    if (props.variant === "desktop") return 32;
    if (props.variant === "watch") return adaptiveLayout().controlHeight;
    return Math.max(44, adaptiveLayout().controlHeight);
  };
  const iconSize = () => {
    const base = props.variant === "watch" ? 15 : props.variant === "desktop" ? 16 : props.variant === "landscape" ? 18 : 20;
    return textSize(base);
  };
  const labelBase = () => {
    if (props.variant === "desktop") return 13;
    if (props.variant === "watch") return 10;
    if (adaptiveLayout().isTV) return 14;
    return 11;
  };
  return (
    <View
      {...responder.panHandlers}
      onLayout={(e) => { barWidth = e.bounds.width; }}
      style={{ flexDirection: "row", gap: props.variant === "desktop" ? 4 : 2, flex: 1, minWidth: 0, alignSelf: "stretch" }}
    >
      {items.map(([id, zhLabel, enLabel, icon], index) => (
        <View
          testID={`tab-${id}`}
          role="tab"
          accessibilityState={{ selected: tab() === id }}
          android={props.variant === "floating" ? { ripple: { color: "rgba(0,0,0,0.12)", borderless: false } } : undefined}
          onPressDown={() => {
            didDrag = false;
            dragStart = index;
            dragIndex = index;
          }}
          onPress={() => {
            if (didDrag) return;
            switchTab(id);
          }}
          class={tab() === id ? activeClass : ""}
          style={{
            flex: 1,
            minWidth: 0,
            minHeight: tabHeight(),
            flexDirection: props.variant === "desktop" ? "row" : "column",
            alignItems: "center",
            justifyContent: "center",
            gap: props.variant === "desktop" ? 6 : 2,
            paddingTop: props.variant === "desktop" ? 4 : (props.variant === "floating" ? 5 : (adaptiveLayout().isTV ? 8 : 3)),
            paddingBottom: props.variant === "desktop" ? 4 : (props.variant === "floating" ? 5 : (adaptiveLayout().isTV ? 8 : 3)),
            paddingLeft: props.variant === "desktop" ? 8 : 4,
            paddingRight: props.variant === "desktop" ? 8 : 4,
            borderRadius: props.variant === "desktop" ? 8 : 999,
          }}
        >
          <Image
            testID={`tab-icon-${id}`}
            src={icon}
            accessible={false}
            style={{
              width: iconSize(),
              height: iconSize(),
              flexShrink: 0,
              tintColor: tab() === id ? token("primary") : token("muted-foreground"),
            }}
          />
          <Text
            class={tab() === id ? "text-primary" : "text-muted-foreground"}
            style={{ fontSize: textSize(labelBase()), fontWeight: tab() === id ? "700" : "500", lineHeight: textSize(labelBase() + 3), numberOfLines: 1 }}
          >
            {tr(zhLabel, enLabel)}
          </Text>
        </View>
      ))}
    </View>
  );
}

export function AppHeader(props: { layout: "desktop" | "embedded" }) {
  if (props.layout === "desktop") {
    return (
      <View
        class="border-b border-border"
        style={{ paddingLeft: 28, paddingRight: 28, paddingTop: 12, paddingBottom: 10, gap: 8 }}
      >
        <View style={{ flexDirection: "row", alignItems: "center", gap: 8, flexWrap: "wrap", minHeight: 34 }}>
          <Text class="text-foreground" style={{ fontSize: textSize(22), fontWeight: "700" }}>EasyNet</Text>
          <Badge
            testID="vpn-status-badge"
            dot
            label={vpnBadgeLabel(vpn().status)}
            tone={vpn().status === "connected" ? "success" : vpn().status === "error" ? "danger" : (vpn().status === "connecting" || vpn().status === "authorizing") ? "info" : "muted"}
          />
        </View>
        <View class="rounded-xl border border-border bg-muted" style={{ flexDirection: "row", gap: 4, padding: 3 }}>
          <Tabs variant="desktop" />
        </View>
      </View>
    );
  }
  return (
    <View style={{ gap: 8 }}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 8, flexWrap: "wrap", minHeight: 30 }}>
        <Text class="text-foreground" style={{ fontSize: textSize(22), fontWeight: "700" }}>EasyNet</Text>
        <Badge
          testID="vpn-status-badge"
          dot
          label={vpnBadgeLabel(vpn().status)}
          tone={vpn().status === "connected" ? "success" : vpn().status === "error" ? "danger" : (vpn().status === "connecting" || vpn().status === "authorizing") ? "info" : "muted"}
        />
      </View>
    </View>
  );
}

export function LandscapeBar() {
  return (
    <View
      testID="landscape-bar"
      style={{
        paddingTop: adaptiveLayout().isTV ? 12 : 4,
        paddingBottom: adaptiveLayout().isTV ? 12 : 4,
      }}
    >
      <View style={{ width: "100%", alignItems: "center", paddingLeft: adaptiveLayout().pagePadding, paddingRight: adaptiveLayout().pagePadding }}>
        <View
          class="border border-border/50 bg-background/35"
          ios={{ backdropMaterial: "thick" }}
          style={{
            width: "100%",
            maxWidth: adaptiveLayout().topBarMaxWidth,
            flexDirection: "row",
            alignItems: "center",
            gap: 8,
            paddingLeft: adaptiveLayout().isTV ? 24 : 12,
            paddingRight: adaptiveLayout().isTV ? 12 : 4,
            paddingTop: adaptiveLayout().isTV ? 10 : 2,
            paddingBottom: adaptiveLayout().isTV ? 10 : 2,
            borderRadius: 999,
            backdropFilter: "blur(24px)",
            backgroundImage: "linear-gradient(180deg, rgba(255,255,255,0.16) 0%, rgba(255,255,255,0.03) 48%, rgba(255,255,255,0.08) 100%)",
            glassEffect: "regular interactive",
            boxShadow: "0 6px 24px rgba(0,0,0,0.18), inset 0 1px 0 rgba(255,255,255,0.24)",
          }}
        >
          <Text class="text-foreground" style={{ fontSize: textSize(adaptiveLayout().isTV ? 18 : 16), fontWeight: "700" }}>EasyNet</Text>
          <Badge
            testID="vpn-status-badge"
            dot
            label={vpnBadgeLabel(vpn().status)}
            tone={vpn().status === "connected" ? "success" : vpn().status === "error" ? "danger" : (vpn().status === "connecting" || vpn().status === "authorizing") ? "info" : "muted"}
          />
          <View style={{ flexDirection: "row", gap: 2, flexGrow: 1, flexShrink: 1, flexBasis: 0, maxWidth: adaptiveLayout().isTV ? 560 : 440, marginLeft: "auto" }}>
            <Tabs variant="landscape" />
          </View>
        </View>
      </View>
    </View>
  );
}

export function FloatingTabBar() {
  return (
    <View
      testID="floating-tab-bar"
      style={{
        width: "100%",
        alignItems: "center",
        paddingLeft: 16,
        paddingRight: 16,
        paddingBottom: 8,
      }}
    >
      <View
        class="border border-border/50 bg-background/35"
        ios={{ backdropMaterial: "thick" }}
        style={{
          width: "100%",
          maxWidth: adaptiveLayout().floatingTabMaxWidth,
          flexDirection: "row",
          gap: 2,
          padding: 4,
          borderRadius: 999,
          backdropFilter: "blur(24px)",
          backgroundImage: "linear-gradient(180deg, rgba(255,255,255,0.16) 0%, rgba(255,255,255,0.03) 48%, rgba(255,255,255,0.08) 100%)",
          glassEffect: "regular interactive",
          boxShadow: "0 8px 28px rgba(0,0,0,0.20), inset 0 1px 0 rgba(255,255,255,0.24)",
        }}
      >
        <Tabs variant="floating" />
      </View>
    </View>
  );
}

export function WatchBar() {
  return (
    <View
      testID="watch-bar"
      class="border-b border-border bg-card"
      style={{ paddingLeft: 6, paddingRight: 6, paddingTop: 4, paddingBottom: 4 }}
    >
      <Tabs variant="watch" />
    </View>
  );
}

export function Sidebar() {
  const items = [
    ["connect", "连接", "Connect", connectIcon],
    ["servers", "服务器", "Servers", serversIcon],
    ["settings", "设置", "Settings", settingsIcon],
  ] as const;
  return (
    <View
      testID="sidebar"
      class="border-r border-border bg-card"
      style={{
        width: adaptiveLayout().sidebarWidth,
        flexShrink: 0,
        alignSelf: "stretch",
        paddingLeft: adaptiveLayout().isTV ? 20 : 12,
        paddingRight: adaptiveLayout().isTV ? 20 : 12,
        paddingTop: adaptiveLayout().pagePaddingTop,
        paddingBottom: adaptiveLayout().pagePaddingTop,
        gap: 10,
      }}
    >
      <View style={{ paddingLeft: 8, paddingRight: 8, gap: 8 }}>
        <Text class="text-foreground" style={{ fontSize: textSize(22), fontWeight: "700", lineHeight: textSize(26) }}>EasyNet</Text>
        <Badge
          testID="vpn-status-badge"
          dot
          label={vpnBadgeLabel(vpn().status)}
          tone={vpn().status === "connected" ? "success" : vpn().status === "error" ? "danger" : (vpn().status === "connecting" || vpn().status === "authorizing") ? "info" : "muted"}
        />
      </View>
      <View style={{ gap: 4, marginTop: 8 }}>
        {items.map(([id, zhLabel, enLabel, icon]) => (
          <View
            testID={`tab-${id}`}
            role="tab"
            accessibilityState={{ selected: tab() === id }}
            android={{ ripple: { color: "rgba(0,0,0,0.12)" } }}
            onPress={() => switchTab(id)}
            class={tab() === id ? "rounded-xl bg-primary/10" : "rounded-xl"}
            style={{
              minHeight: adaptiveLayout().isTV ? 60 : 46,
              flexDirection: "row",
              alignItems: "center",
              gap: 10,
              paddingLeft: adaptiveLayout().isTV ? 16 : 12,
              paddingRight: adaptiveLayout().isTV ? 16 : 12,
              paddingTop: adaptiveLayout().isTV ? 14 : 10,
              paddingBottom: adaptiveLayout().isTV ? 14 : 10,
            }}
          >
            <Image
              testID={`tab-icon-${id}`}
              src={icon}
              accessible={false}
              style={{ width: textSize(19), height: textSize(19), flexShrink: 0, tintColor: tab() === id ? token("primary") : token("muted-foreground") }}
            />
            <Text
              class={tab() === id ? "text-primary" : "text-muted-foreground"}
              style={{ fontSize: textSize(adaptiveLayout().navFont), fontWeight: tab() === id ? "700" : "500", lineHeight: textSize(adaptiveLayout().navFont + 5) }}
            >
              {tr(zhLabel, enLabel)}
            </Text>
          </View>
        ))}
      </View>
      <View style={{ flex: 1 }} />
      <View style={{ paddingLeft: 8, paddingRight: 8, gap: 4 }}>
        <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
          {tr("本地优先 · 无需账号", "Local-first · no account")}
        </Text>
        <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>v0.10.2</Text>
      </View>
    </View>
  );
}
