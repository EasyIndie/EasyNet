import { Image, Text, token, View, platform } from "nsh";
import { Button, Input } from "nsh/base";
import chevronDownIcon from "./icons/chevron-down.svg";
import alertTriangleIcon from "./icons/alert-triangle.svg";
import clockIcon from "./icons/clock.svg";
import * as _env from "./env";
const { params, localeTag, english, tr, isAndroid, isAppleMobile, cardRadius, controlRadius, androidCard, compactForm, formRowStyle, formatUsd, formatSyncedTime, formatBillingUnit, formatBillingNumber, billingTypeLabel, billingItemDetail, localizeMessage, errorText, friendlyError, busyText, LONG_BUSY_KEYS, compactMiddle, vpnBadgeLabel, accountOptionTitle, nextAccountLabel, providerLabel, dnsCleanupSuffix, wideLayout } = _env;

export type BadgeTone = "success" | "muted" | "danger" | "info";

export function badgeBorder(tone: BadgeTone): string {
  if (tone === "success") return "border border-success";
  if (tone === "info") return "border border-primary";
  if (tone === "danger") return "border border-destructive";
  return "border border-border bg-muted";
}

export function badgeText(tone: BadgeTone): string {
  if (tone === "success") return "text-success";
  if (tone === "info") return "text-primary";
  if (tone === "danger") return "text-destructive";
  return "text-muted-foreground";
}

export function badgeDot(tone: BadgeTone): string {
  if (tone === "success") return "bg-success";
  if (tone === "info") return "bg-primary";
  if (tone === "danger") return "bg-destructive";
  return "bg-muted-foreground";
}

export function Badge(props: { label: string; tone?: BadgeTone; testID?: string; dot?: boolean }) {
  return (
    <View
      testID={props.testID}
      class={badgeBorder(props.tone ?? "muted")}
      style={{ flexDirection: "row", alignItems: "center", gap: 5, paddingLeft: 8, paddingRight: 8, paddingTop: 3, paddingBottom: 3, borderRadius: 999, flexShrink: 0 }}
    >
      {props.dot ? <View class={badgeDot(props.tone ?? "muted")} style={{ width: 6, height: 6, borderRadius: 3 }} /> : null}
      <Text class={badgeText(props.tone ?? "muted")} style={{ fontSize: 11, fontWeight: "600" }}>{props.label}</Text>
    </View>
  );
}

export function PermissionHint() {
  return (
    <View class="rounded-lg border border-border bg-muted" style={{ padding: 10, gap: 4 }}>
      <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "600" }}>
        {tr("接下来可能出现系统弹窗", "System prompts may appear next")}
      </Text>
      <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
        {tr(
          "请允许 VPN 配置；首次联网会请求无线数据权限，请选择“无线局域网与蜂窝网络”。",
          "Allow VPN configuration. On first network use, choose WLAN & Cellular Data when asked about wireless data.",
        )}
      </Text>
    </View>
  );
}

export function Row(props: { label: string; value: string }) {
  return (
    <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "flex-start", gap: 8, width: "100%", maxWidth: "100%" }}>
      <Text class="text-muted-foreground" style={{ fontSize: 14, flexShrink: 0, maxWidth: "45%", lineHeight: 19 }}>{props.label}</Text>
      <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flex: 1, flexShrink: 1, textAlign: "right", lineHeight: 19 }}>
        {compactMiddle(props.value)}
      </Text>
    </View>
  );
}

export function sectionIconTint(tone?: "primary" | "muted" | "danger"): string {
  if (tone === "danger") return token("destructive");
  if (tone === "muted") return token("muted-foreground");
  return token("primary");
}

export function Section(props: { title: string; accessory?: any; children?: any; prominent?: boolean; icon?: any; iconTone?: "primary" | "muted" | "danger"; style?: any }) {
  return (
    <View
      class="rounded-2xl border border-border bg-card"
      android={androidCard}
      style={{ padding: props.prominent ? (platform.desktop ? 16 : 18) : (platform.desktop ? 14 : 16), gap: 12, width: "100%", maxWidth: "100%", borderRadius: cardRadius, ...(props.style ?? {}) }}
    >
      <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 8, flex: 1, minWidth: 0 }}>
          {props.icon ? (
            <Image
              testID="section-icon"
              src={props.icon}
              accessible={false}
              style={{ width: props.prominent ? 22 : 18, height: props.prominent ? 22 : 18, flexShrink: 0, tintColor: sectionIconTint(props.iconTone) }}
            />
          ) : null}
          <Text
            class="text-foreground"
            adjustsFontSizeToFit
            minimumFontScale={0.8}
            style={{ fontSize: props.prominent ? 19 : 16, fontWeight: "700", flexShrink: 1, lineHeight: props.prominent ? 25 : 22, numberOfLines: 1 }}
          >
            {props.title}
          </Text>
        </View>
        {props.accessory ?? null}
      </View>
      {props.children}
    </View>
  );
}

export type ButtonTone = "primary" | "secondary" | "danger";

export function buttonBackground(tone: ButtonTone): string {
  if (tone === "primary") return "bg-primary";
  if (tone === "danger") return "bg-destructive";
  return "border border-border bg-background";
}

export function buttonText(tone: ButtonTone): string {
  if (tone === "primary") return "text-primary-foreground";
  if (tone === "danger") return "text-white";
  return "text-foreground";
}

export function DisclosureSection(props: {
  title: string;
  subtitle?: string;
  open: boolean;
  onToggle: () => void;
  testID?: string;
  tone?: "default" | "danger";
  icon?: any;
  iconTone?: "primary" | "muted" | "danger";
  children?: any;
  style?: any;
}) {
  return (
    <View
      class="rounded-2xl border border-border bg-card"
      android={androidCard}
      style={{ width: "100%", maxWidth: "100%", overflow: "hidden", borderRadius: cardRadius, ...(props.style ?? {}) }}
    >
      <View
        testID={props.testID}
        role="button"
        accessibilityState={{ expanded: props.open }}
        android={{ ripple: { color: "rgba(0,0,0,0.12)" } }}
        onPress={props.onToggle}
        style={{ minHeight: 52, paddingLeft: 16, paddingRight: 16, paddingTop: 12, paddingBottom: 12, gap: 4 }}
      >
        <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
          <View style={{ flexDirection: "row", alignItems: "center", gap: 8, flex: 1, minWidth: 0 }}>
            {props.icon ? (
              <Image
                testID="section-icon"
                src={props.icon}
                accessible={false}
                style={{
                  width: 18,
                  height: 18,
                  flexShrink: 0,
                  tintColor: sectionIconTint(props.iconTone ?? (props.tone === "danger" ? "danger" : "primary")),
                }}
              />
            ) : null}
            <Text
              class={props.tone === "danger" ? "text-destructive" : "text-foreground"}
              style={{ fontSize: 16, fontWeight: "600", flexShrink: 1, lineHeight: 22 }}
            >
              {props.title}
            </Text>
          </View>
          <Text class="text-primary" style={{ fontSize: 13, fontWeight: "500", flexShrink: 0 }}>
            {props.open ? tr("收起", "Hide") : tr("展开", "Show")}
          </Text>
        </View>
        {!props.open && props.subtitle ? (
          <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 18 }}>{props.subtitle}</Text>
        ) : null}
      </View>
      {props.open ? (
        <>
          <View class="border-t border-border" style={{ height: 1, marginLeft: 16, marginRight: 16 }} />
          <View style={{ paddingLeft: 16, paddingRight: 16, paddingTop: 12, paddingBottom: 16, gap: 10 }}>{props.children}</View>
        </>
      ) : null}
    </View>
  );
}

export function SplitLayout(props: { main: any; side?: any; sideWidth?: number }) {
  const row = () => wideLayout() && props.side;
  return (
    <View
      style={{
        flexDirection: row() ? "row" : "column",
        alignItems: row() ? "flex-start" : "stretch",
        gap: row() ? 16 : 12,
        width: "100%",
        maxWidth: "100%",
      }}
    >
      <View style={{ flexGrow: row() ? 1 : 0, flexShrink: 1, flexBasis: row() ? 0 : "auto", minWidth: 0, width: row() ? "auto" : "100%", gap: 12 }}>
        {props.main}
      </View>
      {props.side ? (
        <View style={{ width: row() ? (props.sideWidth ?? 360) : "100%", flexShrink: 0, gap: 12 }}>
          {props.side}
        </View>
      ) : null}
    </View>
  );
}

export function ListToggle(props: { expanded: boolean; total: number; onToggle: () => void; testID?: string }) {
  return (
    <PrimaryButton
      testID={props.testID}
      label={props.expanded ? tr("收起", "Show less") : tr(`显示全部（${props.total}）`, `Show all (${props.total})`)}
      onPress={props.onToggle}
    />
  );
}

export function buttonSpinner(tone: ButtonTone): string {
  if (tone === "primary") return "border-primary-foreground/30 border-t-primary-foreground";
  if (tone === "danger") return "border-white/30 border-t-white";
  return "border-primary/30 border-t-primary";
}

export function Spinner(props: { tone?: ButtonTone; size?: number; testID?: string }) {
  const size = props.size ?? 14;
  return (
    <View
      testID={props.testID}
      class={`rounded-full border-2 ${buttonSpinner(props.tone ?? "secondary")}`}
      style={{
        width: size,
        height: size,
        flexShrink: 0,
        animationName: "spin",
        animationDuration: 700,
        animationTimingFunction: "linear",
        animationIterationCount: "infinite",
        animationFrameRate: 30,
      }}
    />
  );
}

export function PrimaryButton(props: { label: string; onPress: () => void; disabled?: boolean; tone?: ButtonTone; testID?: string; large?: boolean; busy?: boolean; compact?: boolean }) {
  return (
    <Button
      testID={props.testID}
      disabled={props.disabled || props.busy}
      busy={props.busy}
      onPress={props.onPress}
      class={`rounded-xl ${buttonBackground(props.tone ?? "secondary")}`}
      android={{ ripple: { color: "rgba(0,0,0,0.16)" } }}
      style={{
        paddingLeft: props.large ? 18 : 14,
        paddingRight: props.large ? 18 : 14,
        paddingTop: platform.desktop ? 6 : 8,
        paddingBottom: platform.desktop ? 6 : 8,
        minHeight: platform.desktop ? (props.large ? 40 : 36) : (props.large ? 50 : 44),
        justifyContent: "center",
        opacity: props.busy ? 0.92 : props.disabled ? 0.5 : 1,
        width: props.compact ? undefined : "100%",
        maxWidth: "100%",
        flexShrink: props.compact ? 0 : 1,
        borderRadius: controlRadius,
      }}
    >
      <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "center", gap: 7, maxWidth: "100%" }}>
        {props.busy ? <Spinner tone={props.tone ?? "secondary"} /> : null}
        <Text class={buttonText(props.tone ?? "secondary")} style={{ fontSize: platform.desktop ? (props.large ? 15 : 14) : (props.large ? 16 : 15), fontWeight: props.tone === "primary" || props.tone === "danger" ? "600" : "500", flexShrink: 1, textAlign: "center", lineHeight: platform.desktop ? 19 : 21 }}>{props.label}</Text>
      </View>
    </Button>
  );
}

export function ConfirmPanel(props: {
  testID: string;
  cancelTestID?: string;
  title: string;
  message?: string;
  confirmLabel: string;
  onConfirm: () => void;
  onCancel: () => void;
  busy?: boolean;
  disabled?: boolean;
}) {
  return (
    <View
      testID={`${props.testID}-panel`}
      class="bg-destructive/10"
      style={{ padding: 12, gap: 10, borderWidth: 2, borderColor: token("destructive"), borderRadius: controlRadius }}
    >
      <View style={{ flexDirection: "row", alignItems: "flex-start", gap: 8 }}>
        <Image
          src={alertTriangleIcon}
          accessible={false}
          style={{ width: 18, height: 18, flexShrink: 0, marginTop: 1, tintColor: token("destructive") }}
        />
        <View style={{ flex: 1, gap: 4, minWidth: 0 }}>
          <Text class="text-destructive" style={{ fontSize: 14, fontWeight: "700", lineHeight: 19 }}>
            {props.title}
          </Text>
          {props.message ? (
            <Text class="text-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
              {props.message}
            </Text>
          ) : null}
        </View>
      </View>
      <PrimaryButton
        testID={props.testID}
        label={props.confirmLabel}
        tone="danger"
        onPress={props.onConfirm}
        busy={props.busy}
        disabled={props.disabled}
      />
      <PrimaryButton
        testID={props.cancelTestID ?? `${props.testID}-cancel`}
        label={tr("取消", "Cancel")}
        onPress={props.onCancel}
        disabled={props.busy}
      />
    </View>
  );
}

export function Field(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  grow?: boolean;
  testID?: string;
  masked?: boolean;
  clearable?: boolean;
  onSubmit?: () => void;
}) {
  const clearable = props.clearable !== false;
  return (
    <View
      style={{
        flex: props.grow && !compactForm() ? 1 : undefined,
        width: compactForm() ? "100%" : undefined,
        gap: 4,
        minWidth: compactForm() ? 0 : (props.grow ? 120 : 0),
        maxWidth: "100%",
        flexShrink: 1,
      }}
    >
      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{props.label}</Text>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 6, width: "100%" }}>
        <Input
          testID={props.testID}
          value={props.value}
          masked={props.masked}
          placeholder={props.placeholder ?? ""}
          autoCapitalize="none"
          autoCorrect={false}
          autoComplete="off"
          returnKeyType="done"
          submitBehavior="blurAndSubmit"
          onSubmit={() => props.onSubmit?.()}
          onChange={(event) => props.onChange(event.value)}
          class="rounded-xl border border-input bg-background text-foreground"
          style={{
            flex: 1,
            height: platform.desktop ? 36 : 44,
            paddingLeft: 10,
            paddingRight: 10,
            fontSize: platform.desktop ? 14 : 15,
            minWidth: 0,
            maxWidth: "100%",
            borderRadius: controlRadius,
          }}
        />
        {clearable && props.value ? (
          <View
            testID={props.testID ? `${props.testID}-clear` : undefined}
            role="button"
            accessibilityLabel={tr("清空", "Clear")}
            onPress={() => props.onChange("")}
            class="rounded-xl border border-input bg-background active:bg-muted"
            style={{
              width: platform.desktop ? 36 : 44,
              height: platform.desktop ? 36 : 44,
              alignItems: "center",
              justifyContent: "center",
              flexShrink: 0,
              borderRadius: controlRadius,
            }}
          >
            <Text class="text-muted-foreground" style={{ fontSize: 20, lineHeight: 22 }}>×</Text>
          </View>
        ) : null}
      </View>
    </View>
  );
}

export function SelectChevron() {
  return (
    <Image
      src={chevronDownIcon}
      accessible={false}
      style={{ width: 16, height: 16, flexShrink: 0, tintColor: token("muted-foreground") }}
    />
  );
}

export function InlineNotice(props: { text: string; error?: boolean; testID?: string }) {
  return (
    <>
      {props.text ? (
        <View
          testID={props.testID}
          class={props.error ? "rounded-xl border border-destructive/40 bg-destructive/5" : "rounded-xl border border-border bg-muted"}
          style={{ padding: 10 }}
        >
          <Text class={props.error ? "text-destructive" : "text-foreground"} style={{ fontSize: 13, lineHeight: 19 }}>
            {props.text}
          </Text>
        </View>
      ) : null}
    </>
  );
}

export function ProgressCard(props: { active: boolean; title: string; phase: string; elapsed: number; testID?: string }) {
  return (
    <>
      {props.active && props.phase ? (
        <View
          testID={props.testID}
          class="rounded-xl border border-primary/40 bg-primary/5"
          style={{ padding: 12, gap: 6 }}
        >
          <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
            <View style={{ flexDirection: "row", alignItems: "center", gap: 6, flex: 1, minWidth: 0 }}>
              <Image src={clockIcon} accessible={false} style={{ width: 16, height: 16, flexShrink: 0, tintColor: token("primary") }} />
              <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "600", flexShrink: 1 }}>{props.title}</Text>
            </View>
            <Badge
              dot
              tone="info"
              label={props.elapsed > 0 ? (english() ? `${props.elapsed}s` : `已等待 ${props.elapsed} 秒`) : tr("进行中", "In progress")}
            />
          </View>
          <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "500", lineHeight: 19 }}>{props.phase}</Text>
          <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
            {english()
              ? `Waiting ${props.elapsed}s. This usually takes 1–3 minutes. Keep the app open and connected, and do not tap again or exit.`
              : `已等待 ${props.elapsed} 秒。通常需要 1–3 分钟，请保持应用在前台和网络连接，不要重复点击或退出。`}
          </Text>
        </View>
      ) : null}
    </>
  );
}

