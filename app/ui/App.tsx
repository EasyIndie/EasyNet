import { effect, host, Image, mount, Scroll, signal, Text, token, View } from "nsh";
import { Application, Window } from "nsh/desktop";
import type { ScrollRef } from "nsh";
import { Select } from "nsh/base";
import { LogOutput } from "./terminal";
import connectIcon from "./icons/connect.svg";
import serversIcon from "./icons/servers.svg";
import settingsIcon from "./icons/settings.svg";
import rocketIcon from "./icons/rocket.svg";
import globeIcon from "./icons/globe.svg";
import shieldCheckIcon from "./icons/shield-check.svg";
import circleCheckIcon from "./icons/circle-check.svg";
import activityIcon from "./icons/activity.svg";
import trashIcon from "./icons/trash-2.svg";
import terminalIcon from "./icons/terminal.svg";
import archiveIcon from "./icons/archive.svg";
import keyIcon from "./icons/key-round.svg";
import cloudIcon from "./icons/cloud.svg";
import layersIcon from "./icons/layers.svg";
import receiptIcon from "./icons/receipt.svg";
import infoIcon from "./icons/info.svg";
import clockIcon from "./icons/clock.svg";
import plusIcon from "./icons/plus.svg";
import slidersIcon from "./icons/sliders-horizontal.svg";
import chevronDownIcon from "./icons/chevron-down.svg";
import linkIcon from "./icons/link.svg";
import alertTriangleIcon from "./icons/alert-triangle.svg";
import type { TrafficStatus, VPN, ServerInfo, ServersResult, ProbeResult, Finding, CheckResult, TextResult, SshStatus, SshResult, DeployLog, CloudStatus, CloudAccount, CloudAccountsResult, CloudPlan, CloudPlansResult, CloudManaged, CloudManagedResult, CloudResult, BillingItem, BillingHistoryEntry, BillingData, BackupItem, BackupListResult, DnsAccount, DnsStatus, DnsResult, QrMatrix, SubscriptionLink, SubscriptionLinksResult, ProfileNode, ImportedProfile, ProfilesResult, ProfileExportResult } from "./types";
import { params, localeTag, english, tr, formRowStyle, formatUsd, formatSyncedTime, formatBillingUnit, formatBillingNumber, billingTypeLabel, billingItemDetail, localizeMessage, errorText, friendlyError, busyText, LONG_BUSY_KEYS, compactMiddle, countryLabel, withCountryFlag, compactWithFlag, language, setLanguage, vpnBadgeLabel, accountOptionTitle, nextAccountLabel, providerLabel, dnsCleanupSuffix } from "./env";
import { adaptiveLayout, safeAreaPadding, textSize } from "./layout";
import { hostName, hostMode, servers, selected, vpn, traffic, device, deviceNotice, deviceNoticeError, appSplitSearch, busy, log, probe, findings, sourcePath, newName, newHost, newPort, newUser, logService, sshConfigured, sshDetail, sshPublicKey, connectNotice, connectNoticeError, serverNotice, serverNoticeError, routingNotice, routingNoticeError, routingRuleKind, routingRuleValue, routingRuleAction, routingDnsDraft, routingOpen, deployNotice, deployNoticeError, backupNotice, backupNoticeError, logsNotice, logsNoticeError, sshNotice, sshNoticeError, cloudConfigured, cloudProvider, cloudAccounts, cloudAccountId, cloudAccountsEnabled, cloudAddOpen, dnsProvider, dnsAccounts, dnsAccountId, dnsAccountsEnabled, dnsAddOpen, cloudNotice, cloudNoticeError, cloudManagedNotice, cloudManagedNoticeError, cloudDestroyNotice, cloudDestroyNoticeError, cloudDestroyTarget, cloudAccountNotice, cloudAccountNoticeError, cloudKey, cloudPlans, cloudManaged, cloudName, cloudPlan, cloudRegion, cloudOs, cloudLabel, cloudPublicKey, cloudPending, cloudDestroyConfirm, cloudLogoutConfirm, dnsLogoutConfirm, dnsConfigured, dnsZones, dnsDomain, dnsToken, dnsHost, dnsIp, dnsPending, dnsNotice, dnsNoticeError, dnsAccountNotice, dnsAccountNoticeError, dnsTokenFallback, dnsManualOpen, billing, billingError, billingLoading, billingSyncedAt, backups, backupPending, backupRestoreNotice, backupRestoreNoticeError, tab, wizardAdd, removeConfirm, addServerOpen, manualAddOpen, manualAdvancedOpen, sshOpen, sshRemoveConfirm, dnsFallbackConfirm, diagnosticsOpen, serverDnsOpen, deployOpen, removeOpen, diagnosticsNotice, diagnosticsNoticeError, logsOpen, backupsOpen, subscriptionLinksOpen, subscriptionLinks, subscriptionQr, subscriptionNotice, subscriptionNoticeError, subscriptionCopied, importedProfiles, profileLatencies, profileUrl, profilesNotice, profilesNoticeError, profileNoticeTarget, profileExport, profileExportId, profileExportCopied, profileDeleteConfirm, LOG_MIN_FONT_SIZE, LOG_MAX_FONT_SIZE, logFontSize, logManualSize, cloudOpen, dnsOpen, costOpen, byocAdvancedOpen, serversExpanded, plansExpanded, pendingExpanded, historyExpanded, backupsExpanded, managedExpanded, wizardStep, wizardPlan, wizardRegion, wizardServerId, wizardHost, wizardDomain, wizardZone, wizardDnsToken, wizardOwnDomain, wizardCustomDomain, wizardRebuildConfirm, wizardTokenFallback, oauthAvailable, oauthUnavailableMessage, qrCameraAvailable, progressStart, progressNow, LOG_SERVICE_OPTIONS, tabOrder, clearContextStatus, switchTab, startProgressTimer, stopProgressTimer, applyServers, LOG_MAX_CHARS, LOG_FLUSH_DELAY_MS, pendingDeployLog, pendingDeployLogTimer, boundLog, appendLog, queueDeployLog, flushDeployLog, refreshSsh, refreshCloud, refreshDns, refreshBilling, refreshBackups, refreshProfiles, refresh, actionErrorNotice, run, selectedServer, current, probeValue, vpnConnecting, vpnTransitioning, currentBusy, isBusyAction, waitElapsed, waitPhase, vpnStatusText, simpleResumable, simpleReadyServer, tempDomainPreview, wizardManagedName, normalizeWizardDomain, deriveWizardSubdomain, normalizeWizardSubdomain, validWizardSubdomain, wizardSubdomain, wizardSubdomainError, wizardDnsReady, connectionProgressMessage, applyConnectSnapshot, selectServer, visibleServers, dnsTargetServer, isTemporaryDomain, tempDomainForTarget, dnsHostOptions, activeDnsDomain, isActiveHostOption, isSelectedHostOption, resetDnsNotice, selectDnsZone, selectDnsTarget, cloudAccountPayload, dnsAccountPayload, selectedCloudAccountLabel, selectedDnsAccountLabel, cloudLogoutKey, cloudLogoutButtonLabel, dnsLogoutKey, dnsLogoutButtonLabel, logServiceLabel, serverHealthLabel, serverHealthTone, readyServerHealth, readyServerHealthDetail, selectedServerHealth, verifyServerHealth, scrollResetTick, serverConnectionState, otherConnectedServer, selectedConnection, selectedOtherServer, readyConnection, readyOtherServer } from "./state";
import { badgeBorder, badgeText, badgeDot, Badge, PermissionHint, Row, sectionIconTint, Section, buttonBackground, buttonText, DisclosureSection, ListToggle, buttonSpinner, Spinner, PrimaryButton, ConfirmPanel, Field, SelectChevron, InlineNotice, ProgressCard, SplitLayout } from "./components";
import { subscriptionFormatLabel, subscriptionFormatHint, qrRows, qrDarkRuns, qrRunCache, QR_RUN_CACHE_LIMIT, qrRowRuns, QrMatrixView, profileRiskLabel, profileRiskTone, profileRiskReason, profileFormatLabel } from "./profiles";
import { Tabs, AppHeader, LandscapeBar, FloatingTabBar, Sidebar, WatchBar } from "./navigation";
import { backupSource, backupSources, backupArchive, trafficReport, serverTrafficReport, maintenance, upgradeTag, upgradeDigest } from "./state";
import { exportDocument, importBackup, loadTraffic, loadServerTraffic, exportLogs, setAppSplit, setOnDemand, performMaintenance, addServer, removeServer, setDiagnosticsNotice, diagnosticError, probeServer, trustServer, checkServer, fetchProfile, setRoutingMode, checkRoutingRules, enableRoutingRules, saveCustomRules, setRoutingDns, loadSubscriptionLinks, copySubscriptionLink, deployServer, statusServer, logsServer, connect, disconnect, toggleVpn, setProfileError, importProfileRequest, importProfile, scanProfile, connectProfile, disconnectProfile, refreshProfile, selectProfileNode, testProfileLatency, deleteProfile, toggleProfileExport, copyProfileExport, generateSshKey, removeSshKey, saveCloudKey, logoutCloud, logoutDns, selectCloudPlan, selectCloudAccount, selectDnsAccount, loadCloudPlans, createCloud, destroyCloud, saveDnsConfig, prepareDns, applyDns, fallbackToTempDomain, loadBackups, createBackup, restoreBackup, prepareWizard, createWizard, deployWizardAction, deployWizard, useTempDomainAndDeploy, loginCloudflare, handleWizardZone, handleWizardSubdomain, autoDnsAndDeploy, startAddWizard, startServerSetup, rebuildWizardServer, connectWizard } from "./actions";

function profileBusy(id: string, action: string): boolean {
  return profileNoticeTarget() === id && busy() === action;
}

function routingModeLabel(mode?: string | null): string {
  if (mode === "global") return tr("全局代理", "Global proxy");
  if (mode === "direct") return tr("直连", "Direct");
  return tr("智能分流", "Smart split");
}

function routingModeHint(mode?: string | null): string {
  if (mode === "global") return tr("所有流量都经 VPS 代理，最稳定但消耗服务器流量。", "All traffic goes through the VPS — most reliable, highest server traffic.");
  if (mode === "direct") return tr("不使用代理，直接连接目标网络。", "Bypass the proxy and connect directly.");
  return tr("国内域名/IP 与私有地址直连，广告拦截，其余流量走代理。", "CN domains/IPs and private addresses stay direct, ads are blocked, and the rest goes through the proxy.");
}

const DEFAULT_DNS_URL = "https://1.1.1.1/dns-query";

function dnsModeLabel(mode?: string | null): string {
  if (mode === "remote") return tr("远程 DoH（经代理）", "Remote DoH (via proxy)");
  if (mode === "local") return tr("本地 DNS", "Local DNS");
  if (mode === "fakeip") return tr("Fake-IP", "Fake-IP");
  return tr("自动（按分流模式）", "Auto (follow routing mode)");
}

function dnsModeHint(mode?: string | null): string {
  if (mode === "remote") return tr("所有 DNS 查询都经代理发送到下方 DoH 地址。", "All DNS queries go through the proxy to the DoH URL below.");
  if (mode === "local") return tr("所有 DNS 查询使用当前网络的本地 DNS；域名会暴露给本地网络。", "All DNS queries use the current network DNS; domains are visible to the local network.");
  if (mode === "fakeip") return tr("非国内域名返回 Fake-IP 假地址，由代理还原真实域名；国内域名仍用本地 DNS。", "Non-CN domains receive Fake-IP addresses that the proxy maps back to domains; CN domains still use local DNS.");
  return tr("智能分流下国内域名走本地 DNS，其余走 DoH；全局/直连按各自默认。", "Smart split resolves CN domains locally and the rest via DoH; global/direct use their defaults.");
}

function customRuleKindLabel(kind: string): string {
  if (kind === "domain") return tr("精确域名", "Exact domain");
  if (kind === "ip_cidr") return tr("IP/CIDR", "IP/CIDR");
  return tr("域名后缀", "Domain suffix");
}

function customRuleActionLabel(action: string): string {
  if (action === "direct") return tr("直连", "Direct");
  if (action === "reject") return tr("拒绝", "Reject");
  return tr("代理", "Proxy");
}

function customRuleActionTone(action: string): "success" | "danger" | "info" {
  if (action === "direct") return "success";
  if (action === "reject") return "danger";
  return "info";
}

function DeviceControls(props: { prefix: string }) {
  const prefix = props.prefix;
  const togglePackage = (id: string) => {
    const info = device().app_split;
    const current = info?.packages ?? [];
    const next = current.includes(id) ? current.filter((item) => item !== id) : [...current, id];
    void setAppSplit(info?.mode || "off", next);
  };
  const filteredApps = () => {
    const query = appSplitSearch().trim().toLowerCase();
    const apps = device().app_split?.apps ?? [];
    if (!query) return apps;
    return apps.filter((app) => app.label.toLowerCase().includes(query) || app.id.toLowerCase().includes(query));
  };
  return (
    <View testID={`${prefix}-device`} class="rounded-xl border border-border bg-muted" style={{ padding: 10, gap: 8, width: "100%" }}>
      <Text class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600" }}>
        {tr("设备级设置", "Device settings")}
      </Text>
      {device().app_split?.supported ? (
        <View style={{ gap: 6, width: "100%" }}>
          <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>
            {tr("按 App 分流", "Per-app split")}
          </Text>
          <Select
            testID={`${prefix}-app-split-mode`}
            items={[
              { value: "off", title: tr("关闭", "Off") },
              { value: "only", title: tr("仅代理所选应用", "Proxy selected apps only") },
              { value: "exclude", title: tr("排除所选应用", "Exclude selected apps") },
            ]}
            value={device().app_split?.mode || "off"}
            onChange={(event) => {
              if (event.value) void setAppSplit(event.value, device().app_split?.packages ?? []);
            }}
            accessibilityLabel={tr("按 App 分流模式", "Per-app split mode")}
            popupClass="rounded-2xl border border-border bg-card p-2"
            popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
            backdropClass="bg-black/45"
            listClass="p-2"
            listStyle={{ gap: 4 }}
            itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
            itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
            trigger={
              <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 44, paddingLeft: 12, paddingRight: 12, paddingTop: 8, paddingBottom: 8, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>
                  {(device().app_split?.mode || "off") === "only" ? tr("仅代理所选应用", "Proxy selected apps only") : (device().app_split?.mode || "off") === "exclude" ? tr("排除所选应用", "Exclude selected apps") : tr("关闭", "Off")}
                </Text>
                <SelectChevron />
              </View>
            }
          />
          <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
            {tr("仅 Android 支持；选择应用后需重新连接生效。", "Android only; reconnect to apply after choosing apps.")}
          </Text>
          {(device().app_split?.mode || "off") !== "off" ? (
            <>
              <Field
                testID={`${prefix}-app-split-search`}
                label={tr("搜索应用", "Search apps")}
                value={appSplitSearch()}
                onChange={appSplitSearch.set}
                placeholder={tr("应用名称或包名", "App name or package")}
                grow
              />
              <Text testID={`${prefix}-app-split-count`} class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                {tr(`已选择 ${(device().app_split?.packages ?? []).length} 个应用`, `${(device().app_split?.packages ?? []).length} app(s) selected`)}
              </Text>
              {(device().app_split?.mode || "off") === "only" && (device().app_split?.packages ?? []).length === 0 ? (
                <Text class="text-warning" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
                  {tr("尚未选择应用时不会限制任何应用。", "No restriction is applied until you select an app.")}
                </Text>
              ) : null}
              {filteredApps().map((app) => (
                <View key={app.id} style={{ flexDirection: "row", alignItems: "center", gap: 8, width: "100%" }}>
                  <View style={{ flex: 1, minWidth: 0, gap: 1 }}>
                    <Text class="text-foreground" style={{ fontSize: textSize(13) }}>{app.label}</Text>
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(10) }}>{app.id}</Text>
                  </View>
                  <PrimaryButton
                    testID={`${prefix}-app-split-app-${app.id}`}
                    label={(device().app_split?.packages ?? []).includes(app.id) ? tr("已选", "Selected") : tr("选择", "Select")}
                    tone={(device().app_split?.packages ?? []).includes(app.id) ? "primary" : "secondary"}
                    onPress={() => togglePackage(app.id)}
                    busy={isBusyAction("device-app-split")}
                    disabled={currentBusy()}
                  />
                </View>
              ))}
            </>
          ) : null}
        </View>
      ) : (
        <Text testID={`${prefix}-app-split-note`} class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
          {tr("按 App 分流目前仅 Android 支持；iOS/macOS 受系统限制，需使用托管配置。", "Per-app split is supported on Android only; iOS/macOS require managed configuration.")}
        </Text>
      )}
      {device().on_demand?.supported ? (
        <View style={{ gap: 6, width: "100%" }}>
          <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
            <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>
              {tr("按需连接", "On-demand")}
            </Text>
            <Badge label={device().on_demand?.enabled ? tr("已开启", "On") : tr("已关闭", "Off")} tone={device().on_demand?.enabled ? "success" : "muted"} />
          </View>
          <PrimaryButton
            testID={`${prefix}-on-demand-toggle`}
            label={device().on_demand?.enabled ? tr("关闭按需连接", "Disable on-demand") : tr("开启按需连接", "Enable on-demand")}
            tone={device().on_demand?.enabled ? "secondary" : "primary"}
            onPress={() => void setOnDemand(!device().on_demand?.enabled)}
            busy={isBusyAction("device-on-demand")}
            disabled={currentBusy()}
          />
          <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
            {tr("开启后系统会在 VPN 断开时自动重连；请先连接一次保存配置。", "When enabled, the system reconnects when the VPN drops; connect once first to save the configuration.")}
          </Text>
        </View>
      ) : (
        <Text testID={`${prefix}-on-demand-note`} class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
          {tr("按需连接仅 iOS/macOS 支持；Android 可使用快捷设置磁贴或长按应用图标快捷连接/断开。", "On-demand is available on iOS/macOS; Android can use the Quick Settings tile or app shortcuts.")}
        </Text>
      )}
      <Text testID={`${prefix}-shortcuts-note`} class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
        {tr("快捷入口：iOS 快捷指令；Android 快捷设置磁贴与应用长按快捷方式。", "Quick entry: iOS Shortcuts; Android Quick Settings tile and app shortcuts.")}
      </Text>
      <Text testID={`${prefix}-proxy-note`} class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
        {tr("本地/系统代理模式：桌面 CLI 运行 easynet-controller connect <名称> --port 7890 [--system-proxy]（macOS 可自动设置并还原系统代理）；移动端系统不支持系统代理。", "Local/system proxy: use desktop CLI easynet-controller connect <name> --port 7890 [--system-proxy] (macOS sets and restores system proxy); mobile systems do not allow system proxy.")}
      </Text>
      <InlineNotice testID={`${prefix}-device-feedback`} text={deviceNotice()} error={deviceNoticeError()} />
    </View>
  );
}

function RoutingControls(props: { server: ServerInfo; prefix: string }) {
  const server = props.server;
  const prefix = props.prefix;
  const mode = server.routing_mode || "smart";
  const rules = server.routing_rules || "";
  const customRules = server.custom_rules ?? [];
  const dnsMode = server.dns_mode || "auto";
  const currentDnsUrl = () => {
    const draft = routingDnsDraft();
    return draft !== null ? draft.trim() : (server.dns_remote_url || DEFAULT_DNS_URL);
  };
  const dnsFieldValue = () => routingDnsDraft() ?? (server.dns_remote_url || DEFAULT_DNS_URL);
  const addRule = () => {
    const value = routingRuleValue().trim();
    if (!value) {
      routingNotice.set(tr("请输入要匹配的域名或 IP/CIDR", "Enter a domain or IP/CIDR to match"));
      routingNoticeError.set(true);
      return;
    }
    if (customRules.length >= 50) {
      routingNotice.set(tr("自定义规则最多 50 条", "Up to 50 custom rules"));
      routingNoticeError.set(true);
      return;
    }
    const next = [
      ...customRules,
      { kind: routingRuleKind(), value, action: routingRuleAction() },
    ];
    void saveCustomRules(server.id, next, true);
  };
  return (
    <View testID={`${prefix}-routing`} style={{ gap: 8, width: "100%" }}>
      <View style={{ gap: 4 }}>
        <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>
          {tr("分流模式", "Routing mode")}
        </Text>
        <Select
          testID={`${prefix}-routing-mode`}
          items={[
            { value: "smart", title: tr("智能分流（省流量）", "Smart split (save data)") },
            { value: "global", title: tr("全局代理", "Global proxy") },
            { value: "direct", title: tr("直连", "Direct") },
          ]}
          value={mode}
          onChange={(event) => {
            if (event.value) void setRoutingMode(server.id, event.value);
          }}
          accessibilityLabel={tr("分流模式", "Routing mode")}
          popupClass="rounded-2xl border border-border bg-card p-2"
          popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
          backdropClass="bg-black/45"
          listClass="p-2"
          listStyle={{ gap: 4 }}
          itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
          itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
          trigger={
            <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 44, paddingLeft: 12, paddingRight: 12, paddingTop: 8, paddingBottom: 8, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
              <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>{routingModeLabel(mode)}</Text>
              <SelectChevron />
            </View>
          }
        />
        <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
          {routingModeHint(mode)}
        </Text>
      </View>
      {mode === "smart" ? (
        <View class="rounded-xl border border-border bg-muted" style={{ padding: 10, gap: 8 }}>
          <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
            <Text class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600" }}>
              {tr("分流规则集", "Split rule set")}
            </Text>
            <Badge
              label={rules === "published" ? tr("已发布", "Published") : rules === "missing" ? tr("未发布", "Missing") : tr("未检测", "Not checked")}
              tone={rules === "published" ? "success" : rules === "missing" ? "danger" : "muted"}
            />
          </View>
          {rules !== "published" ? (
            <Text class="text-warning" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
              {tr("未发布时智能分流会退化为全量代理；点击“构建分流规则集”可一次完成发布并刷新配置。", "Without the rule set, smart split falls back to full proxy. Tap “Build rule set” to publish it and refresh the profile in one step.")}
            </Text>
          ) : null}
          {rules === "published" ? (
            <PrimaryButton
              testID={`${prefix}-routing-check`}
              label={tr("检测规则集", "Check rule set")}
              onPress={() => void checkRoutingRules(server.id)}
              busy={isBusyAction("routing-status")}
              disabled={currentBusy()}
            />
          ) : (
            <View style={{ flexDirection: "row", gap: 8, width: "100%" }}>
              <View style={{ flex: 1, minWidth: 0 }}>
                <PrimaryButton
                  testID={`${prefix}-routing-enable`}
                  label={tr("构建分流规则集", "Build rule set")}
                  tone="primary"
                  onPress={() => void enableRoutingRules(server.id)}
                  busy={isBusyAction("routing-enable")}
                  disabled={currentBusy()}
                />
              </View>
              <View style={{ flex: 1, minWidth: 0 }}>
                <PrimaryButton
                  testID={`${prefix}-routing-check`}
                  label={tr("检测状态", "Check status")}
                  onPress={() => void checkRoutingRules(server.id)}
                  busy={isBusyAction("routing-status")}
                  disabled={currentBusy()}
                />
              </View>
            </View>
          )}
        </View>
      ) : null}
      <View class="rounded-xl border border-border bg-muted" style={{ padding: 10, gap: 8 }}>
        <Text class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600" }}>
          {tr("DNS", "DNS")}
        </Text>
        <Select
          testID={`${prefix}-dns-mode`}
          items={[
            { value: "auto", title: dnsModeLabel("auto") },
            { value: "remote", title: dnsModeLabel("remote") },
            { value: "local", title: dnsModeLabel("local") },
            { value: "fakeip", title: dnsModeLabel("fakeip") },
          ]}
          value={dnsMode}
          onChange={(event) => {
            if (event.value) void setRoutingDns(server.id, event.value, currentDnsUrl());
          }}
          accessibilityLabel={tr("DNS 模式", "DNS mode")}
          popupClass="rounded-2xl border border-border bg-card p-2"
          popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
          backdropClass="bg-black/45"
          listClass="p-2"
          listStyle={{ gap: 4 }}
          itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
          itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
          trigger={
            <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 44, paddingLeft: 12, paddingRight: 12, paddingTop: 8, paddingBottom: 8, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
              <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>{dnsModeLabel(dnsMode)}</Text>
              <SelectChevron />
            </View>
          }
        />
        <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
          {dnsModeHint(dnsMode)}
        </Text>
        {dnsMode === "remote" || dnsMode === "fakeip" ? (
          <>
            <Field
              testID={`${prefix}-dns-url`}
              label={tr("DoH 地址（HTTPS）", "DoH URL (HTTPS)")}
              value={dnsFieldValue()}
              onChange={routingDnsDraft.set}
              placeholder={DEFAULT_DNS_URL}
              onSubmit={() => void setRoutingDns(server.id, dnsMode, currentDnsUrl())}
            />
            <PrimaryButton
              testID={`${prefix}-dns-save`}
              label={tr("保存 DNS 设置", "Save DNS")}
              onPress={() => void setRoutingDns(server.id, dnsMode, currentDnsUrl())}
              busy={isBusyAction("routing-dns")}
              disabled={currentBusy()}
            />
          </>
        ) : null}
        <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
          {tr("DNS 设置只保存在本机；连接中修改需重新连接后生效。", "DNS settings are stored on this device only; reconnect to apply while connected.")}
        </Text>
      </View>
      <View class="rounded-xl border border-border bg-muted" style={{ padding: 10, gap: 8 }}>
        <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
          <Text class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600" }}>
            {tr("自定义分流规则", "Custom split rules")}
          </Text>
          <Badge label={String(customRules.length)} tone="muted" />
        </View>
        <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
          {tr("仅保存在本机，不修改服务端规则集；优先于内置分流规则执行。", "Stored on this device only, does not modify server rule sets; evaluated before built-in rules.")}
        </Text>
        {customRules.length === 0 ? (
          <Text testID={`${prefix}-custom-rules-empty`} class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
            {tr("暂无自定义规则", "No custom rules yet")}
          </Text>
        ) : (
          <View testID={`${prefix}-custom-rules`} style={{ gap: 6 }}>
            {customRules.map((rule, index) => (
              <View
                testID={`${prefix}-custom-rule-${index}`}
                class="rounded-xl border border-border bg-background"
                style={{ padding: 8, gap: 6 }}
              >
                <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                  <View style={{ flex: 1, minWidth: 0, gap: 2 }}>
                    <Text class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600", flexShrink: 1 }}>
                      {rule.value}
                    </Text>
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                      {customRuleKindLabel(rule.kind)}
                    </Text>
                  </View>
                  <Badge label={customRuleActionLabel(rule.action)} tone={customRuleActionTone(rule.action)} />
                </View>
                <PrimaryButton
                  testID={`${prefix}-custom-rule-remove-${index}`}
                  label={tr("删除规则", "Remove rule")}
                  onPress={() => {
                    if (!currentBusy()) {
                      void saveCustomRules(server.id, customRules.filter((_, itemIndex) => itemIndex !== index));
                    }
                  }}
                  disabled={currentBusy()}
                  busy={isBusyAction("routing-rules")}
                />
              </View>
            ))}
          </View>
        )}
        <Select
          testID={`${prefix}-rule-kind`}
          items={[
            { value: "domain_suffix", title: customRuleKindLabel("domain_suffix") },
            { value: "domain", title: customRuleKindLabel("domain") },
            { value: "ip_cidr", title: customRuleKindLabel("ip_cidr") },
          ]}
          value={routingRuleKind()}
          onChange={(event) => {
            if (event.value) routingRuleKind.set(event.value);
          }}
          accessibilityLabel={tr("规则类型", "Rule type")}
          popupClass="rounded-2xl border border-border bg-card p-2"
          popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
          backdropClass="bg-black/45"
          listClass="p-2"
          listStyle={{ gap: 4 }}
          itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
          itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
          trigger={
            <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 44, paddingLeft: 12, paddingRight: 12, paddingTop: 8, paddingBottom: 8, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
              <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>{customRuleKindLabel(routingRuleKind())}</Text>
              <SelectChevron />
            </View>
          }
        />
        <Field
          testID={`${prefix}-rule-value`}
          label={tr("匹配内容", "Match value")}
          value={routingRuleValue()}
          onChange={routingRuleValue.set}
          placeholder={routingRuleKind() === "ip_cidr" ? "203.0.113.0/24" : "example.com"}
          onSubmit={addRule}
          grow
        />
        <Select
          testID={`${prefix}-rule-action`}
          items={[
            { value: "direct", title: customRuleActionLabel("direct") },
            { value: "proxy", title: customRuleActionLabel("proxy") },
            { value: "reject", title: customRuleActionLabel("reject") },
          ]}
          value={routingRuleAction()}
          onChange={(event) => {
            if (event.value) routingRuleAction.set(event.value);
          }}
          accessibilityLabel={tr("规则动作", "Rule action")}
          popupClass="rounded-2xl border border-border bg-card p-2"
          popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
          backdropClass="bg-black/45"
          listClass="p-2"
          listStyle={{ gap: 4 }}
          itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
          itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
          trigger={
            <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 44, paddingLeft: 12, paddingRight: 12, paddingTop: 8, paddingBottom: 8, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
              <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>{customRuleActionLabel(routingRuleAction())}</Text>
              <SelectChevron />
            </View>
          }
        />
        <PrimaryButton
          testID={`${prefix}-rule-add`}
          label={tr("添加规则", "Add rule")}
          tone="primary"
          onPress={addRule}
          busy={isBusyAction("routing-rules")}
          disabled={currentBusy()}
        />
      </View>
      <DeviceControls prefix={prefix} />
      <InlineNotice testID={`${prefix}-routing-feedback`} text={routingNotice()} error={routingNoticeError()} />
    </View>
  );
}

function formatTrafficBytes(value?: number): string {
  const bytes = Math.max(0, Number(value) || 0);
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let amount = bytes / 1024;
  let index = 0;
  while (amount >= 1024 && index < units.length - 1) {
    amount /= 1024;
    index += 1;
  }
  return `${amount >= 100 ? amount.toFixed(0) : amount >= 10 ? amount.toFixed(1) : amount.toFixed(2)} ${units[index]}`;
}

function formatTrafficRate(value?: number): string {
  return `${formatTrafficBytes(value)}/s`;
}

function TrafficSummary(props: { prefix: string }) {
  return (
    <View testID={`${props.prefix}-traffic`} class="rounded-xl border border-border bg-muted" style={{ padding: 10, gap: 6, display: traffic().available ? "flex" : "none" }}>
      <Text class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600" }}>
        {tr("流量统计", "Traffic")}
      </Text>
      <View style={{ flexDirection: "row", gap: 8, width: "100%" }}>
        <View style={{ flex: 1, gap: 2, minWidth: 0 }}>
          <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
            {tr("实时速率", "Live rate")}
          </Text>
          <Text testID={`${props.prefix}-traffic-rate`} class="text-foreground" style={{ fontSize: textSize(13), fontFamily: "Menlo" }}>
            {`↑ ${formatTrafficRate(traffic().uplink)}  ↓ ${formatTrafficRate(traffic().downlink)}`}
          </Text>
        </View>
        <View style={{ flex: 1, gap: 2, minWidth: 0 }}>
          <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
            {tr("累计流量", "Total")}
          </Text>
          <Text testID={`${props.prefix}-traffic-total`} class="text-foreground" style={{ fontSize: textSize(13), fontFamily: "Menlo" }}>
            {`↑ ${formatTrafficBytes(traffic().uplink_total)}  ↓ ${formatTrafficBytes(traffic().downlink_total)}`}
          </Text>
        </View>
      </View>
    </View>
  );
}

let trafficTimer: number | undefined;
async function refreshTraffic() {
  try {
    const result = await host.call<TrafficStatus>("traffic.status", null, { timeout: 3000 });
    traffic.set(result ?? {});
  } catch {
    traffic.set({ available: false });
  }
}

effect(() => {
  const status = vpn().status;
  if (trafficTimer !== undefined) {
    clearInterval(trafficTimer);
    trafficTimer = undefined;
  }
  if (status !== "connected") {
    traffic.set({});
    return;
  }
  void refreshTraffic();
  if (typeof setInterval === "function") {
    trafficTimer = setInterval(() => { void refreshTraffic(); }, 1000) as unknown as number;
  }
});

const mainWindowOpen = signal(true);

Application.on("reopen", () => {
  if (!mainWindowOpen()) {
    mainWindowOpen.set(true);
  } else {
    Window.get("main")?.focus();
  }
});

effect(() => {
  const id = selected();
  if (hostName() === "macos-ne") {
    host.post("bridge.event", { type: "menu.selection", server: id });
  }
});

let mainScroll: ScrollRef | null = null;
let pendingScrollReset = false;

function scrollMainToTop() {
  pendingScrollReset = false;
  mainScroll?.scrollTo({ x: 0, y: 0, animated: false });
}

function App() {
  effect(() => {
    scrollResetTick();
    pendingScrollReset = true;
    setTimeout(() => {
      if (pendingScrollReset) scrollMainToTop();
    }, 0);
  });
  return (
    <Window
      id="main"
      title="EasyNet"
      defaultSize={{ width: 820, height: 880 }}
      open={mainWindowOpen()}
      onOpenChange={(event) => mainWindowOpen.set(event.open)}
    >
      <View
      class="flex-1 bg-background"
      style={{
        flex: 1,
        flexDirection: adaptiveLayout().shell === "sidebar" ? "row" : "column",
        width: "100%",
        maxWidth: "100%",
        ...safeAreaPadding(),
      }}
    >
      {adaptiveLayout().shell === "sidebar" ? <Sidebar /> : adaptiveLayout().shell === "watch" ? <WatchBar /> : (adaptiveLayout().shell === "top-tabs" || adaptiveLayout().shell === "tv-tabs") ? <LandscapeBar /> : null}

      <Scroll
        ref={(node) => {
          mainScroll = node;
          if (node && pendingScrollReset) scrollMainToTop();
        }}
        testID="main-scroll"
        class="flex-1"
        style={{ flex: 1, minWidth: 0, width: "100%", maxWidth: "100%" }}
        contentStyle={{ width: "100%", maxWidth: "100%" }}
        contentClass=""
      >
        <View
          onLayout={() => {
            if (pendingScrollReset) scrollMainToTop();
          }}
          style={{
            width: "100%",
            maxWidth: adaptiveLayout().contentMaxWidth,
            alignSelf: "center",
            paddingLeft: adaptiveLayout().pagePadding,
            paddingRight: adaptiveLayout().pagePadding,
            paddingTop: adaptiveLayout().pagePaddingTop,
            paddingBottom: adaptiveLayout().pagePaddingBottom,
          }}
        >
          <View
            testID="main-content"
            style={{
              gap: adaptiveLayout().gap,
              width: "100%",
              maxWidth: "100%",
            }}
          >
            {adaptiveLayout().shell === "floating-tabs" || adaptiveLayout().shell === "watch" ? <AppHeader layout="embedded" /> : null}
          {tab() === "connect" ? (
            <SplitLayout main={<>
              {servers().length > 1 ? (
                <Section icon={serversIcon} title={tr("当前服务器", "Current server")}>
                  <Scroll horizontal scrollbar={false} style={{ width: "100%", maxWidth: "100%", height: adaptiveLayout().switchRowHeight }}>
                    <View style={{ flexDirection: "row", gap: 8, paddingBottom: 2 }}>
                      {servers().map((server) => (
                        <View
                          testID={`switch-server-${server.id}`}
                          role="button"
                          accessibilityState={{ selected: selected() === server.id }}
                          onPress={() => selectServer(server.id)}
                          class={selected() === server.id ? "rounded-xl border border-primary bg-muted" : "rounded-xl border border-border"}
                          style={{ paddingLeft: 12, paddingRight: 12, paddingTop: 10, paddingBottom: 10, gap: 6, minHeight: 58, width: adaptiveLayout().switchCardWidth, flexShrink: 0 }}
                        >
                          <Text class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600", flexShrink: 1 }}>
                            {compactWithFlag(server.id, server.country_code, 22)}
                          </Text>
                          <View style={{ flexDirection: "row", gap: 4, flexWrap: "wrap" }}>
                            {serverConnectionState(server.id) === "connected" ? (
                              <Badge label={tr("已连接", "Connected")} tone="success" />
                            ) : (
                              <Badge label={serverHealthLabel(server.id, server.profile_fetched)} tone={serverHealthTone(server.id, server.profile_fetched)} />
                            )}
                            {selected() === server.id ? <Badge label={tr("当前使用", "Active")} tone="info" /> : null}
                          </View>
                        </View>
                      ))}
                    </View>
                  </Scroll>
                </Section>
              ) : null}
              {wizardStep() === "idle" && (wizardAdd() || (servers().length === 0 && !simpleResumable())) ? (
                <Section icon={rocketIcon} title={tr("开始使用", "Get started")}>
                  <View class="rounded-lg border border-border bg-muted" style={{ padding: 12, gap: 4 }}>
                    <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "600" }}>
                      {tr("自己的 VPS，一键连上", "Your own VPS, one tap to connect")}
                    </Text>
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                      {tr("不用学习 SSH 或域名解析，按 3 步完成即可；密钥、配置和备份只保存在这台设备。", "No SSH or DNS setup needed — just 3 steps. Keys, configs and backups stay on this device.")}
                    </Text>
                  </View>
                  <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                  <Row
                    label={tr("1. 创建服务器", "1. Create server")}
                    value={
                      cloudConfigured()
                        ? wizardPlan()
                          ? tr("价格已确认，待创建", "Price confirmed, ready to create")
                          : tr("API Key 已保存", "API Key saved")
                        : cloudKey().trim()
                          ? tr("Key 已填写，待查询", "Key entered, ready to check")
                          : tr("待完成", "To do")
                    }
                  />
                  <Row label={tr("2. 域名解析", "2. Domain & DNS")} value={tr("待完成", "To do")} />
                  <Row label={tr("3. 部署并连接", "3. Deploy & connect")} value={tr("待完成", "To do")} />
                  {!cloudConfigured() ? (
                    <View style={{ gap: 4 }}>
                      <Field
                        testID="cloud-key"
                        label="Vultr API Key"
                        value={cloudKey()}
                        onChange={cloudKey.set}
                        placeholder={tr("仅保存在本机 mode 600", "Stored only on this device, mode 600")}
                        masked
                        onSubmit={() => {
                          if (!currentBusy() && cloudKey().trim()) void prepareWizard();
                        }}
                      />
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                        {tr("在 Vultr 控制台创建 API Key（权限选 All APIs）后粘贴；只保存在本机。", "Create an API Key in the Vultr console (All APIs) and paste it here. Stored only on this device.")}
                      </Text>
                    </View>
                  ) : (
                    <Row label="Vultr API Key" value={tr("已保存", "Saved")} />
                  )}
                  {cloudConfigured() && cloudAccountsEnabled() && cloudAccounts().length > 0 ? (
                    <View style={{ gap: 6 }}>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>{tr("云账户", "Cloud account")}</Text>
                      <Select
                        testID="wizard-cloud-account-select"
                        items={cloudAccounts().map((account) => ({ value: account.id, title: accountOptionTitle(account.label, account.provider) }))}
                        value={cloudAccountId() || null}
                        onChange={(event) => {
                          if (event.value) selectCloudAccount(event.value);
                        }}
                        accessibilityLabel={tr("云账户", "Cloud account")}
                        popupClass="rounded-2xl border border-border bg-card p-2"
                        popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                        backdropClass="bg-black/45"
                        listClass="p-2"
                        listStyle={{ gap: 4 }}
                        itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                        itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                        trigger={
                          <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                            <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>{accountOptionTitle(selectedCloudAccountLabel(), cloudProvider())}</Text>
                            <SelectChevron />
                          </View>
                        }
                      />
                    </View>
                  ) : null}
                  <PrimaryButton
                    testID="wizard-price"
                    label={cloudConfigured() ? tr("查询推荐套餐与价格", "Check recommended plan & price") : tr("保存 Key 并查询套餐", "Save key & view plans")}
                    tone="primary"
                    onPress={prepareWizard}
                    disabled={currentBusy() || (!cloudConfigured() && !cloudKey().trim())}
                    busy={isBusyAction("wizard-price")}
                  />
                  {!cloudConfigured() && cloudKey().trim() ? (
                    <Text testID="cloud-key-hint" class="text-foreground" style={{ fontSize: textSize(12) }}>
                      {tr("已填写 API Key。若键盘遮挡按钮，请点键盘“完成”或收起键盘。", "API Key entered. If the keyboard covers the button, tap Done or dismiss it.")}
                    </Text>
                  ) : null}
                  <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
                    {tr("推荐约 $3.50/月，自动备份已关闭；确认价格后才会创建。", "Recommended plan is about $3.50/month with backups off. Nothing is created until you confirm.")}
                    {tr("首次联网请允许“无线局域网与蜂窝网络”。", " Allow WLAN & Cellular Data when asked on first use.")}
                  </Text>
                  {wizardPlan() ? (
                    <View class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 8 }}>
                      <Text class="text-foreground" style={{ fontSize: textSize(15), fontWeight: "600" }}>
                        {english()
                          ? `$${wizardPlan()!.monthly_usd.toFixed(2)}/month · ${wizardRegion()}`
                          : `$${wizardPlan()!.monthly_usd.toFixed(2)}/月 · ${wizardRegion()}`}
                      </Text>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                        {english()
                          ? `${wizardPlan()!.id} · $${wizardPlan()!.hourly_usd.toFixed(3)}/hour · backups disabled`
                          : `${wizardPlan()!.id} · $${wizardPlan()!.hourly_usd.toFixed(3)}/小时 · 自动备份已关闭`}
                      </Text>
                      <PrimaryButton
                        testID="wizard-create"
                        label={english() ? `Create for $${wizardPlan()!.monthly_usd.toFixed(2)}/month` : `确认创建 $${wizardPlan()!.monthly_usd.toFixed(2)}/月`}
                        tone="primary"
                        onPress={createWizard}
                        disabled={currentBusy()}
                    busy={isBusyAction("wizard-create")}
                  />
                      <ProgressCard
                        testID="wizard-create-progress"
                        active={busy() === "wizard-create"}
                        title={busyText(busy())}
                        phase={waitPhase()}
                        elapsed={waitElapsed()}
                      />
                    </View>
                  ) : null}
                  <PrimaryButton testID="open-advanced-existing" label={tr("我已有 VPS，手动添加", "I already have a VPS")} onPress={() => { wizardAdd.set(false); switchTab("servers"); }} disabled={currentBusy()} />
                  {servers().length === 0 ? (
                    <View style={{ gap: 8 }}>
                      <PrimaryButton testID="first-run-backup-import" label={tr("导入备份和密钥", "Import backup and key")} onPress={importBackup} disabled={currentBusy()} busy={isBusyAction("backup-import")} />
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                        {tr("先选加密备份 JSON，再选恢复密钥。导入只保存到本机。", "Choose the encrypted JSON backup, then its recovery key. Import saves a local copy only.")}
                      </Text>
                      <InlineNotice testID="first-run-backup-feedback" text={backupNotice()} error={backupNoticeError()} />
                    </View>
                  ) : null}
                </Section>
              ) : null}
              {wizardStep() === "created" || (wizardStep() === "idle" && simpleResumable()) ? (
                <Section icon={globeIcon} title={tr("配置域名并连接", "Configure domain & connect")} accessory={<Badge label={tr("待完成", "To do")} tone="muted" />}>
                  <Row label={tr("服务器 IP", "Server IP")} value={wizardHost() || simpleResumable()?.host || ""} />
                  <PermissionHint />
                  <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                    {tr("没有域名也能继续：使用免费临时域名（基于服务器 IP 自动解析），无需注册或配置 DNS。", "No domain? Continue with a free temporary domain that resolves from the server IP automatically. No signup or DNS setup needed.")}
                  </Text>
                  <View class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 8 }}>
                    <View style={{ gap: 3 }}>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
                        {tr("免费临时域名（无需注册）", "Free temporary domain (no signup)")}
                      </Text>
                      <Text testID="wizard-temp-domain-preview" class="text-foreground" style={{ fontSize: textSize(15), fontWeight: "600", lineHeight: textSize(21) }}>
                        {tempDomainPreview() || tr("等待服务器 IP", "Waiting for server IP")}
                      </Text>
                    </View>
                    <ProgressCard
                      testID="wizard-temp-progress"
                      active={busy() === "wizard-temp"}
                      title={busyText(busy())}
                      phase={waitPhase()}
                      elapsed={waitElapsed()}
                    />
                    <PrimaryButton
                      testID="wizard-temp-domain"
                      label={tr("使用免费临时域名并连接", "Use temporary domain & connect")}
                      tone="primary"
                      onPress={useTempDomainAndDeploy}
                      disabled={currentBusy() || !tempDomainPreview()}
                      busy={isBusyAction("wizard-temp")}
                    />
                    {!wizardOwnDomain() ? (
                      <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                    ) : null}
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                      {tr("临时域名由 sslip.io 免费提供，会自动指向服务器 IP 并签发 HTTPS 证书；长期使用建议绑定自己的域名。", "The temporary domain is provided free by sslip.io and points to your server IP automatically with an HTTPS certificate. For long-term use, bind your own domain.")}
                    </Text>
                  </View>
                  <PrimaryButton
                    testID="wizard-own-domain-toggle"
                    label={wizardOwnDomain() ? tr("收起自己的域名设置", "Hide custom domain options") : tr("我已有域名，配置解析", "I already have a domain")}
                    onPress={() => wizardOwnDomain.set(!wizardOwnDomain())}
                    disabled={currentBusy()}
                  />
                  {wizardOwnDomain() ? (
                    <View style={{ gap: 10 }}>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
                        {tr("推荐用 Cloudflare 免费 DNS 自动完成；如果域名不在 Cloudflare，也可以手动添加 A 记录。", "Recommended: finish automatically with Cloudflare free DNS. If your domain is not on Cloudflare, you can add an A record manually.")}
                      </Text>
                      {dnsAccountsEnabled() && dnsAccounts().length > 0 ? (
                        <View style={{ gap: 6 }}>
                          <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>{tr("解析账户", "DNS account")}</Text>
                          <Select
                            testID="wizard-dns-account-select"
                            items={dnsAccounts().map((account) => ({ value: account.id, title: accountOptionTitle(account.label, account.provider) }))}
                            value={dnsAccountId() || null}
                            onChange={(event) => {
                              if (event.value) selectDnsAccount(event.value);
                            }}
                            accessibilityLabel={tr("域名解析账户", "DNS account")}
                            popupClass="rounded-2xl border border-border bg-card p-2"
                            popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                            backdropClass="bg-black/45"
                            listClass="p-2"
                            listStyle={{ gap: 4 }}
                            itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                            itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                            trigger={
                              <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                                <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>{accountOptionTitle(selectedDnsAccountLabel(), dnsProvider())}</Text>
                                <SelectChevron />
                              </View>
                            }
                          />
                        </View>
                      ) : null}
                      {dnsConfigured() && dnsZones().length > 0 ? (
                        <View style={{ gap: 6 }}>
                          <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>
                            {tr("Cloudflare 根域名", "Cloudflare root domain")}
                          </Text>
                          <Select
                            testID="wizard-zone-select"
                            items={dnsZones().map((zone) => ({ value: zone.domain, title: zone.domain }))}
                            value={dnsZones().find((zone) => zone.domain.toLowerCase() === wizardZone().trim().toLowerCase())?.domain ?? null}
                            onChange={(event) => {
                              if (event.value && !currentBusy()) handleWizardZone(event.value);
                            }}
                            accessibilityLabel={tr("Cloudflare 根域名", "Cloudflare root domain")}
                            popupClass="rounded-2xl border border-border bg-card p-2"
                            popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                            backdropClass="bg-black/45"
                            listClass="p-2"
                            listStyle={{ gap: 4 }}
                            itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                            itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                            searchClass="rounded-xl border border-input bg-background"
                            searchStyle={{ fontSize: textSize(15), paddingLeft: 12, paddingRight: 12, minHeight: 44 }}
                            trigger={
                              <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                                <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>
                                  {wizardZone().trim() || tr("选择根域名", "Choose root domain")}
                                </Text>
                                <SelectChevron />
                              </View>
                            }
                          />
                        </View>
                      ) : (
                        <Field
                          testID="wizard-zone"
                          label={tr("根域名（Cloudflare 托管，例如 example.com）", "Root domain (hosted on Cloudflare, e.g. example.com)")}
                          value={wizardZone()}
                          onChange={handleWizardZone}
                          placeholder="example.com"
                        />
                      )}
                      {oauthAvailable() && !dnsConfigured() ? (
                        <View style={{ gap: 8 }}>
                          <PrimaryButton
                            testID="wizard-cloudflare-login"
                            label={tr("通过 Cloudflare 登录（免费 DNS）", "Sign in to Cloudflare (free DNS)")}
                            tone="primary"
                            onPress={loginCloudflare}
                            disabled={currentBusy()}
                    busy={isBusyAction("wizard-oauth")}
                  />
                          <PrimaryButton
                            testID="wizard-token-toggle"
                            label={wizardTokenFallback() ? tr("收起 API Token", "Hide API Token") : tr("改用 API Token", "Use API Token instead")}
                            onPress={() => wizardTokenFallback.set(!wizardTokenFallback())}
                            disabled={currentBusy()}
                          />
                        </View>
                      ) : null}
                      {!dnsConfigured() && !oauthAvailable() ? (
                        <InlineNotice testID="wizard-oauth-unavailable" text={oauthUnavailableMessage()} />
                      ) : null}
                      {!dnsConfigured() && (!oauthAvailable() || wizardTokenFallback()) ? (
                        <Field
                          testID="wizard-dns-token"
                          label="CLOUDFLARE API TOKEN（Zone:Read + DNS:Edit）"
                          value={wizardDnsToken()}
                          onChange={wizardDnsToken.set}
                          placeholder={tr("只保存在本机，不会上传", "Stored only on this device; never uploaded")}
                          masked
                        />
                      ) : null}
                      {dnsConfigured() ? (
                        <Row
                          label="Cloudflare DNS"
                          value={dnsZones().map((item) => item.domain).join(", ") || tr("已配置", "Configured")}
                        />
                      ) : null}
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                        {oauthAvailable()
                          ? tr("只申请免费 DNS 权限，不开启付费功能。若登录页无法加载，可改用 API Token 或手动解析。", "Requests free DNS permissions only. If the sign-in page won't load, use an API Token or manual DNS instead.")
                          : tr("只使用 Cloudflare 免费 DNS。Token 可在 My Profile → API Tokens 创建，只保存在本机。", "Uses Cloudflare free DNS only. Create a token in My Profile → API Tokens; stored only on this device.")}
                      </Text>
                      <View style={{ gap: 6 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>
                          {tr("服务器域名", "Server domain")}
                        </Text>
                        {wizardDomain().trim() ? (
                          <View style={{ flexDirection: "row", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                            <Badge label={wizardCustomDomain() ? tr("自定义", "Custom") : tr("自动推荐", "Recommended")} tone="info" />
                            <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "600" }}>{wizardDomain().trim()}</Text>
                          </View>
                        ) : (
                          <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                            {tr("选择根域名后会自动生成，例如 edge.example.com。", "Generated automatically after choosing a root domain, e.g. edge.example.com.")}
                          </Text>
                        )}
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                          {tr(
                            "自定义时只需填写子域名部分（例如 edge），完整域名会自动拼接为 子域名.根域名；建议使用中性子域名，避免 vpn、proxy 等关键词。",
                            "For a custom domain, enter only the subdomain prefix (e.g. edge); the full domain is built as subdomain.root. Use a neutral subdomain and avoid words like vpn or proxy.",
                          )}
                        </Text>
                        <PrimaryButton
                          testID="wizard-custom-domain-toggle"
                          label={wizardCustomDomain() ? tr("收起自定义域名", "Hide custom domain") : tr("自定义子域名", "Custom subdomain")}
                          onPress={() => wizardCustomDomain.set(!wizardCustomDomain())}
                          disabled={currentBusy()}
                        />
                        {wizardCustomDomain() ? (
                          <View style={{ gap: 4 }}>
                            <Field
                              testID="wizard-domain"
                              label={
                                normalizeWizardDomain(wizardZone())
                                  ? tr("子域名（仅填写前缀）", "Subdomain (prefix only)")
                                  : tr("自定义服务器域名", "Custom server domain")
                              }
                              value={normalizeWizardDomain(wizardZone()) ? wizardSubdomain() : wizardDomain()}
                              onChange={
                                normalizeWizardDomain(wizardZone())
                                  ? handleWizardSubdomain
                                  : wizardDomain.set
                              }
                              placeholder={normalizeWizardDomain(wizardZone()) ? "edge" : "edge.example.com"}
                            />
                            {normalizeWizardDomain(wizardZone()) ? (
                              <Text
                                testID="wizard-domain-preview"
                                class={wizardSubdomainError() ? "text-destructive" : "text-muted-foreground"}
                                style={{ fontSize: textSize(12), lineHeight: textSize(17) }}
                              >
                                {wizardSubdomainError() ||
                                  tr(
                                    `完整域名：${wizardDomain() || `（子域名）.${normalizeWizardDomain(wizardZone())}`}`,
                                    `Full domain: ${wizardDomain() || `(subdomain).${normalizeWizardDomain(wizardZone())}`}`,
                                  )}
                              </Text>
                            ) : null}
                          </View>
                        ) : null}
                      </View>
                      <InlineNotice testID="wizard-own-domain-feedback" text={connectNotice()} error={connectNoticeError()} />
                      <ProgressCard
                        testID="wizard-own-domain-progress"
                        active={busy() === "wizard-dns"}
                        title={busyText(busy())}
                        phase={waitPhase()}
                        elapsed={waitElapsed()}
                      />
                      <PrimaryButton
                        testID="wizard-auto-dns"
                        label={tr("自动配置域名并部署", "Configure domain & deploy")}
                        tone="primary"
                        onPress={autoDnsAndDeploy}
                        disabled={
                          currentBusy() ||
                          !wizardZone().trim() ||
                          !wizardDnsReady() ||
                          !wizardDomain().trim() ||
                          Boolean(wizardSubdomainError())
                        }
                        busy={isBusyAction("wizard-dns")}
                      />
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
                        {tr("首次连接会请求 VPN 权限；中国区请允许“无线局域网与蜂窝网络”。若域名不在 Cloudflare，请在服务商添加 A 记录指向服务器 IP，再点下方手动部署。", "Allow VPN permission on first connect. In mainland China, allow WLAN & Cellular Data. If your domain is not on Cloudflare, add an A record pointing to the server IP, then deploy below.")}
                      </Text>
                      <ProgressCard
                        testID="wizard-deploy-progress"
                        active={busy() === "wizard-deploy"}
                        title={busyText(busy())}
                        phase={waitPhase()}
                        elapsed={waitElapsed()}
                      />
                      <PrimaryButton
                        testID="wizard-deploy"
                        label={tr("我已手动配置解析，部署并连接", "I added DNS manually — deploy & connect")}
                        onPress={deployWizard}
                        disabled={currentBusy() || !wizardDomain().trim() || Boolean(wizardSubdomainError())}
                        busy={isBusyAction("wizard-deploy")}
                      />
                    </View>
                  ) : null}
                  {wizardManagedName() && connectNoticeError() ? (
                    wizardRebuildConfirm() ? (
                      <ConfirmPanel
                        testID="wizard-rebuild"
                        cancelTestID="wizard-rebuild-cancel"
                        title={tr("确认销毁并重新创建？", "Destroy and recreate?")}
                        message={tr("将销毁当前 Vultr 实例并回到第 1 步重新创建，新实例会重新计费。", "This destroys the current Vultr instance and returns to step 1 to recreate it; a new instance will be billed.")}
                        confirmLabel={tr("确认销毁并重新创建", "Confirm destroy & recreate")}
                        onConfirm={() => void rebuildWizardServer()}
                        onCancel={() => {
                          wizardRebuildConfirm.set(false);
                          connectNotice.set("");
                          connectNoticeError.set(false);
                        }}
                        disabled={currentBusy()}
                        busy={isBusyAction("wizard-rebuild")}
                      />
                    ) : (
                      <PrimaryButton
                        testID="wizard-rebuild"
                        label={tr("服务器连接异常？销毁并重新创建", "Server connection issue? Destroy & recreate")}
                        tone="danger"
                        onPress={rebuildWizardServer}
                        disabled={currentBusy()}
                        busy={isBusyAction("wizard-rebuild")}
                      />
                    )
                  ) : null}
                  <PrimaryButton testID="open-advanced-created" label={tr("稍后在“服务器”中继续", "Continue later in Servers")} onPress={() => switchTab("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "deployed" ? (
                <Section icon={circleCheckIcon} title={tr("服务器已部署", "Server deployed")} accessory={<Badge label={tr("待连接", "Ready to connect")} tone="info" />}>
                  <Row label={tr("服务器", "Server")} value={wizardServerId()} />
                  {servers().find((item) => item.id === wizardServerId()) ? (
                    <RoutingControls server={servers().find((item) => item.id === wizardServerId())!} prefix="wizard-deployed" />
                  ) : null}
                  <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                  <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                    {tr("部署完成，但 VPN 尚未连接。点击下方按钮重试连接。", "Deployment is complete, but VPN is not connected. Tap below to connect.")}
                  </Text>
                  <PermissionHint />
                  <PrimaryButton
                    testID="wizard-connect"
                    label={vpnConnecting() ? tr("正在连接…", "Connecting…") : tr("连接 VPN", "Connect VPN")}
                    tone="primary"
                    onPress={connectWizard}
                    disabled={currentBusy() || vpnTransitioning()}
                    busy={vpnConnecting() || isBusyAction("connect") || isBusyAction("disconnect")}
                  />
                  <PrimaryButton testID="open-advanced-deployed" label={tr("打开服务器", "Open Servers")} onPress={() => switchTab("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "idle" && simpleReadyServer() ? (
                <Section
                  prominent
                  icon={shieldCheckIcon}
                  title={
                    readyServerHealth() === "unreachable"
                      ? tr("服务器不可达", "Server unreachable")
                      : readyConnection() === "connected"
                        ? tr("已连接", "Connected")
                        : readyConnection() === "connecting"
                          ? tr("正在连接…", "Connecting…")
                          : readyOtherServer()
                            ? tr("已连接其他服务器", "Connected to another server")
                            : readyServerHealth() === "checking"
                              ? tr("正在检查服务器…", "Checking server…")
                              : vpn().status === "error" || connectNoticeError()
                                ? tr("连接失败", "Connection failed")
                                : tr("服务器已就绪", "Server ready")
                  }
                  accessory={
                    <Badge
                      label={
                        readyServerHealth() === "unreachable"
                          ? tr("无法连接", "Unreachable")
                          : readyConnection() === "connected"
                            ? vpnBadgeLabel(vpn().status)
                            : readyOtherServer()
                              ? tr("切换可用", "Switch ready")
                              : readyServerHealth() === "checking"
                                ? tr("检查中", "Checking")
                                : vpnBadgeLabel(vpn().status)
                      }
                      tone={
                        readyServerHealth() === "unreachable"
                          ? "danger"
                          : readyConnection() === "connected"
                            ? "success"
                            : readyOtherServer()
                              ? "info"
                              : readyServerHealth() === "checking"
                                ? "info"
                                : vpn().status === "error"
                                  ? "danger"
                                  : "muted"
                      }
                    />
                  }
                >
                  {simpleReadyServer()!.domain || wizardDomain() ? (
                    <Row label={tr("访问域名", "Access domain")} value={simpleReadyServer()!.domain || wizardDomain()} />
                  ) : null}
                  <Row label={tr("服务器", "Server")} value={simpleReadyServer()!.host} />
                  {countryLabel(simpleReadyServer()!.country_code, simpleReadyServer()!.country) ? (
                    <Row label={tr("国家/地区", "Country")} value={countryLabel(simpleReadyServer()!.country_code, simpleReadyServer()!.country)} />
                  ) : null}
                  <Row label={tr("服务商", "Provider")} value={providerLabel(simpleReadyServer()!.provider)} />
                  <TrafficSummary prefix="connect" />
                  <RoutingControls server={simpleReadyServer()!} prefix="connect" />
                  <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                  {readyOtherServer() && readyServerHealth() !== "unreachable" ? (
                    <InlineNotice
                      testID="connect-switch-feedback"
                      text={tr(
                        `当前 VPN 已连接到 ${readyOtherServer()}。连接 ${simpleReadyServer()!.id} 会先断开原连接，再建立新的 VPN 隧道。`,
                        `VPN is active on ${readyOtherServer()}. Connecting ${simpleReadyServer()!.id} will disconnect it and switch.`,
                      )}
                    />
                  ) : null}
                  {readyServerHealth() === "unreachable" ? (
                    <InlineNotice
                      testID="connect-health-feedback"
                      text={readyConnection() === "connected"
                        ? tr("当前 VPN 连接的服务器已无法连接，连接可能已中断（实例可能已销毁、网络变化或 SSH 被阻止）。请断开后到服务器页确认实例状态。", "The server for the current VPN connection is unreachable; the connection may have dropped (instance destroyed, network changed, or SSH blocked). Disconnect and check the instance on the Servers tab.")
                        : readyServerHealthDetail() || tr("服务器当前不可达：实例可能已销毁、网络不可用或 SSH 端口被阻止。请确认实例仍在运行；如果已销毁，请到服务器页移除该条目。", "The server is unreachable: the instance may have been destroyed, the network is unavailable, or SSH is blocked. Check that the instance is running; if it was destroyed, remove it on the Servers tab.")}
                      error
                    />
                  ) : null}
                  <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                    {readyConnection() === "connected"
                      ? readyServerHealth() === "unreachable"
                        ? tr("服务器当前不可达，VPN 隧道可能已中断。请断开连接并确认服务器实例仍在运行；若实例已销毁，请在服务器页移除该条目。", "The server is unreachable and the VPN tunnel may have dropped. Disconnect and confirm the instance is still running; if it was destroyed, remove the entry on the Servers tab.")
                        : tr("网络已就绪，可以正常使用；更多管理功能在服务器页。", "Connected. You are ready to go; more tools are on the Servers tab.")
                      : readyServerHealth() === "checking"
                        ? tr("正在确认服务器实例是否仍在线…", "Checking whether the server instance is still online…")
                        : readyServerHealth() === "unreachable"
                          ? tr("此服务器的实例可能已被销毁。确认服务器未销毁后，可重新检查；若已销毁，请在服务器页移除该条目。", "This server instance may have been destroyed. Once you confirm it is still running, check again; if it was destroyed, remove the entry on the Servers tab.")
                          : readyOtherServer()
                            ? tr(
                              `当前 VPN 已连接到 ${readyOtherServer()}。连接 ${simpleReadyServer()!.id} 会先断开原连接，再建立新的 VPN 隧道。`,
                              `VPN is active on ${readyOtherServer()}. Connecting ${simpleReadyServer()!.id} will disconnect it and switch.`,
                            )
                            : vpn().status === "error"
                              ? tr("未能建立 VPN 隧道。可能原因：未允许 VPN 配置，或当前网络无法访问服务器。请检查后重试。", "Couldn't establish the VPN tunnel. This may be because VPN permission wasn't granted or the server is unreachable. Check and try again.")
                              : tr("服务器已部署并获取配置，点击下方按钮连接 VPN。", "Your server is ready. Tap below to connect VPN.")}
                  </Text>
                  {readyConnection() !== "connected" && !readyOtherServer() ? (
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                      {tr("首次连接需要在系统弹窗中允许 VPN 配置。", "On first connect, allow VPN configuration in the system prompt.")}
                    </Text>
                  ) : null}
                  <PrimaryButton
                    testID="wizard-connect"
                    large
                    label={
                      readyConnection() === "connected"
                        ? tr("断开 VPN", "Disconnect VPN")
                        : readyServerHealth() === "unreachable"
                          ? tr("重新检查服务器", "Check server again")
                          : readyServerHealth() === "checking"
                            ? tr("正在检查…", "Checking…")
                            : vpnConnecting()
                              ? tr("正在连接…", "Connecting…")
                              : readyOtherServer()
                                ? tr("切换并连接", "Switch & connect")
                                : vpn().status === "error" || connectNoticeError()
                                  ? tr("重试连接", "Retry connection")
                                  : tr("连接 VPN", "Connect VPN")
                    }
                    tone={readyConnection() === "connected" ? "danger" : "primary"}
                    onPress={() => {
                      if (readyConnection() !== "connected" && readyServerHealth() === "unreachable" && simpleReadyServer()) {
                        void verifyServerHealth(simpleReadyServer()!.id);
                        return;
                      }
                      toggleVpn();
                    }}
                    disabled={currentBusy() || vpnTransitioning() || (readyConnection() !== "connected" && readyServerHealth() === "checking")}
                    busy={vpnConnecting() || isBusyAction("connect") || isBusyAction("disconnect") || (readyConnection() !== "connected" && readyServerHealth() === "checking")}
                  />
                  <PrimaryButton testID="open-advanced-manage" label={tr("管理服务器", "Manage servers")} onPress={() => switchTab("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "done" ? (
                <Section
                  icon={shieldCheckIcon}
                  title={serverConnectionState(wizardServerId()) === "connected" ? tr("连接已就绪", "Connection ready") : tr("服务器已就绪", "Server ready")}
                  accessory={
                    <Badge
                      label={
                        serverConnectionState(wizardServerId()) === "connected"
                          ? vpnBadgeLabel(vpn().status)
                          : otherConnectedServer(wizardServerId())
                            ? tr("已连接其他服务器", "Other server connected")
                            : vpnBadgeLabel(vpn().status)
                      }
                      tone={
                        serverConnectionState(wizardServerId()) === "connected"
                          ? "success"
                          : otherConnectedServer(wizardServerId())
                            ? "info"
                            : vpn().status === "error"
                              ? "danger"
                              : "muted"
                      }
                    />
                  }
                >
                  <Text class="text-foreground" style={{ fontSize: textSize(13) }}>
                    {serverConnectionState(wizardServerId()) === "connected"
                      ? tr("服务器已部署并连接，网络已就绪。", "Server deployed and connected. Your network is ready.")
                      : otherConnectedServer(wizardServerId())
                        ? tr(
                          `服务器已部署。当前已连接到 ${otherConnectedServer(wizardServerId())}，点击下方按钮会先断开并切换。`,
                          `Server deployed. VPN is active on ${otherConnectedServer(wizardServerId())}; switching will disconnect it first.`,
                        )
                        : tr("服务器已部署；点击下方按钮重新连接。", "Server deployed. Tap below to reconnect.")}
                  </Text>
                  {wizardDomain() ? <Row label={tr("访问域名", "Access domain")} value={wizardDomain()} /> : null}
                  {servers().find((item) => item.id === wizardServerId()) ? (
                    <RoutingControls server={servers().find((item) => item.id === wizardServerId())!} prefix="wizard-done" />
                  ) : null}
                  <TrafficSummary prefix="wizard-done" />
                  <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                  {wizardDomain().endsWith(".sslip.io") ? (
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                      {tr("当前使用免费临时域名；长期使用可在“高级”设置中绑定自己的域名并重新部署。", "You are using a free temporary domain. For long-term use, bind your own domain in Servers and redeploy.")}
                    </Text>
                  ) : null}
                  <PrimaryButton
                    testID="wizard-connect"
                    label={
                      serverConnectionState(wizardServerId()) === "connected"
                        ? tr("断开 VPN", "Disconnect VPN")
                        : vpnConnecting()
                          ? tr("正在连接…", "Connecting…")
                          : otherConnectedServer(wizardServerId())
                            ? tr("切换并连接", "Switch & connect")
                            : tr("连接 VPN", "Connect VPN")
                    }
                    tone={serverConnectionState(wizardServerId()) === "connected" ? "danger" : "primary"}
                    onPress={() => {
                      if (serverConnectionState(wizardServerId()) === "connected") {
                        void disconnect();
                      } else {
                        void connectWizard();
                      }
                    }}
                    disabled={currentBusy() || vpnTransitioning()}
                    busy={vpnConnecting() || isBusyAction("connect") || isBusyAction("disconnect")}
                  />
                  <PrimaryButton testID="open-advanced-done" label={tr("管理服务器", "Manage servers")} onPress={() => switchTab("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "idle" && servers().length > 0 && !simpleResumable() && !simpleReadyServer() ? (
                <Section icon={serversIcon} title={tr("我的服务器", "My servers")}>
                  <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                  <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
                    {english()
                      ? `${servers().length} server(s) added. Use the Connect tab to connect; manage deployment, backups, DNS and costs in Servers and Settings.`
                      : `已添加 ${servers().length} 台服务器；点击顶部“连接”即可。部署、备份、DNS、成本等管理在高级设置。`}
                  </Text>
                  {servers().map((server) => (
                    <Row
                      label={`${server.id} · ${server.profile_fetched ? tr("已获取配置", "Config fetched") : tr("未获取配置", "Config not fetched")}`}
                      value={`${server.user}@${server.host}:${server.port}`}
                    />
                  ))}
                  <PrimaryButton testID="open-advanced-manage" label={tr("打开服务器", "Open Servers")} onPress={() => switchTab("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              </>}
              side={
              <Section
                icon={linkIcon}
                title={tr("导入的配置 / 订阅", "Imported profiles & subscriptions")}
                accessory={importedProfiles().length > 0 ? <Badge label={String(importedProfiles().length)} tone="muted" /> : undefined}
              >
                <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(18) }}>
                  {tr(
                    "通过订阅链接或二维码导入第三方配置（仅支持 HTTPS 与 Shadowrocket 的 sub:// 链接）；支持切换节点连接并执行安全的本地代理/路由/ DNS 子集，不提供文本/文件导入导出。",
                    "Import third-party profiles from subscription URLs or QR (HTTPS and Shadowrocket sub:// links only); supports node selection and a sanitized local-proxy/route/DNS subset, without text/file import or export.",
                  )}
                </Text>
                {profileNoticeTarget() ? null : (
                  <InlineNotice testID="profiles-feedback" text={profilesNotice()} error={profilesNoticeError()} />
                )}
                <Field
                  testID="profile-url"
                  label={tr("订阅链接", "SUBSCRIPTION URL")}
                  value={profileUrl()}
                  onChange={profileUrl.set}
                  placeholder="https://example.com/subscription 或 sub://..."
                  clearable
                  onSubmit={() => {
                    if (!currentBusy() && profileUrl().trim()) void importProfile();
                  }}
                />
                <View style={{ flexDirection: "row", gap: 8, width: "100%" }}>
                  <View style={{ flex: 1, minWidth: 0 }}>
                    <PrimaryButton
                      testID="profile-import"
                      label={tr("导入订阅", "Import subscription")}
                      tone="primary"
                      onPress={() => importProfile()}
                      disabled={currentBusy() || !profileUrl().trim()}
                      busy={isBusyAction("profile-import")}
                    />
                  </View>
                  <View style={{ flex: 1, minWidth: 0 }}>
                    <PrimaryButton
                      testID="profile-scan"
                      label={qrCameraAvailable() ? tr("扫描二维码", "Scan QR") : tr("选择二维码图片", "Choose QR image")}
                      onPress={scanProfile}
                      disabled={currentBusy()}
                      busy={isBusyAction("profile-scan")}
                    />
                  </View>
                </View>
                {qrCameraAvailable() ? null : (
                  <Text testID="qr-camera-fallback-note" class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
                    {tr(
                      "当前设备系统未向应用开放摄像头（如 PICO 4）；点“选择二维码图片”可从设备中选择包含订阅二维码的图片。",
                      "This device does not expose its camera to third-party apps (for example PICO 4). Tap “Choose QR image” to pick an image containing the subscription QR code.",
                    )}
                  </Text>
                )}
                <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
                  {tr(
                    "仅支持 VLESS+Reality（非 XHTTP）和 Hysteria2。导入后会剥离 experimental/远程 rule_set 并移除不安全 TLS 节点。",
                    "Supports VLESS+Reality (non-XHTTP) and Hysteria2. Imported experimental/remote rule-sets are stripped and insecure-TLS nodes are rejected.",
                  )}
                </Text>
                {importedProfiles().map((profile) => {
                  const supportedNodes = (profile.nodes ?? []).filter((node) => node.supported);
                  const selectedNode = (profile.nodes ?? []).find((node) => node.id === profile.selected_node_id);
                  const latencyList = profileLatencies()[profile.id] ?? [];
                  const selectedLatency = latencyList.find((item) => item.id === profile.selected_node_id);
                  const skipped = profile.skipped_nodes ?? [];
                  const warnings = profile.warnings ?? [];
                  return (
                    <View
                      testID={`imported-profile-${profile.id}`}
                      class="rounded-xl border border-border bg-muted"
                      style={{ padding: 12, gap: 8 }}
                    >
                      <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                        <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "600", flexShrink: 1 }}>
                          {profile.name}
                        </Text>
                        <Badge label={profileFormatLabel(profile.source_format)} tone="muted" />
                      </View>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                        {`${profile.supported_node_count}/${profile.node_count} ${tr("可用节点", "usable nodes")} · ${profile.engine} · ${profile.source_masked ?? ""}`}
                      </Text>
                      {profile.error ? (
                        <Text testID={`profile-error-${profile.id}`} class="text-destructive" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                          {localizeMessage(profile.error)}
                        </Text>
                      ) : null}
                      {skipped.length > 0 ? (
                        <Text testID={`profile-skipped-${profile.id}`} class="text-warning" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                          {tr(
                            `已跳过 ${skipped.length} 个不支持或不安全的节点（${skipped.slice(0, 2).map((node) => `${node.name}: ${node.protocol}`).join("；")}${skipped.length > 2 ? "…" : ""}）`,
                            `Skipped ${skipped.length} unsupported or unsafe node(s) (${skipped.slice(0, 2).map((node) => `${node.name}: ${node.protocol}`).join("; ")}${skipped.length > 2 ? "…" : ""})`,
                          )}
                        </Text>
                      ) : null}
                      {warnings.length > 0 ? (
                        <Text testID={`profile-warnings-${profile.id}`} class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
                          {warnings.slice(0, 3).join(" · ") + (warnings.length > 3 ? "…" : "")}
                        </Text>
                      ) : null}
                      <Select
                        testID={`profile-node-select-${profile.id}`}
                        items={supportedNodes.map((node) => {
                          const latency = latencyList.find((item) => item.id === node.id)?.latency_ms;
                          const suffix = typeof latency === "number" ? ` · ${latency} ms` : "";
                          return { value: node.id, title: `${withCountryFlag(node.name, node.country_code)}${suffix}` };
                        })}
                        value={supportedNodes.find((node) => node.id === profile.selected_node_id)?.id ?? null}
                        onChange={(event) => {
                          if (event.value && event.value !== profile.selected_node_id && !currentBusy()) {
                            void selectProfileNode(profile.id, event.value);
                          }
                        }}
                        accessibilityLabel={tr("选择节点", "Choose node")}
                        popupClass="rounded-2xl border border-border bg-card p-2"
                        popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                        backdropClass="bg-black/45"
                        listClass="p-2"
                        listStyle={{ gap: 4 }}
                        itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                        itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                        trigger={
                          <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                            <View style={{ flex: 1, gap: 3, minWidth: 0 }}>
                              <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>
                                {selectedNode ? withCountryFlag(selectedNode.name, selectedNode.country_code) : tr("选择节点", "Choose node")}
                              </Text>
                              {selectedNode ? (
                                <View style={{ flexDirection: "row", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
                                  <Badge label={profileRiskLabel(selectedNode.risk)} tone={profileRiskTone(selectedNode.risk)} />
                                  <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>{selectedNode.protocol}</Text>
                                </View>
                              ) : null}
                            </View>
                            <SelectChevron />
                          </View>
                        }
                      />
                      {selectedNode?.risk === "caution" ? (
                        <Text testID={`profile-risk-${profile.id}`} class="text-warning" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                          {profileRiskReason(selectedNode)}
                        </Text>
                      ) : null}
                      {latencyList.length > 0 ? (
                        <Text testID={`profile-latency-summary-${profile.id}`} class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                          {typeof selectedLatency?.latency_ms === "number"
                            ? tr(`当前节点延迟 ${selectedLatency.latency_ms} ms`, `Selected node latency ${selectedLatency.latency_ms} ms`)
                            : tr("测速完成，当前节点不可达", "Latency test finished; selected node unreachable")}
                        </Text>
                      ) : null}
                      <PrimaryButton
                        testID={`profile-latency-${profile.id}`}
                        label={tr("测速并自动选择", "Test & auto-select")}
                        onPress={() => testProfileLatency(profile.id)}
                        disabled={currentBusy()}
                        busy={profileBusy(profile.id, "profile-latency")}
                      />
                      <PrimaryButton
                        testID={`profile-connect-${profile.id}`}
                        label={
                          serverConnectionState(profile.id) === "connected"
                            ? tr("断开 VPN", "Disconnect VPN")
                            : otherConnectedServer(profile.id) && !vpnConnecting()
                              ? tr("切换并连接", "Switch & connect")
                              : vpnConnecting()
                                ? tr("正在连接…", "Connecting…")
                                : tr("连接 VPN", "Connect VPN")
                        }
                        tone={serverConnectionState(profile.id) === "connected" ? "danger" : "primary"}
                        onPress={() => (serverConnectionState(profile.id) === "connected" ? disconnectProfile() : connectProfile(profile.id))}
                        disabled={currentBusy() || vpnTransitioning()}
                        busy={profileBusy(profile.id, "profile-connect") || profileBusy(profile.id, "profile-disconnect") || (vpnConnecting() && (vpn().server ?? "") === profile.id)}
                      />
                      <View style={{ flexDirection: "row", gap: 8, width: "100%" }}>
                        <View style={{ flex: 1, minWidth: 0 }}>
                          <PrimaryButton
                            testID={`profile-refresh-${profile.id}`}
                            label={tr("刷新订阅", "Refresh")}
                            onPress={() => refreshProfile(profile.id)}
                            disabled={currentBusy()}
                            busy={profileBusy(profile.id, "profile-refresh")}
                          />
                        </View>
                        <View style={{ flex: 1, minWidth: 0 }}>
                          <PrimaryButton
                            testID={`profile-export-${profile.id}`}
                            label={profileExportId() === profile.id ? tr("隐藏链接", "Hide link") : tr("链接/二维码", "Link / QR")}
                            onPress={() => toggleProfileExport(profile)}
                            disabled={currentBusy()}
                            busy={profileBusy(profile.id, "profile-export")}
                          />
                        </View>
                      </View>
                      {profileExportId() === profile.id && profileExport() ? (
                        <View testID={`profile-export-card-${profile.id}`} class="rounded-xl border border-border bg-background" style={{ padding: 10, gap: 8 }}>
                          <Text testID={`profile-export-hidden-${profile.id}`} class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                            {tr("订阅链接已隐藏，点击复制后会进入剪贴板，可直接粘贴到客户端。", "The subscription link is hidden. Copy it to the clipboard and paste it into your client.")}
                          </Text>
                          <PrimaryButton
                            testID={`profile-export-copy-${profile.id}`}
                            tone={profileExportCopied() === profile.id ? "primary" : "secondary"}
                            label={profileExportCopied() === profile.id ? tr("已复制", "Copied") : tr("复制订阅链接", "Copy subscription link")}
                            onPress={() => copyProfileExport(profile.id, profileExport()!)}
                            disabled={currentBusy()}
                            busy={profileBusy(profile.id, "profile-copy")}
                          />
                          {profileExport()!.qr ? (
                            <QrMatrixView testID={`profile-export-qr-${profile.id}`} qr={profileExport()!.qr!} />
                          ) : null}
                        </View>
                      ) : null}
                      <InlineNotice
                        testID={`profile-feedback-${profile.id}`}
                        text={profileNoticeTarget() === profile.id ? profilesNotice() : ""}
                        error={profilesNoticeError()}
                      />
                      {profileDeleteConfirm() === profile.id ? (
                        <ConfirmPanel
                          testID={`profile-delete-${profile.id}`}
                          cancelTestID={`profile-delete-${profile.id}-cancel`}
                          title={tr("确认删除本地订阅？", "Delete local subscription?")}
                          message={tr("仅删除本机保存的订阅与配置，不会修改第三方订阅服务。", "Removes the subscription and configs stored on this device only; the third-party subscription service is unchanged.")}
                          confirmLabel={tr("确认删除本地订阅", "Confirm delete local subscription")}
                          onConfirm={() => void deleteProfile(profile.id)}
                          onCancel={() => profileDeleteConfirm.set("")}
                          disabled={currentBusy()}
                          busy={profileBusy(profile.id, "profile-delete")}
                        />
                      ) : (
                        <PrimaryButton
                          testID={`profile-delete-${profile.id}`}
                          label={tr("删除本地订阅", "Delete local subscription")}
                          tone="danger"
                          onPress={() => {
                            if (!currentBusy()) profileDeleteConfirm.set(profile.id);
                          }}
                          disabled={currentBusy()}
                          busy={profileBusy(profile.id, "profile-delete")}
                        />
                      )}
                    </View>
                  );
                })}
              </Section>
              }
            />
          ) : null}
          {tab() === "servers" ? (
            <View style={{ gap: 12, width: "100%" }}>
              <DisclosureSection
                icon={plusIcon}
                title={tr("添加服务器", "Add server")}
                subtitle={tr("通过云服务商自动创建，或手动添加已有 VPS。", "Create automatically with a cloud provider, or add an existing VPS manually.")}
                open={addServerOpen()}
                onToggle={() => addServerOpen.set(!addServerOpen())}
                testID="add-server-toggle"
              >
                  <PrimaryButton testID="add-vultr-server" label={tr("使用 Vultr 创建新服务器", "Create a new server with Vultr")} tone="primary" onPress={startAddWizard} disabled={currentBusy()} />
              <DisclosureSection
                icon={plusIcon}
                title={tr("我已有 VPS（手动添加）", "I already have a VPS")}
                subtitle={tr("填写服务器地址即可；SSH 密钥可在设置中一键生成。", "Just enter the server address; generate an SSH key in Settings if needed.")}
                open={manualAddOpen()}
                onToggle={() => manualAddOpen.set(!manualAddOpen())}
                testID="manual-add-toggle"
              >
                <View style={{ gap: 8 }}>
                  <View style={formRowStyle()}>
                    <Field testID="input-name" label={tr("名称", "NAME")} value={newName()} onChange={newName.set} placeholder="test" grow />
                    <Field testID="input-host" label={tr("地址", "HOST")} value={newHost()} onChange={newHost.set} placeholder="server.example.com" grow />
                    <PrimaryButton testID="add-server" label={tr("添加", "Add")} onPress={addServer} disabled={currentBusy()} tone="primary"  busy={isBusyAction("add")} />
                  </View>
                  <DisclosureSection
                    icon={slidersIcon}
                    title={tr("自定义端口 / 用户", "Custom port / user")}
                    subtitle={tr("默认使用端口 22、用户 root；一般无需修改。", "Defaults to port 22 and user root; usually no change needed.")}
                    open={manualAdvancedOpen()}
                    onToggle={() => manualAdvancedOpen.set(!manualAdvancedOpen())}
                    testID="manual-advanced-toggle"
                  >
                    <View style={formRowStyle()}>
                      <View style={{ width: adaptiveLayout().compactForm ? "100%" : 88 }}>
                        <Field testID="input-port" label={tr("端口", "PORT")} value={newPort()} onChange={newPort.set} placeholder="22" />
                      </View>
                      <View style={{ width: adaptiveLayout().compactForm ? "100%" : 112 }}>
                        <Field testID="input-user" label={tr("用户", "USER")} value={newUser()} onChange={newUser.set} placeholder="root" />
                      </View>
                    </View>
                  </DisclosureSection>
                  {sshPublicKey() ? (
                    <View class="rounded-xl border border-border bg-muted" style={{ padding: 10, gap: 4 }}>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
                        {tr("公钥已自动生成；添加到 VPS 的 authorized_keys 即可：", "Public key generated automatically; add it to the VPS authorized_keys:")}
                      </Text>
                      <Text class="text-foreground" style={{ fontSize: textSize(11), fontFamily: "Menlo", userSelect: "text" }}>
                        {sshPublicKey()}
                      </Text>
                    </View>
                  ) : null}
                </View>
              </DisclosureSection>
              </DisclosureSection>

              <View
                style={{
                  flexDirection: adaptiveLayout().split && current() ? "row" : "column",
                  alignItems: adaptiveLayout().split && current() ? "flex-start" : "stretch",
                  gap: adaptiveLayout().gap,
                  width: "100%",
                  maxWidth: "100%",
                }}
              >
                <View
                  style={{
                    width: adaptiveLayout().split && current() ? adaptiveLayout().listWidth : "100%",
                    maxWidth: adaptiveLayout().split && !current() ? 560 : undefined,
                    alignSelf: adaptiveLayout().split && !current() ? "center" : "auto",
                    flexShrink: 0,
                    gap: adaptiveLayout().gap,
                  }}
                >
              <Section icon={serversIcon} title={tr("服务器", "Servers")}>
                <InlineNotice testID="server-feedback" text={serverNotice()} error={serverNoticeError()} />
                {servers().length === 0 ? (
                  <View class="rounded-lg border border-border bg-muted" style={{ padding: 14, gap: 6 }}>
                    <Text class="text-foreground" style={{ fontSize: textSize(15), fontWeight: "600" }}>
                      {tr("还没有服务器", "No servers yet")}
                    </Text>
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                      {tr("使用上方「添加服务器」通过 Vultr 一键创建，或手动添加已有 VPS。", "Use Add server above to create one with Vultr in a few taps, or add an existing VPS manually.")}
                    </Text>
                    {!sshConfigured() ? (
                      <Text class="text-destructive" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                        {tr("当前尚未配置 SSH 私钥；保存后即可探测主机指纹并部署。", "No SSH private key configured yet. Save one to probe the host key and deploy.")}
                      </Text>
                    ) : null}
                  </View>
                ) : (
                  visibleServers().map((server) => (
                    <View
                      testID={`server-${server.id}`}
                      role="button"
                      accessibilityState={{ selected: selected() === server.id }}
                      onPress={() => selectServer(server.id)}
                      class={selected() === server.id ? "rounded-xl border border-primary bg-muted" : "rounded-xl border border-border"}
                      android={{ ripple: { color: "rgba(0,0,0,0.12)" }, elevation: 1 }}
                      style={{ padding: adaptiveLayout().isTouch ? 12 : 10, gap: 4, borderRadius: adaptiveLayout().radiusCard }}
                    >
                      <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                        <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "600", flexShrink: 1 }}>
                          {compactWithFlag(server.id, server.country_code, 28)}
                        </Text>
                        <View style={{ flexDirection: "row", gap: 4, flexShrink: 0, flexWrap: "wrap", justifyContent: "flex-end" }}>
                          <Badge label={providerLabel(server.provider)} tone={(server.provider ?? "manual") === "vultr" ? "info" : "muted"} />
                          {serverConnectionState(server.id) === "connected" ? <Badge label={tr("已连接", "Connected")} tone="success" /> : null}
                          {selected() === server.id ? <Badge label={tr("当前使用", "Active")} tone="info" /> : null}
                          <Badge
                            label={serverHealthLabel(server.id, server.profile_fetched)}
                            tone={serverHealthTone(server.id, server.profile_fetched)}
                          />
                        </View>
                      </View>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
                        {server.domain
                          ? compactMiddle(server.domain, 40)
                          : compactMiddle(`${server.user}@${server.host}:${server.port}`)}
                      </Text>
                      {server.domain ? (
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                          {compactMiddle(`${server.user}@${server.host}:${server.port}`)}
                        </Text>
                      ) : null}
                    </View>
                  ))
                )}
                {servers().length > 4 ? (
                  <ListToggle
                    testID="servers-list-toggle"
                    expanded={serversExpanded()}
                    total={servers().length}
                    onToggle={() => serversExpanded.set(!serversExpanded())}
                  />
                ) : null}
              </Section>
                </View>
                {current() ? (
                <View style={{ flexGrow: adaptiveLayout().split ? 1 : 0, flexShrink: 1, flexBasis: adaptiveLayout().split ? 0 : "auto", minWidth: 0, width: adaptiveLayout().split ? "auto" : "100%", gap: adaptiveLayout().gap }}>
                <View testID="server-detail-group" style={{ gap: 12, width: "100%" }}>
                  <Section
                    prominent
                    icon={serversIcon}
                    title={tr(`服务器 ${compactMiddle(current()!.id, 24)}`, `Server ${compactMiddle(current()!.id, 24)}`)}
                    accessory={
                      <View style={{ flexDirection: "row", gap: 4, flexShrink: 0, flexWrap: "wrap", justifyContent: "flex-end" }}>
                        <Badge label={providerLabel(current()!.provider)} tone={(current()!.provider ?? "manual") === "vultr" ? "info" : "muted"} />
                        {selectedConnection() === "connected" ? <Badge label={tr("已连接", "Connected")} tone="success" /> : null}
                        <Badge
                          label={serverHealthLabel(current()!.id, current()!.profile_fetched)}
                          tone={serverHealthTone(current()!.id, current()!.profile_fetched)}
                        />
                      </View>
                    }
                  >
                    {current()!.domain ? <Row label={tr("访问域名", "Access domain")} value={current()!.domain ?? ""} /> : null}
                    <Row label={tr("地址", "Address")} value={`${current()!.user}@${current()!.host}:${current()!.port}`} />
                    {countryLabel(current()!.country_code, current()!.country) ? (
                      <Row label={tr("国家/地区", "Country")} value={countryLabel(current()!.country_code, current()!.country)} />
                    ) : null}
                    <Row label={tr("客户端配置", "Profile")} value={current()!.profile_fetched ? tr("已获取", "Fetched") : tr("未获取", "Not fetched")} />
                    {selectedServerHealth() === "unreachable" ? (
                      <InlineNotice
                        testID="server-health-feedback"
                        text={tr("服务器当前不可达：实例可能已销毁、网络不可用或 SSH 端口被阻止。请确认实例仍在运行；如果已销毁，请移除该服务器条目。", "The server is unreachable: the instance may have been destroyed, the network is unavailable, or SSH is blocked. Check that the instance is running; if it was destroyed, remove this server entry.")}
                        error
                      />
                    ) : null}
                    {selectedOtherServer() ? (
                      <InlineNotice
                        testID="server-switch-feedback"
                        text={tr(
                          `当前 VPN 已连接到 ${selectedOtherServer()}。连接此服务器会先断开原连接并切换。`,
                          `VPN is active on ${selectedOtherServer()}. Connecting this server will disconnect it and switch.`,
                        )}
                      />
                    ) : null}
                    <View style={{ gap: 8 }}>
                      {current()!.profile_fetched ? (
                        <PrimaryButton
                          testID="server-quick-connect"
                          label={
                            selectedConnection() === "connected"
                              ? tr("断开 VPN", "Disconnect VPN")
                              : selectedOtherServer() && !vpnConnecting()
                                ? tr("切换并连接", "Switch & connect")
                                : selectedServerHealth() === "unreachable"
                                  ? tr("重新检查服务器", "Check server again")
                                  : selectedServerHealth() === "checking"
                                    ? tr("正在检查…", "Checking…")
                                    : vpnConnecting()
                                      ? tr("正在连接…", "Connecting…")
                                      : tr("连接 VPN", "Connect VPN")
                          }
                          tone={selectedConnection() === "connected" ? "danger" : "primary"}
                          onPress={() => {
                            if (selectedConnection() !== "connected" && selectedServerHealth() === "unreachable" && current()) {
                              void verifyServerHealth(current()!.id);
                              return;
                            }
                            toggleVpn();
                          }}
                          disabled={currentBusy() || vpnTransitioning() || (selectedConnection() !== "connected" && selectedServerHealth() === "checking")}
                          busy={vpnConnecting() || isBusyAction("connect") || isBusyAction("disconnect") || (selectedConnection() !== "connected" && selectedServerHealth() === "checking")}
                        />
                      ) : (
                        <PrimaryButton
                          testID="server-start-setup"
                          label={tr("开始配置", "Start setup")}
                          tone="primary"
                          onPress={() => startServerSetup(current()!.id)}
                          disabled={currentBusy()}
                        />
                      )}
                      <PrimaryButton testID="open-connect-tab" label={tr("前往连接页", "Open Connect")} onPress={() => switchTab("connect")} disabled={currentBusy()} />
                    </View>
                  </Section>

                  <DisclosureSection
                    icon={globeIcon}
                    title={tr("域名与解析", "Domain & DNS")}
                    subtitle={
                      current()?.domain
                        ? `${tr("当前生效", "Active")}：${current()!.domain} · ${providerLabel(dnsProvider())}`
                        : dnsConfigured()
                          ? `${providerLabel(dnsProvider())} · ${tr("尚未绑定域名", "No domain bound")}`
                          : tr("未连接域名解析服务", "No DNS provider connected")
                    }
                    open={serverDnsOpen()}
                    onToggle={() => {
                      if (serverDnsOpen()) {
                        serverDnsOpen.set(false);
                        dnsPending.set(null);
                        resetDnsNotice();
                        dnsFallbackConfirm.set(false);
                        dnsLogoutConfirm.set("");
                      } else {
                        serverDnsOpen.set(true);
                      }
                    }}
                    testID="server-dns-toggle"
                  >
                    {dnsAccountsEnabled() && dnsAccounts().length > 0 ? (
                      <View style={{ gap: 6 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>{tr("解析账户", "DNS account")}</Text>
                        <Select
                          testID="server-dns-account-select"
                          items={dnsAccounts().map((account) => ({ value: account.id, title: accountOptionTitle(account.label, account.provider) }))}
                          value={dnsAccountId() || null}
                          onChange={(event) => {
                            if (event.value) selectDnsAccount(event.value);
                          }}
                          accessibilityLabel={tr("域名解析账户", "DNS account")}
                          popupClass="rounded-2xl border border-border bg-card p-2"
                          popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                          backdropClass="bg-black/45"
                          listClass="p-2"
                          listStyle={{ gap: 4 }}
                          itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                          itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                          trigger={
                            <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                              <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>{accountOptionTitle(selectedDnsAccountLabel(), dnsProvider())}</Text>
                              <SelectChevron />
                            </View>
                          }
                        />
                      </View>
                    ) : null}
                    {dnsConfigured() ? (
                      <View style={{ gap: 12 }}>
                {dnsZones().length > 0 ? (
                  <View style={{ gap: 6 }}>
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>
                      {tr("Cloudflare 区域", "Cloudflare zone")}
                    </Text>
                    <Select
                      testID="dns-zone-select"
                      items={dnsZones().map((zone) => ({ value: zone.domain, title: zone.domain }))}
                      value={dnsZones().find((zone) => zone.domain.toLowerCase() === dnsDomain().trim().toLowerCase())?.domain ?? null}
                      onChange={(event) => {
                        if (event.value) selectDnsZone(event.value);
                      }}
                      accessibilityLabel={tr("Cloudflare 区域", "Cloudflare zone")}
                      searchable
                      searchPlaceholder={tr("搜索域名", "Search zones")}
                      searchClass="rounded-xl border border-input bg-background"
                      searchStyle={{ fontSize: textSize(15), paddingLeft: 12, paddingRight: 12, minHeight: 44 }}
                      popupClass="rounded-2xl border border-border bg-card p-2"
                      popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                      backdropClass="bg-black/45"
                      listClass="p-2"
                      listStyle={{ gap: 4 }}
                      itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                      itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                      trigger={
                        <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                          <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>
                            {dnsDomain().trim() || tr("选择 Cloudflare 区域", "Choose Cloudflare zone")}
                          </Text>
                          <SelectChevron />
                        </View>
                      }
                    />
                  </View>
                ) : null}
                <View testID="dns-target-card" class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 10 }}>
                  <View style={{ gap: 8 }}>
                  <Row label="IPv4" value={dnsIp() || "—"} />
                  <View testID="dns-active-domain" style={{ flexDirection: "row", alignItems: "flex-start", justifyContent: "space-between", gap: 8, width: "100%", maxWidth: "100%" }}>
                    <View style={{ flexDirection: "row", alignItems: "center", gap: 6, flexShrink: 0, maxWidth: "45%" }}>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(14), lineHeight: textSize(19) }}>{tr("当前生效域名", "Active domain")}</Text>
                    </View>
                    <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "flex-end", gap: 6, flexWrap: "wrap", flex: 1, flexShrink: 1 }}>
                      {dnsTargetServer()?.domain ? (
                        <Badge testID="dns-active-domain-badge" label={tr("当前生效", "Active")} tone="success" dot />
                      ) : null}
                      <Text testID="dns-active-domain-value" class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", lineHeight: textSize(19), textAlign: "right", flexShrink: 1 }}>
                        {compactMiddle(dnsTargetServer()?.domain || tr("尚未部署", "Not deployed"))}
                      </Text>
                    </View>
                  </View>
                  <View style={{ gap: 6 }}>
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>
                      {tr("主机名", "Hostname")}
                    </Text>
                    <Select
                      testID="dns-host-select"
                      items={dnsHostOptions().map((host) => ({ value: host, title: host }))}
                      value={dnsHostOptions().find((host) => isSelectedHostOption(host)) ?? null}
                      onChange={(event) => {
                        if (event.value) {
                          resetDnsNotice();
                          dnsHost.set(event.value);
                        }
                      }}
                      accessibilityLabel={tr("主机名", "Hostname")}
                      popupClass="rounded-2xl border border-border bg-card p-2"
                      popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                      backdropClass="bg-black/45"
                      listClass="p-2"
                      listStyle={{ gap: 4 }}
                      itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                      itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                      trigger={
                        <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                          <View style={{ flex: 1, gap: 3, minWidth: 0 }}>
                            <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>
                              {dnsHost().trim() || tr("选择主机名", "Choose hostname")}
                            </Text>
                            {dnsHost().trim() ? (
                              <View style={{ flexDirection: "row", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
                                {isActiveHostOption(dnsHost()) ? (
                                  <Badge testID="dns-host-active-badge" label={tr("当前生效", "Active")} tone="success" dot />
                                ) : null}
                                {!isActiveHostOption(dnsHost()) ? (
                                  <Badge label={tr("已选择", "Selected")} tone="info" />
                                ) : null}
                                {dnsHostOptions()[0]?.toLowerCase() === dnsHost().trim().toLowerCase() && dnsHost().trim().toLowerCase().startsWith("edge.") && !isActiveHostOption(dnsHost()) ? (
                                  <Badge label={tr("推荐", "Recommended")} tone="info" />
                                ) : null}
                              </View>
                            ) : null}
                          </View>
                          <SelectChevron />
                        </View>
                      }
                    />
                  </View>
                  </View>
                {!dnsIp().trim() ? (
                  <Text testID="dns-missing-ip" class="text-warning" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                    {tr("未找到服务器 IPv4，请展开下方“手动设置主机名 / IPv4”填写。", "No server IPv4 found; expand “Set hostname / IPv4 manually” below.")}
                  </Text>
                ) : null}
                <View style={{ gap: 8 }}>
                  <PrimaryButton testID="dns-prepare" label={tr("检查并准备更新", "Check & prepare update")} onPress={prepareDns} disabled={currentBusy() || !dnsHost().trim() || !dnsIp().trim()}  busy={isBusyAction("dns-prepare")} />
                  {dnsPending() ? (
                    <PrimaryButton testID="dns-apply" label={tr("确认更新 DNS", "Confirm DNS update")} tone="primary" onPress={applyDns} disabled={currentBusy()}  busy={isBusyAction("dns-set")} />
                  ) : null}
                </View>
                <ProgressCard
                  testID="dns-progress"
                  active={busy() === "dns-set" || busy() === "dns-fallback-temp"}
                  title={busyText(busy())}
                  phase={waitPhase()}
                  elapsed={waitElapsed()}
                />
                {tempDomainForTarget() && !(isTemporaryDomain(dnsTargetServer()?.domain) && (dnsTargetServer()?.domain ?? "").trim().toLowerCase() === tempDomainForTarget()) ? (
                  <View style={{ gap: 6 }}>
                    {dnsFallbackConfirm() ? (
                      <ConfirmPanel
                        testID="dns-fallback-temp"
                        cancelTestID="dns-fallback-temp-cancel"
                        title={tr("确认回退到临时域名？", "Fall back to temporary domain?")}
                        message={tr("VPS 将改用临时域名并重新部署，自定义域名不再生效，同时会清理旧域名的 Cloudflare A/AAAA 记录。", "The VPS will switch to a temporary domain and redeploy; the custom domain stops working and old Cloudflare A/AAAA records will be removed.")}
                        confirmLabel={tr("确认回退到临时域名并部署", "Confirm fallback and redeploy")}
                        onConfirm={() => {
                          dnsFallbackConfirm.set(false);
                          void fallbackToTempDomain();
                        }}
                        onCancel={() => dnsFallbackConfirm.set(false)}
                        disabled={currentBusy()}
                        busy={isBusyAction("dns-fallback-temp")}
                      />
                    ) : (
                      <PrimaryButton
                        testID="dns-fallback-temp"
                        label={tr("回退到临时域名并部署", "Fall back to temporary domain and redeploy")}
                        onPress={() => {
                          if (!currentBusy()) dnsFallbackConfirm.set(true);
                        }}
                        disabled={currentBusy()}
                      />
                    )}
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                      {tr(
                        "回退后 VPS 只使用临时域名，自定义域名不再生效，并会清理旧域名的 Cloudflare A/AAAA 记录，避免记录越积越多。",
                        "After falling back, only the temporary domain is served and the old domain's Cloudflare A/AAAA records are removed to avoid accumulating stale records.",
                      )}
                    </Text>
                  </View>
                ) : null}

                <DisclosureSection
                  icon={slidersIcon}
                  title={tr("手动设置主机名 / IPv4", "Set hostname / IPv4 manually")}
                  subtitle={tr("通常无需展开；仅自动值不适用时使用。", "Usually unnecessary; use only if automatic values don't fit.")}
                  open={dnsManualOpen()}
                  onToggle={() => dnsManualOpen.set(!dnsManualOpen())}
                  testID="dns-manual-toggle"
                >
                  <View style={formRowStyle()}>
                    <Field testID="dns-host" label={tr("主机名", "HOST")} value={dnsHost()} onChange={(value) => { resetDnsNotice(); dnsHost.set(value); }} placeholder="edge.example.com" grow />
                    <Field testID="dns-ip" label="IPv4" value={dnsIp()} onChange={(value) => { resetDnsNotice(); dnsIp.set(value); }} placeholder="203.0.113.10" grow />
                  </View>
                </DisclosureSection>
              
                </View>
                        <InlineNotice testID="dns-feedback" text={dnsNotice()} error={dnsNoticeError()} />
                      </View>
                    ) : (
                      <View style={{ gap: 8 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                          {tr("尚未连接域名解析服务。请先在设置中连接 Cloudflare，再回来为这台服务器绑定域名。", "No DNS provider is connected yet. Connect Cloudflare in Settings, then come back to bind a domain to this server.")}
                        </Text>
                        <PrimaryButton
                          testID="open-dns-settings"
                          label={tr("前往设置连接 Cloudflare", "Connect Cloudflare in Settings")}
                          onPress={() => {
                            switchTab("settings");
                            dnsOpen.set(true);
                          }}
                          disabled={currentBusy()}
                        />
                        <InlineNotice testID="dns-feedback" text={dnsNotice()} error={dnsNoticeError()} />
                        {tempDomainForTarget() && !(isTemporaryDomain(current()?.domain) && (current()?.domain ?? "").trim().toLowerCase() === tempDomainForTarget()) ? (
                          <View style={{ gap: 6 }}>
                            {dnsFallbackConfirm() ? (
                              <ConfirmPanel
                                testID="dns-fallback-temp"
                                cancelTestID="dns-fallback-temp-cancel"
                                title={tr("确认回退到临时域名？", "Fall back to temporary domain?")}
                                message={tr("VPS 将改用临时域名并重新部署，自定义域名不再生效，同时会清理旧域名的 Cloudflare A/AAAA 记录。", "The VPS will switch to a temporary domain and redeploy; the custom domain stops working and old Cloudflare A/AAAA records will be removed.")}
                                confirmLabel={tr("确认回退到临时域名并部署", "Confirm fallback and redeploy")}
                                onConfirm={() => {
                                  dnsFallbackConfirm.set(false);
                                  void fallbackToTempDomain();
                                }}
                                onCancel={() => dnsFallbackConfirm.set(false)}
                                disabled={currentBusy()}
                                busy={isBusyAction("dns-fallback-temp")}
                              />
                            ) : (
                              <PrimaryButton
                                testID="dns-fallback-temp"
                                label={tr("回退到临时域名并部署", "Fall back to temporary domain and redeploy")}
                                onPress={() => {
                                  if (!currentBusy()) dnsFallbackConfirm.set(true);
                                }}
                                disabled={currentBusy()}
                              />
                            )}
                          </View>
                        ) : null}
                        <ProgressCard
                          testID="dns-progress"
                          active={busy() === "dns-set" || busy() === "dns-fallback-temp"}
                          title={busyText(busy())}
                          phase={waitPhase()}
                          elapsed={waitElapsed()}
                        />
                      </View>
                    )}
                  </DisclosureSection>

                  <DisclosureSection
                    icon={linkIcon}
                    title={tr("订阅链接与二维码", "Subscription links & QR")}
                    subtitle={tr(
                      `服务器 ${current()!.id} · 订阅链接与二维码`,
                      `Server ${current()!.id} · subscription links & QR`,
                    )}
                    open={subscriptionLinksOpen()}
                    onToggle={() => {
                      const next = !subscriptionLinksOpen();
                      subscriptionLinksOpen.set(next);
                      subscriptionQr.set("");
                      if (next && current() && !currentBusy()) void loadSubscriptionLinks(current()!.id);
                    }}
                    testID="subscription-links-toggle"
                  >
                    {isBusyAction("subscription-links") ? (
                      <View testID="subscription-links-loading" style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
                        <Spinner />
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>{tr("正在获取订阅链接…", "Loading subscription links…")}</Text>
                      </View>
                    ) : null}
                    {subscriptionLinks().map((link) => (
                      <View
                        testID={`subscription-link-${link.format}`}
                        class="rounded-xl border border-border bg-muted"
                        style={{ padding: 12, gap: 8 }}
                      >
                        <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                          <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "600", flexShrink: 1 }}>
                            {subscriptionFormatLabel(link.format)}
                          </Text>
                          <Badge label={tr("含访问凭据", "Contains credentials")} tone="muted" />
                        </View>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
                          {subscriptionFormatHint(link.format)}
                        </Text>
                        <Text testID={`subscription-link-hidden-${link.format}`} class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                          {tr("链接已隐藏，点击下方复制后会进入剪贴板，可直接粘贴到客户端。", "The link is hidden. Copy it to the clipboard and paste it into your client.")}
                        </Text>
                        <View style={{ flexDirection: "row", gap: 8, width: "100%" }}>
                          <View style={{ flex: 1, minWidth: 0 }}>
                            <PrimaryButton
                              testID={`subscription-copy-${link.format}`}
                              tone={subscriptionCopied() === link.format ? "primary" : "secondary"}
                              label={subscriptionCopied() === link.format ? tr("已复制", "Copied") : tr("复制链接", "Copy link")}
                              onPress={() => copySubscriptionLink(link)}
                              disabled={currentBusy()}
                            />
                          </View>
                          <View style={{ flex: 1, minWidth: 0 }}>
                            <PrimaryButton
                              testID={`subscription-qr-toggle-${link.format}`}
                              label={subscriptionQr() === link.format ? tr("隐藏二维码", "Hide QR") : tr("显示二维码", "Show QR")}
                              onPress={() => subscriptionQr.set(subscriptionQr() === link.format ? "" : link.format)}
                              disabled={currentBusy()}
                            />
                          </View>
                        </View>
                        {subscriptionQr() === link.format && link.qr ? (
                          <QrMatrixView testID={`subscription-qr-${link.format}`} qr={link.qr} />
                        ) : null}
                      </View>
                    ))}
                    <InlineNotice testID="subscription-links-feedback" text={subscriptionNotice()} error={subscriptionNoticeError()} />
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
                      {tr(
                        "订阅链接包含访问凭据，请勿公开分享；如链接泄露，请在服务器上轮换订阅路径。",
                        "Subscription links contain access credentials. Keep them private and rotate the subscription path on the server if leaked.",
                      )}
                    </Text>
                  </DisclosureSection>

                  <DisclosureSection
                    icon={slidersIcon}
                    title={tr("分流与规则", "Routing & rules")}
                    subtitle={tr(`当前模式：${routingModeLabel(current()!.routing_mode)}`, `Mode: ${routingModeLabel(current()!.routing_mode)}`)}
                    open={routingOpen()}
                    onToggle={() => routingOpen.set(!routingOpen())}
                    testID="routing-toggle"
                  >
                    <RoutingControls server={current()!} prefix="server" />
                  </DisclosureSection>

                  <DisclosureSection
                    icon={rocketIcon}
                    title={tr("部署与更新", "Deploy & update")}
                    subtitle={
                      current()?.domain
                        ? `${tr("当前域名", "Domain")}：${compactMiddle(current()!.domain ?? "", 32)}`
                        : tr("尚未配置域名，部署前请先在“域名与解析”中配置。", "No domain yet; configure one under Domain & DNS before deploying.")
                    }
                    open={deployOpen()}
                    onToggle={() => deployOpen.set(!deployOpen())}
                    testID="deploy-toggle"
                  >
                  <InlineNotice testID="deploy-feedback" text={deployNotice()} error={deployNoticeError()} />
                  <ProgressCard
                    testID="deploy-progress"
                    active={busy() === "deploy"}
                    title={busyText(busy())}
                    phase={waitPhase()}
                    elapsed={waitElapsed()}
                  />
                  {!current()?.domain ? (
                    <Text testID="deploy-missing-domain" class="text-warning" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                      {tr("请先在连接页或设置 → 域名解析中配置并部署域名，再进行重新部署。", "Configure and deploy a domain from Connect or Settings → DNS before redeploying.")}
                    </Text>
                  ) : (
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                      {tr("将保留当前域名与服务器配置，重新上传脚本/应用更新并刷新客户端配置。", "Keeps the active domain and server settings, re-uploads scripts/app updates and refreshes client configs.")}
                    </Text>
                  )}
                  <PrimaryButton testID="deploy-server" label={tr(`重新部署 ${current()!.id}`, `Redeploy ${current()!.id}`)} tone="primary" onPress={() => deployServer(current()!.id)} busy={isBusyAction("deploy")} disabled={currentBusy() || !current()?.domain} />
                  </DisclosureSection>

                  <DisclosureSection
                    icon={activityIcon}
                    title={tr("连接与检查", "Connection & checks")}
                    subtitle={tr("探测主机指纹、信任密钥、预检查和获取客户端配置。", "Probe the host key, trust it, run checks and fetch the client config.")}
                    open={diagnosticsOpen()}
                    onToggle={() => diagnosticsOpen.set(!diagnosticsOpen())}
                    testID="diagnostics-toggle"
                  >
                    <View style={{ gap: 8 }}>
                      {probeValue() && current() && probeValue()!.id === current()!.id && probeValue()!.trust === "untrusted" ? (
                        <View style={{ flexDirection: "row", gap: 8, width: "100%" }}>
                          <View style={{ flex: 1, minWidth: 0 }}>
                            <PrimaryButton testID="probe-key" label={tr("探测主机密钥", "Probe host key")} onPress={() => probeServer(current()!.id)} busy={isBusyAction("probe")} disabled={currentBusy()} />
                          </View>
                          <View style={{ flex: 1, minWidth: 0 }}>
                            <PrimaryButton
                              testID="trust-key"
                              busy={isBusyAction("trust")}
                              label={tr("信任密钥", "Trust key")}
                              onPress={() => trustServer(current()!.id)}
                              disabled={currentBusy()}
                            />
                          </View>
                        </View>
                      ) : (
                        <PrimaryButton testID="probe-key" label={tr("探测主机密钥", "Probe host key")} onPress={() => probeServer(current()!.id)} busy={isBusyAction("probe")} disabled={currentBusy()} />
                      )}
                      <View style={{ flexDirection: "row", gap: 8, width: "100%" }}>
                        <View style={{ flex: 1, minWidth: 0 }}>
                          <PrimaryButton testID="check-server" label={tr("预检查", "Check")} onPress={() => checkServer(current()!.id)} busy={isBusyAction("check")} disabled={currentBusy()} />
                        </View>
                        <View style={{ flex: 1, minWidth: 0 }}>
                          <PrimaryButton testID="fetch-profile" label={tr("获取配置", "Fetch profile")} onPress={() => fetchProfile(current()!.id)} busy={isBusyAction("fetch")} disabled={currentBusy()} />
                        </View>
                      </View>
                      {cloudManaged().some(m => m.server === selected()) ? (
                        <View style={{ gap: 6 }}>
                          <PrimaryButton testID="cloud-traffic" label={tr("查看 Vultr 流量（最近 7 条）", "Vultr traffic (last 7 records)")} onPress={loadTraffic} disabled={currentBusy()} />
                          {trafficReport() ? <Text style={{ fontSize: textSize(12) }}>{trafficReport()}</Text> : null}
                        </View>
                      ) : null}
                      <PrimaryButton testID="server-traffic" label={tr("查看流量/使用量", "Server traffic / usage")} onPress={() => void loadServerTraffic(current()!.id)} busy={isBusyAction("server-traffic")} disabled={currentBusy()} />
                      {serverTrafficReport() ? (
                        <Text testID="server-traffic-report" class="text-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(18) }}>
                          {serverTrafficReport()}
                        </Text>
                      ) : null}
                      <PrimaryButton testID="status-server" label={tr("服务状态", "Status")} onPress={() => statusServer(current()!.id)} busy={isBusyAction("status")} disabled={currentBusy()} />
                      {maintenance() === "restart:" + current()!.id ? (
                        <ConfirmPanel testID="restart-confirm" title={tr("重启全部服务？", "Restart all services?")}
                          message={current()!.id + tr(" 的连接会暂时中断。", " will briefly disconnect.")}
                          confirmLabel={tr("确认重启", "Restart")} onConfirm={() => void performMaintenance(current()!.id, "restart")}
                          onCancel={() => maintenance.set("")} disabled={currentBusy()} />
                      ) : (
                        <PrimaryButton testID="restart-server" label={tr("重启服务", "Restart services")} disabled={currentBusy()} onPress={() => maintenance.set("restart:" + current()!.id)} />
                      )}
                      {maintenance() === "upgrade:" + current()!.id ? (
                        <View style={{ gap: 8 }}>
                          <Field testID="upgrade-version" label={tr("发布标签", "Release tag")} value={upgradeTag()} onChange={upgradeTag.set} placeholder="0.9.0" />
                          <Field testID="upgrade-pin" label="easynet.tar.gz SHA-256" value={upgradeDigest()} onChange={upgradeDigest.set} placeholder={tr("输入可信发布摘要", "Trusted release digest")} />
                          <ConfirmPanel testID="upgrade-confirm" title={tr("升级服务端程序？", "Upgrade server software?")}
                            message={current()!.id + tr(" 将校验版本/摘要、重启并验证服务；失败会自动回滚旧版本并保留 .env。", " verifies version/digest, restarts and checks services; a failed upgrade rolls back automatically and keeps .env.")}
                            confirmLabel={tr("校验并升级", "Verify and upgrade")} onConfirm={() => void performMaintenance(current()!.id, "upgrade")}
                            onCancel={() => maintenance.set("")} disabled={currentBusy()} />
                        </View>
                      ) : (
                        <PrimaryButton testID="upgrade-server" label={tr("升级服务端程序", "Upgrade server software")} disabled={currentBusy()} onPress={() => maintenance.set("upgrade:" + current()!.id)} />
                      )}
                    </View>
                    {diagnosticsNotice() ? (
                      <View
                        testID="diagnostics-feedback"
                        class={diagnosticsNoticeError() ? "rounded-xl border border-destructive/40 bg-destructive/5" : "rounded-xl border border-border bg-muted"}
                        style={{ padding: 10 }}
                      >
                        <Text class={diagnosticsNoticeError() ? "text-destructive" : "text-foreground"} style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                          {diagnosticsNotice()}
                        </Text>
                      </View>
                    ) : null}
                    {probeValue() && probeValue()!.id === current()!.id ? (
                      <View class="rounded-xl border border-border" style={{ padding: 12, gap: 4 }}>
                        <Row label={tr("主机指纹", "Fingerprint")} value={probeValue()!.fingerprint} />
                        <Row label={tr("算法", "Key")} value={probeValue()!.algorithm} />
                        <Row label={tr("信任状态", "Trust")} value={probeValue()!.trust} />
                        <Row label="known_hosts" value={probeValue()!.user_known_hosts} />
                        {probeValue()!.trust_detail ? (
                          <Text class="text-destructive" style={{ fontSize: textSize(13) }}>{probeValue()!.trust_detail}</Text>
                        ) : null}
                      </View>
                    ) : null}
                    {findings().length > 0 ? (
                      <View class="rounded-xl border border-border" style={{ padding: 12, gap: 4 }}>
                        {findings().map((finding) => (
                          <Text class="text-foreground" style={{ fontSize: textSize(13) }}>
                            {finding.status.toUpperCase()} · {finding.name} · {finding.detail}
                          </Text>
                        ))}
                      </View>
                    ) : null}
                  </DisclosureSection>

              <DisclosureSection
                icon={terminalIcon}
                title={tr("日志", "Logs")}
                style={{ gridColumn: "1 / -1" }}
                subtitle={tr(`服务器 ${current()!.id} · 查看部署日志或服务状态日志。`, `Server ${current()!.id} · view deploy or service logs.`)}
                open={logsOpen()}
                onToggle={() => {
                  const next = !logsOpen();
                  logsOpen.set(next);
                  if (next && current()) void logsServer(current()!.id);
                }}
                testID="logs-toggle"
              >
                <View style={{ gap: 8 }}>
                  <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>
                    {tr("日志类型", "Log source")}
                  </Text>
                  <Select
                    testID="log-service-select"
                    items={LOG_SERVICE_OPTIONS().map(([value, label]) => ({ value, title: label }))}
                    value={logService() === "" || logService() === "deploy" ? "" : logService()}
                    onChange={(event) => {
                      logService.set(event.value ?? "");
                      if (current()) void logsServer(current()!.id);
                    }}
                    accessibilityLabel={tr("日志类型", "Log source")}
                    popupClass="rounded-2xl border border-border bg-card p-2"
                    popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                    backdropClass="bg-black/45"
                    listClass="p-2"
                    listStyle={{ gap: 4 }}
                    itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                    itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                    trigger={
                      <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                        <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>
                          {logServiceLabel(logService())}
                        </Text>
                        <SelectChevron />
                      </View>
                    }
                  />
                  {busy() === "logs" ? (
                    <View testID="logs-loading" style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
                      <Spinner />
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>{tr("正在加载日志…", "Loading logs…")}</Text>
                    </View>
                  ) : null}
                  <PrimaryButton testID="logs-export" label={tr("导出脱敏日志", "Export redacted logs")} onPress={() => void exportLogs(current()!.id)} busy={isBusyAction("logs-export")} disabled={currentBusy()} />
                </View>
                <InlineNotice testID="logs-feedback" text={logsNotice()} error={logsNoticeError()} />
                {busy() === "logs" ? null : log() ? (
                  <LogOutput text={log()} />
                ) : (
                  <View class="rounded-xl border border-border bg-muted" style={{ padding: 12 }}>
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(13) }}>
                      {tr("暂无日志输出。", "No output yet.")}
                    </Text>
                  </View>
                )}
              </DisclosureSection>

              <DisclosureSection
                icon={archiveIcon}
                title={tr("备份 / 恢复", "Backup / Restore")}
                style={{ gridColumn: "1 / -1" }}
                subtitle={tr(`服务器 ${current()!.id} · 创建、查看与恢复备份。`, `Server ${current()!.id} · create, view and restore backups.`)}
                open={backupsOpen()}
                onToggle={() => {
                  const next = !backupsOpen();
                  backupsOpen.set(next);
                  if (next && current()) void refreshBackups(current()!.id);
                }}
                testID="backups-toggle"
              >
                <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                  {tr("备份与密钥请分开保管。密钥和 YAML 均为明文，仅保存到可信位置。", "Store backups and keys separately. Keys and YAML contain plaintext secrets.")}
                </Text>
                <View style={{ gap: 8 }}>
                  <PrimaryButton testID="backup-import" label={tr("导入备份和密钥", "Import backup and key")} onPress={importBackup} disabled={currentBusy()} />
                  <PrimaryButton testID="export-yaml" label={tr("导出当前服务器 Hysteria2 YAML", "Export current server Hysteria2 YAML")} onPress={() => exportDocument("yaml")} disabled={currentBusy()} />
                  <Row label={tr("备份来源", "Backup source")} value={backupSource() || selected()} />
                  {backupSources().filter(id => id !== backupSource()).map(id => (
                    <PrimaryButton testID={`backup-source-${id}`} label={tr("查看备份 · ", "Show backups · ") + id} onPress={() => refreshBackups(id)} disabled={currentBusy()} />
                  ))}
                  <PrimaryButton testID="backup-create" label={tr("创建备份", "Create backup") + " · " + selected()} tone="primary" onPress={createBackup} disabled={currentBusy() || !selected()}  busy={isBusyAction("backup-create")} />
                  <PrimaryButton testID="backup-load" label={tr("加载备份", "Load backups")} onPress={loadBackups} disabled={currentBusy()}  busy={isBusyAction("backup-list")} />
                </View>
                <InlineNotice testID="backup-feedback" text={backupNotice()} error={backupNoticeError()} />
                {backups().length === 0 ? (
                  <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                    {tr("还没有备份。点击“创建备份”即可自动生成。", "No backups yet. Tap Create backup to make one.")}
                  </Text>
                ) : (backupsExpanded() ? backups() : backups().slice(0, 4)).map((item) => (
                  <View style={{ gap: 4 }}>
                    <PrimaryButton testID={`archive-${item.archive}`} label={(backupArchive() === item.archive ? "✓ " : "") + compactMiddle(item.archive, 32)}
                      onPress={() => { backupPending.set(false); backupArchive.set(item.archive); }} disabled={currentBusy()} />
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                      {item.archive.endsWith(".enb") ? tr("加密", "Encrypted") : tr("旧版未加密", "Legacy unencrypted")} · {item.size} bytes · sha {item.sha256.slice(0, 12)} · {new Date(item.created_unix * 1000).toUTCString()}
                    </Text>
                  </View>
                ))}
                {backups().length > 4 ? (
                  <ListToggle
                    testID="backups-list-toggle"
                    expanded={backupsExpanded()}
                    total={backups().length}
                    onToggle={() => backupsExpanded.set(!backupsExpanded())}
                  />
                ) : null}
                <View style={{ gap: 8 }}>
                  {backupArchive().endsWith(".enb") ? (
                    <View style={{ gap: 8 }}>
                      <PrimaryButton testID="backup-export" label={tr("导出所选加密备份", "Export encrypted backup")} onPress={() => exportDocument("backup")} disabled={currentBusy()} />
                      <PrimaryButton testID="key-export" label={tr("单独导出恢复密钥", "Export recovery key separately")} onPress={() => exportDocument("key")} disabled={currentBusy()} />
                    </View>
                  ) : null}
                  <InlineNotice testID="backup-restore-feedback" text={backupRestoreNotice()} error={backupRestoreNoticeError()} />
                  {backupPending() ? (
                    <ConfirmPanel
                      testID="backup-restore"
                      cancelTestID="backup-restore-cancel"
                      title={tr("确认恢复备份？", "Restore backup?")}
                      message={backupSource() + " / " + backupArchive() + " → " + selected() + " (" + current()!.host + ")" + tr("，将覆盖目标配置、证书与密钥并重新部署。", ". Overwrites target configuration, certificates and keys, then redeploys.")}
                      confirmLabel={tr("确认恢复（覆盖远端状态）", "Confirm restore (overwrites server)")}
                      onConfirm={() => void restoreBackup()}
                      onCancel={() => {
                        backupPending.set(false);
                        backupRestoreNotice.set("");
                        backupRestoreNoticeError.set(false);
                      }}
                      disabled={currentBusy() || !current() || !backupArchive()}
                      busy={isBusyAction("backup-restore")}
                    />
                  ) : (
                    <PrimaryButton
                      testID="backup-restore"
                      label={tr("恢复所选备份到 ", "Restore selected backup to ") + selected()}
                      tone="danger"
                      onPress={restoreBackup}
                      disabled={currentBusy() || !current() || !backupArchive()}
                      busy={isBusyAction("backup-restore")}
                    />
                  )}
                </View>
              </DisclosureSection>

              <DisclosureSection
                icon={trashIcon}
                title={tr("移除服务器", "Remove server")}
                subtitle={tr("仅从本机移除，不影响远端服务器、VPS 实例或 DNS 记录。", "Removes this server from this device only; the remote server, VPS instance and DNS records are untouched.")}
                open={removeOpen()}
                onToggle={() => removeOpen.set(!removeOpen())}
                tone="danger"
                iconTone="danger"
                testID="remove-toggle"
              >
                  {removeConfirm() === current()!.id ? (
                    <ConfirmPanel
                      testID="remove-server"
                      cancelTestID="remove-server-cancel"
                      title={tr("确认移除服务器？", "Remove server?")}
                      message={tr("仅从本机列表移除，不会删除远端服务器、VPS 实例或 DNS 记录。", "Removes this server from this device only; the remote server, VPS instance and DNS records are untouched.")}
                      confirmLabel={tr(`确认移除 ${current()!.id}（仅本机）`, `Confirm remove ${current()!.id} (local only)`)}
                      onConfirm={() => {
                        if (currentBusy()) return;
                        removeConfirm.set("");
                        void removeServer(current()!.id);
                      }}
                      onCancel={() => removeConfirm.set("")}
                      disabled={currentBusy()}
                      busy={isBusyAction("remove")}
                    />
                  ) : (
                    <PrimaryButton
                      testID="remove-server"
                      label={tr(`移除 ${current()!.id}（仅本机）`, `Remove ${current()!.id} (local only)`)}
                      tone="danger"
                      onPress={() => {
                        if (!currentBusy()) removeConfirm.set(current()!.id);
                      }}
                      disabled={currentBusy()}
                    />
                  )}
              </DisclosureSection>
                </View>
                </View>
                ) : null}
              </View>
            </View>
          ) : null}
          {tab() === "settings" ? (
            <SplitLayout main={<>
          <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600", paddingLeft: 4 }}>
            {tr("服务账户", "Service accounts")}
          </Text>
          <DisclosureSection
            icon={cloudIcon}
            title={tr("云服务商账户", "Cloud provider account")}
            subtitle={
              cloudConfigured()
                ? `${providerLabel(cloudProvider())} · ${tr("API Key 已配置", "API Key configured")}`
                : `${providerLabel(cloudProvider())} · ${tr("未配置 · 用于一键创建服务器", "Not configured · create servers")}`
            }
            open={cloudOpen()}
            onToggle={() => {
              if (cloudOpen()) {
                cloudOpen.set(false);
                cloudDestroyConfirm.set("");
                cloudLogoutConfirm.set("");
              } else {
                cloudOpen.set(true);
              }
            }}
            testID="cloud-toggle"
          >
            <Row label={tr("服务商", "Provider")} value={providerLabel(cloudProvider())} />
            <Row label={tr("API Key", "API Key")} value={cloudConfigured() ? tr("已配置", "Configured") : tr("未配置", "Not configured")} />
            <InlineNotice testID="cloud-account-feedback" text={cloudAccountNotice()} error={cloudAccountNoticeError()} />
            {cloudAccountsEnabled() && cloudAccounts().length > 0 ? (
              <View style={{ gap: 6 }}>
                <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>{tr("当前云账户", "Current cloud account")}</Text>
                <Select
                  testID="cloud-account-select"
                  items={cloudAccounts().map((account) => ({ value: account.id, title: accountOptionTitle(account.label, account.provider) }))}
                  value={cloudAccountId() || null}
                  onChange={(event) => {
                    if (event.value) selectCloudAccount(event.value);
                  }}
                  accessibilityLabel={tr("云账户", "Cloud account")}
                  popupClass="rounded-2xl border border-border bg-card p-2"
                  popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                  backdropClass="bg-black/45"
                  listClass="p-2"
                  listStyle={{ gap: 4 }}
                  itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                  itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                  trigger={
                    <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                      <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>{accountOptionTitle(selectedCloudAccountLabel(), cloudProvider())}</Text>
                      <SelectChevron />
                    </View>
                  }
                />
              </View>
            ) : null}
            {cloudAccountsEnabled() && cloudConfigured() ? (
              <PrimaryButton testID="cloud-add-toggle" label={cloudAddOpen() ? tr("收起添加账户", "Hide add account") : tr("添加云账户", "Add cloud account")} onPress={() => cloudAddOpen.set(!cloudAddOpen())} disabled={currentBusy()} />
            ) : null}
            {!cloudConfigured() || cloudAddOpen() ? (
              <View style={formRowStyle()}>
                <Field testID="cloud-key" label="VULTR API KEY" value={cloudKey()} onChange={cloudKey.set} placeholder={cloudAddOpen() ? tr("新云账户 API Key；仅保存在本机 mode 600", "New cloud account API key; stored locally mode 600") : tr("仅保存在本机 mode 600", "Stored only on this device, mode 600")} grow />
                <PrimaryButton testID="cloud-key-save" label={tr("保存 API Key", "Save API Key")} tone="primary" onPress={saveCloudKey} disabled={currentBusy() || !cloudKey().trim()}  busy={isBusyAction("cloud-key")} />
              </View>
            ) : null}
            {cloudConfigured() ? (
              <View style={{ gap: 8 }}>
                <PrimaryButton
                  testID="cloud-open-wizard"
                  label={tr("在连接页一键创建新服务器", "Create a server from Connect")}
                  tone="primary"
                  onPress={() => {
                    cloudOpen.set(false);
                    startAddWizard();
                  }}
                  disabled={currentBusy()}
                />
                <InlineNotice testID="cloud-managed-feedback" text={cloudManagedNotice()} error={cloudManagedNoticeError()} />
                <View style={{ gap: 8 }}>
                  <PrimaryButton
                    testID="cloud-managed-refresh"
                    busy={isBusyAction("cloud-managed")}
                    label={tr("刷新受管实例", "Refresh managed instances")}
                    onPress={() => run("cloud-managed", async () => {
                      const result = await refreshCloud(undefined, true);
                      if (!result) throw new Error(tr("无法读取云账户状态", "Could not read cloud account status"));
                      const removed = result.removed ?? [];
                      if (removed.length > 0) {
                        const listed = await host.call<ServersResult>("servers.list", null, { timeout: 15000 });
                        applyServers(listed);
                      }
                      const warnings = result.warnings ?? [];
                      if (warnings.length > 0) {
                        cloudManagedNoticeError.set(true);
                        cloudManagedNotice.set(tr(`受管实例刷新失败：${warnings[0]}`, `Could not refresh managed instances: ${warnings[0]}`));
                        return;
                      }
                      cloudManagedNoticeError.set(false);
                      cloudManagedNotice.set(
                        removed.length > 0
                          ? tr(`已移除 ${removed.length} 个云端已不存在的受管实例`, `Removed ${removed.length} managed instance${removed.length > 1 ? "s" : ""} no longer present in the cloud`)
                          : tr("受管实例已刷新", "Managed instances refreshed"),
                      );
                    })}
                    disabled={currentBusy()}
                  />
                  {cloudLogoutConfirm() === cloudLogoutKey() ? (
                    <ConfirmPanel
                      testID="cloud-logout"
                      cancelTestID="cloud-logout-cancel"
                      title={tr(`确认退出 ${selectedCloudAccountLabel()} 账户？`, `Sign out of ${selectedCloudAccountLabel()}?`)}
                      message={tr("仅移除本机 API Key，不删除云端实例。", "Removes the local API key only; cloud instances are unchanged.")}
                      confirmLabel={cloudLogoutButtonLabel()}
                      onConfirm={() => void logoutCloud()}
                      onCancel={() => {
                        cloudLogoutConfirm.set("");
                        cloudManagedNotice.set("");
                        cloudManagedNoticeError.set(false);
                      }}
                      disabled={currentBusy()}
                      busy={isBusyAction("cloud-logout")}
                    />
                  ) : (
                    <PrimaryButton
                      testID="cloud-logout"
                      label={cloudLogoutButtonLabel()}
                      tone="danger"
                      onPress={logoutCloud}
                      disabled={currentBusy()}
                      busy={isBusyAction("cloud-logout")}
                    />
                  )}
                </View>

                <View style={{ gap: 8 }}>
                  <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>
                    {tr("受管实例", "Managed instances")}
                  </Text>
                  {cloudManaged().length === 0 ? (
                    <View class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 4 }}>
                      <Text class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600" }}>
                        {tr("还没有受管实例", "No managed instances yet")}
                      </Text>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                        {tr("使用连接页向导创建服务器后，会在这里显示实例、地区、配置与 IP。", "Instances created from the Connect wizard appear here with region, plan and IP.")}
                      </Text>
                    </View>
                  ) : (managedExpanded() ? cloudManaged() : cloudManaged().slice(0, 3)).map((item) => (
                    <View class="rounded-xl border border-border bg-muted" style={{ padding: 14, gap: 10 }}>
                      <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "flex-start", gap: 10 }}>
                        <View style={{ gap: 3, flexShrink: 1 }}>
                          <Text class="text-foreground" style={{ fontSize: textSize(15), fontWeight: "700" }}>
                            {compactMiddle(item.label || item.server, 28)}
                          </Text>
                          <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
                            {tr("服务器", "Server")}：{compactMiddle(item.server, 24)}
                          </Text>
                        </View>
                        <Badge
                          label={`$${item.monthly_usd.toFixed(2)}${tr("/月", "/mo")}`}
                          tone="info"
                        />
                      </View>
                      <View class="rounded-lg border border-border bg-background" style={{ padding: 10, gap: 6 }}>
                        <Row label={tr("地区", "Region")} value={item.region ? item.region.toUpperCase() : "—"} />
                        <Row label={tr("套餐", "Plan")} value={item.plan || "—"} />
                        <Row label={tr("IPv4", "IPv4")} value={item.host || "—"} />
                      </View>
                      <View style={{ gap: 8 }}>
                        {servers().some((server) => server.id === item.server) ? (
                          <PrimaryButton
                            testID={`cloud-open-${item.server}`}
                            label={tr("管理服务器", "Manage server")}
                            onPress={() => {
                              if (selected() !== item.server) selectServer(item.server);
                              switchTab("servers");
                            }}
                            disabled={currentBusy()}
                          />
                        ) : null}
                        {cloudDestroyConfirm() === item.server ? (
                          <ConfirmPanel
                            testID={`cloud-destroy-${item.server}`}
                            cancelTestID={`cloud-destroy-${item.server}-cancel`}
                            title={tr(`确认销毁 ${item.label || item.server}？`, `Destroy ${item.label || item.server}?`)}
                            message={tr("销毁后不可恢复，云端实例与数据将被删除。", "Irreversible: the cloud instance and its data will be deleted.")}
                            confirmLabel={tr("确认销毁（不可恢复）", "Confirm destroy (irreversible)")}
                            onConfirm={() => void destroyCloud(item.server)}
                            onCancel={() => {
                              cloudDestroyConfirm.set("");
                              cloudDestroyTarget.set("");
                              cloudDestroyNotice.set("");
                              cloudDestroyNoticeError.set(false);
                            }}
                            disabled={currentBusy()}
                            busy={busy() === "cloud-destroy" && cloudDestroyTarget() === item.server}
                          />
                        ) : (
                          <PrimaryButton
                            testID={`cloud-destroy-${item.server}`}
                            label={tr("销毁实例", "Destroy instance")}
                            tone="danger"
                            onPress={() => destroyCloud(item.server)}
                            disabled={currentBusy()}
                            busy={busy() === "cloud-destroy" && cloudDestroyTarget() === item.server}
                          />
                        )}
                        <InlineNotice
                          testID={`cloud-destroy-feedback-${item.server}`}
                          text={cloudDestroyTarget() === item.server ? cloudDestroyNotice() : ""}
                          error={cloudDestroyNoticeError()}
                        />
                      </View>
                    </View>
                  ))}
                  {cloudManaged().length > 3 ? (
                    <ListToggle
                      testID="managed-list-toggle"
                      expanded={managedExpanded()}
                      total={cloudManaged().length}
                      onToggle={() => managedExpanded.set(!managedExpanded())}
                    />
                  ) : null}
                </View>

                <DisclosureSection
                  icon={layersIcon}
                  title={tr("选择套餐创建实例", "Create from a plan")}
                  subtitle={tr("套餐、系统与 SSH 公钥自动处理；选择套餐后确认价格即可。", "Plan, OS and SSH key are handled automatically; choose a plan and confirm the price.")}
                  open={byocAdvancedOpen()}
                  onToggle={() => {
                    const next = !byocAdvancedOpen();
                    byocAdvancedOpen.set(next);
                    if (next && cloudPlans().length === 0) void loadCloudPlans();
                  }}
                  testID="byoc-advanced-toggle"
                >
                  {cloudPlans().length === 0 ? (
                    <View style={{ gap: 8 }}>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                        {tr("加载 Vultr 当前可用套餐；无需输入套餐 ID、地区或系统。", "Load available Vultr plans; no need to type plan IDs, regions or OS names.")}
                      </Text>
                      <PrimaryButton testID="cloud-plans-load" label={tr("加载套餐", "Load plans")} onPress={loadCloudPlans} disabled={currentBusy()}  busy={isBusyAction("cloud-plans")} />
                    </View>
                  ) : (
                    <>
                      <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(13) }}>
                          {tr("选择一个套餐", "Choose a plan")}
                        </Text>
                        <PrimaryButton testID="cloud-plans-load" compact label={tr("刷新套餐", "Refresh plans")} onPress={loadCloudPlans} disabled={currentBusy()}  busy={isBusyAction("cloud-plans")} />
                      </View>
                      <View style={{ gap: 8 }}>
                        {(plansExpanded() ? cloudPlans() : cloudPlans().slice(0, 4)).map((plan, index) => (
                          <View
                            testID={`cloud-plan-${plan.id}`}
                            role="button"
                            accessibilityState={{ selected: cloudPending()?.id === plan.id }}
                            android={{ ripple: { color: "rgba(0,0,0,0.12)" } }}
                            onPress={() => selectCloudPlan(plan)}
                            class={cloudPending()?.id === plan.id ? "rounded-xl border border-primary bg-muted" : "rounded-xl border border-border"}
                            style={{ padding: 12, gap: 5 }}
                          >
                            <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                              <View style={{ flexDirection: "row", alignItems: "center", gap: 6, flexShrink: 1, flexWrap: "wrap" }}>
                                <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "600" }}>
                                  {`${plan.vcpu_count} vCPU · ${plan.ram_mb} MB`}
                                </Text>
                                {index === 0 ? <Badge label={tr("推荐", "Recommended")} tone="info" /> : null}
                              </View>
                              <Text class="text-foreground" style={{ fontSize: textSize(15), fontWeight: "700", flexShrink: 0 }}>
                                {`$${plan.monthly_usd.toFixed(2)}${tr("/月", "/mo")}`}
                              </Text>
                            </View>
                            <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                              {tr("硬盘", "Disk")} {plan.disk_gb} GB · {tr("流量", "Transfer")} {plan.bandwidth_gb} GB · ${plan.hourly_usd.toFixed(3)}{tr("/小时", "/hour")}
                            </Text>
                            <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                              {tr("可用地区", "Regions")}：{plan.locations.slice(0, 6).join(", ")}{plan.locations.length > 6 ? "…" : ""}
                            </Text>
                          </View>
                        ))}
                      </View>
                      {cloudPlans().length > 4 ? (
                        <ListToggle
                          testID="plans-list-toggle"
                          expanded={plansExpanded()}
                          total={cloudPlans().length}
                          onToggle={() => plansExpanded.set(!plansExpanded())}
                        />
                      ) : null}
                      {cloudPending() ? (
                        <View class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 8 }}>
                          <Row label={tr("已选套餐", "Selected plan")} value={`${cloudPending()!.vcpu_count} vCPU / ${cloudPending()!.ram_mb} MB / ${cloudPending()!.disk_gb} GB`} />
                          <Row label={tr("地区", "Region")} value={cloudRegion().toUpperCase()} />
                          <Row label={tr("系统", "OS")} value={cloudOs()} />
                          <Row label={tr("自动备份", "Backups")} value={tr("已关闭", "Off")} />
                          <PrimaryButton
                            testID="cloud-create"
                            label={english() ? `Create for $${cloudPending()!.monthly_usd.toFixed(2)}/month` : `确认创建 $${cloudPending()!.monthly_usd.toFixed(2)}/月`}
                            tone="primary"
                            onPress={createCloud}
                            disabled={currentBusy() || !cloudName().trim()}
                    busy={isBusyAction("cloud-create")}
                  />
                          <ProgressCard
                            testID="cloud-create-progress"
                            active={busy() === "cloud-create"}
                            title={busyText(busy())}
                            phase={waitPhase()}
                            elapsed={waitElapsed()}
                          />
                        </View>
                      ) : null}
                    </>
                  )}
                  {cloudNotice() ? (
                    <View
                      testID="cloud-feedback"
                      class={cloudNoticeError() ? "rounded-xl border border-destructive/40 bg-destructive/5" : "rounded-xl border border-border bg-muted"}
                      style={{ padding: 10 }}
                    >
                      <Text class={cloudNoticeError() ? "text-destructive" : "text-foreground"} style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                        {cloudNotice()}
                      </Text>
                    </View>
                  ) : null}
                </DisclosureSection>
              </View>
            ) : null}
          </DisclosureSection>
          <DisclosureSection
            icon={globeIcon}
            title={tr("域名解析服务", "DNS provider")}
            subtitle={
              dnsConfigured()
                ? `${providerLabel(dnsProvider())} · ${tr("已配置", "Configured")} (${dnsZones().map((z) => z.domain).join(", ")})`
                : `${providerLabel(dnsProvider())} · ${tr("未配置 · 自动写入域名 A 记录", "Not configured · sets domain A records")}`
            }
            open={dnsOpen()}
            onToggle={() => {
              if (dnsOpen()) {
                dnsOpen.set(false);
                dnsPending.set(null);
                dnsNotice.set("");
                dnsNoticeError.set(false);
                dnsLogoutConfirm.set("");
              } else {
                dnsOpen.set(true);
              }
            }}
            testID="dns-toggle"
          >
            <Row label={tr("服务商", "Provider")} value={providerLabel(dnsProvider())} />
            <Row label={tr("状态", "Status")} value={dnsConfigured() ? `${tr("已配置", "Configured")} (${dnsZones().map((z) => z.domain).join(", ")})` : tr("未配置", "Not configured")} />
            <InlineNotice testID="dns-account-feedback" text={dnsAccountNotice()} error={dnsAccountNoticeError()} />
            {dnsAccountsEnabled() && dnsAccounts().length > 0 ? (
              <View style={{ gap: 6 }}>
                <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>{tr("当前解析账户", "Current DNS account")}</Text>
                <Select
                  testID="dns-account-select"
                  items={dnsAccounts().map((account) => ({ value: account.id, title: accountOptionTitle(account.label, account.provider) }))}
                  value={dnsAccountId() || null}
                  onChange={(event) => {
                    if (event.value) selectDnsAccount(event.value);
                  }}
                  accessibilityLabel={tr("域名解析账户", "DNS account")}
                  popupClass="rounded-2xl border border-border bg-card p-2"
                  popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                  backdropClass="bg-black/45"
                  listClass="p-2"
                  listStyle={{ gap: 4 }}
                  itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                  itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                  trigger={
                    <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                      <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>{accountOptionTitle(selectedDnsAccountLabel(), dnsProvider())}</Text>
                      <SelectChevron />
                    </View>
                  }
                />
              </View>
            ) : null}
            {dnsConfigured() ? (
              <View style={{ gap: 12 }}>
                {dnsZones().length > 0 ? (
                  <View class="rounded-xl border border-border bg-muted" style={{ padding: 10, gap: 4 }}>
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600" }}>{tr("已授权区域", "Authorized zones")}</Text>
                    <Text class="text-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>{dnsZones().map((zone) => zone.domain).join("、")}</Text>
                  </View>
                ) : null}
                <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(18) }}>
                  {tr("域名绑定、A 记录更新与回退临时域名请在「服务器 → 对应服务器 → 域名与解析」中操作。", "Bind domains, update A records and fall back to a temporary domain under Servers → server → Domain & DNS.")}
                </Text>
                {dnsAccountsEnabled() ? (
                  <PrimaryButton
                    testID="dns-add-toggle"
                    label={dnsAddOpen() ? tr("收起添加账户", "Hide add account") : tr("添加域名解析账户", "Add DNS account")}
                    onPress={() => {
                      dnsAddOpen.set(!dnsAddOpen());
                      dnsTokenFallback.set(false);
                    }}
                    disabled={currentBusy()}
                  />
                ) : null}
                {dnsAddOpen() ? (
                  <View class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 8 }}>
                    <Text class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600" }}>
                      {tr(`添加 ${providerLabel(dnsProvider())} 账户`, `Add ${providerLabel(dnsProvider())} account`)}
                    </Text>
                    {!oauthAvailable() ? (
                      <InlineNotice testID="dns-add-oauth-unavailable" text={oauthUnavailableMessage()} />
                    ) : null}
                    {oauthAvailable() ? (
                      <PrimaryButton
                        testID="dns-oauth-add"
                        label={tr("通过 Cloudflare 登录添加账户", "Sign in to Cloudflare to add an account")}
                        tone="primary"
                        onPress={() => loginCloudflare(true)}
                        disabled={currentBusy()}
                        busy={isBusyAction("wizard-oauth")}
                      />
                    ) : null}
                    <PrimaryButton
                      testID="dns-token-add-toggle"
                      label={dnsTokenFallback() ? tr("收起 API Token", "Hide API Token") : tr("改用 API Token", "Use API Token instead")}
                      onPress={() => dnsTokenFallback.set(!dnsTokenFallback())}
                      disabled={currentBusy()}
                    />
                    {!oauthAvailable() || dnsTokenFallback() ? (
                      <View style={{ gap: 8 }}>
                        <Field
                          testID="dns-token-add"
                          label="CLOUDFLARE API TOKEN"
                          value={dnsToken()}
                          onChange={dnsToken.set}
                          placeholder={tr("仅保存在本机 mode 600", "Stored only on this device, mode 600")}
                          masked
                        />
                        <PrimaryButton
                          testID="dns-auth-add-save"
                          label={tr("保存并添加账户", "Save and add account")}
                          tone="primary"
                          onPress={() => saveDnsConfig(true)}
                          disabled={currentBusy() || !dnsToken().trim()}
                          busy={isBusyAction("dns-auth")}
                        />
                      </View>
                    ) : null}
                  </View>
                ) : null}
                {dnsLogoutConfirm() === dnsLogoutKey() ? (
                  <ConfirmPanel
                    testID="dns-logout"
                    cancelTestID="dns-logout-cancel"
                    title={tr(`确认断开 ${selectedDnsAccountLabel()}？`, `Disconnect ${selectedDnsAccountLabel()}?`)}
                    message={tr("仅移除本机配置，不删除 DNS 记录。", "Removes local settings only; DNS records are unchanged.")}
                    confirmLabel={dnsLogoutButtonLabel()}
                    onConfirm={() => void logoutDns()}
                    onCancel={() => {
                      dnsLogoutConfirm.set("");
                      dnsAccountNotice.set("");
                      dnsAccountNoticeError.set(false);
                    }}
                    disabled={currentBusy()}
                    busy={isBusyAction("dns-logout")}
                  />
                ) : (
                  <PrimaryButton
                    testID="dns-logout"
                    label={dnsLogoutButtonLabel()}
                    tone="danger"
                    onPress={logoutDns}
                    disabled={currentBusy()}
                    busy={isBusyAction("dns-logout")}
                  />
                )}
              </View>
            ) : (
              <View style={{ gap: 10 }}>
                <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                  {tr("连接 Cloudflare 免费 DNS 后自动读取域名，无需输入根域名或 Zone ID。", "Connect Cloudflare free DNS to load zones automatically; no root domain or zone ID needed.")}
                </Text>
                {!oauthAvailable() ? (
                  <InlineNotice testID="dns-oauth-unavailable" text={oauthUnavailableMessage()} />
                ) : null}
                {oauthAvailable() ? (
                  <View style={{ gap: 6 }}>
                    <PrimaryButton
                      testID="dns-oauth-login"
                      label={tr("通过 Cloudflare 登录（免费 DNS）", "Sign in to Cloudflare (free DNS)")}
                      tone="primary"
                      onPress={loginCloudflare}
                      disabled={currentBusy()}
                    busy={isBusyAction("wizard-oauth")}
                  />
                    <PrimaryButton
                      testID="dns-token-toggle"
                      label={dnsTokenFallback() ? tr("收起 API Token", "Hide API Token") : tr("改用 API Token", "Use API Token instead")}
                      onPress={() => dnsTokenFallback.set(!dnsTokenFallback())}
                      disabled={currentBusy()}
                    />
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                      {tr("若登录页无法加载，可先连接 VPN，或改用 API Token。", "If the sign-in page won't load, connect VPN first or use an API Token.")}
                    </Text>
                  </View>
                ) : null}
                {!oauthAvailable() || dnsTokenFallback() ? (
                  <View style={{ gap: 8 }}>
                    <Field
                      testID="dns-token"
                      label={tr("CLOUDFLARE API TOKEN", "CLOUDFLARE API TOKEN")}
                      value={dnsToken()}
                      onChange={dnsToken.set}
                      placeholder={tr("仅保存在本机 mode 600", "Stored only on this device, mode 600")}
                      masked
                    />
                    <PrimaryButton
                      testID="dns-auth-save"
                      label={tr("连接 Cloudflare", "Connect Cloudflare")}
                      tone="primary"
                      onPress={saveDnsConfig}
                      disabled={currentBusy() || !dnsToken().trim()}
                    busy={isBusyAction("dns-auth")}
                  />
                    <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                      {tr("Token 需要 Zone:Read 与 DNS:Edit 权限；保存后会自动列出可用域名。", "Token needs Zone:Read and DNS:Edit; zones load automatically after saving.")}
                    </Text>
                  </View>
                ) : null}
              </View>
            )}
          </DisclosureSection>
          <DisclosureSection
            icon={receiptIcon}
            title={tr("费用与账单", "Billing & usage")}
            subtitle={
              !cloudConfigured()
                ? tr("配置 Vultr API Key 后同步账单", "Add a Vultr API Key to sync billing")
                : billingLoading()
                  ? tr("正在同步账单…", "Syncing billing…")
                  : billingError()
                    ? tr("同步失败 · 点击重试", "Sync failed · tap to retry")
                    : billing()?.account
                      ? `${tr("本期待结算", "Unbilled")} ${formatUsd(billing()!.account!.pending_charges)} · ${tr("账户余额", "Balance")} ${formatUsd(billing()!.account!.balance)}`
                      : tr("实时同步服务商账单", "Live provider billing")
            }
            open={costOpen()}
            onToggle={() => {
              if (costOpen()) {
                costOpen.set(false);
              } else {
                costOpen.set(true);
                void refreshBilling();
              }
            }}
            testID="cost-toggle"
          >
            {!cloudConfigured() ? (
              <View style={{ gap: 8 }}>
                <Text class="text-muted-foreground" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>
                  {tr("使用 Vultr 账户真实计费；保存 API Key 后即可同步。", "Uses live Vultr account billing. Save an API Key to sync.")}
                </Text>
                <PrimaryButton
                  testID="billing-open-cloud"
                  label={tr("配置 Vultr API Key", "Set up Vultr API Key")}
                  tone="primary"
                  onPress={() => {
                    costOpen.set(false);
                    cloudOpen.set(true);
                  }}
                  disabled={currentBusy()}
                />
              </View>
            ) : (
              <>
                <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                  <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
                    {billingSyncedAt()
                      ? `${tr("同步于", "Synced")} ${formatSyncedTime(billingSyncedAt())}`
                      : tr("尚未同步", "Not synced")}
                  </Text>
                  <PrimaryButton
                    testID="billing-refresh"
                    compact
                    busy={billingLoading()}
                    label={billingLoading() ? tr("同步中…", "Syncing…") : tr("同步账单", "Sync billing")}
                    onPress={() => void refreshBilling()}
                    disabled={billingLoading() || currentBusy()}
                  />
                </View>
                {billingError() ? (
                  <Text testID="billing-error" class="text-destructive" style={{ fontSize: textSize(13), lineHeight: textSize(19) }}>{billingError()}</Text>
                ) : null}
                {billingLoading() && !billing() ? (
                  <Text class="text-muted-foreground" style={{ fontSize: textSize(13) }}>{tr("正在同步 Vultr 账单…", "Syncing Vultr billing…")}</Text>
                ) : null}
                {billing()?.account ? (
                  <>
                    <View style={{ flexDirection: adaptiveLayout().compactForm ? "column" : "row", gap: 10 }}>
                      <View testID="billing-metric-pending" class="rounded-xl border border-border bg-muted" style={{ flex: adaptiveLayout().compactForm ? undefined : 1, width: adaptiveLayout().compactForm ? "100%" : undefined, padding: 12, gap: 4 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>{tr("本期待结算", "Unbilled")}</Text>
                        <Text class="text-foreground" style={{ fontSize: textSize(20), fontWeight: "700", lineHeight: textSize(26) }}>
                          {formatUsd(billing()!.account!.pending_charges)}
                        </Text>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(15) }}>
                          {tr("尚未出账的当前用量", "Current usage not yet invoiced")}
                        </Text>
                      </View>
                      <View testID="billing-metric-balance" class="rounded-xl border border-border bg-muted" style={{ flex: adaptiveLayout().compactForm ? undefined : 1, width: adaptiveLayout().compactForm ? "100%" : undefined, padding: 12, gap: 4 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>{tr("账户余额", "Balance")}</Text>
                        <Text class="text-foreground" style={{ fontSize: textSize(20), fontWeight: "700", lineHeight: textSize(26) }}>
                          {formatUsd(billing()!.account!.balance)}
                        </Text>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(15) }}>
                          {tr("Vultr 账户可用余额", "Available Vultr balance")}
                        </Text>
                      </View>
                    </View>

                    <View class="rounded-xl border border-border" style={{ padding: 12, gap: 3 }}>
                      <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>{tr("上次付款", "Last payment")}</Text>
                        <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "700" }}>
                          {billing()!.account!.last_payment_date ? formatUsd(billing()!.account!.last_payment_amount) : "—"}
                        </Text>
                      </View>
                      <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                        {billing()!.account!.last_payment_date
                          ? `${tr("付款日期", "Paid on")}：${billing()!.account!.last_payment_date}`
                          : tr("暂无付款记录", "No payment records yet")}
                      </Text>
                    </View>

                    <Text class="text-muted-foreground" style={{ fontSize: textSize(11), lineHeight: textSize(16) }}>
                      {tr("金额单位为 USD；数据实时来自 Vultr 账户，最终以 Vultr 发票为准。", "Amounts in USD; live from your Vultr account. Final charges follow Vultr invoices.")}
                    </Text>

                    <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                      <Text class="text-foreground" style={{ fontSize: textSize(15), fontWeight: "700" }}>
                        {tr("本期用量明细", "Current usage")}
                      </Text>
                      <Badge label={`${(billing()!.pending ?? []).length}`} tone="muted" />
                    </View>
                    {(billing()!.pending ?? []).length === 0 ? (
                      <View class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 4 }}>
                        <Text class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600" }}>
                          {tr("本期暂无待结算用量", "No usage to bill yet")}
                        </Text>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                          {tr("新建实例的用量可能需要几分钟才会出现在这里。", "New instances may take a few minutes to appear here.")}
                        </Text>
                      </View>
                    ) : (pendingExpanded() ? (billing()!.pending ?? []) : (billing()!.pending ?? []).slice(0, 4)).map((item) => (
                      <View class="rounded-xl border border-border" style={{ padding: 12, gap: 5 }}>
                        <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "flex-start", gap: 8 }}>
                          <Text class="text-foreground" style={{ flex: 1, flexShrink: 1, fontSize: textSize(14), fontWeight: "600", lineHeight: textSize(19) }}>
                            {item.description || item.product || tr("用量项", "Usage")}
                          </Text>
                          <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "700", flexShrink: 0 }}>
                            {formatUsd(item.total)}
                          </Text>
                        </View>
                        <Text testID="billing-pending-detail" class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(18) }}>
                          {billingItemDetail(item) || tr("尚无更多明细", "No extra details")}
                        </Text>
                      </View>
                    ))}
                    {(billing()!.pending ?? []).length > 4 ? (
                      <ListToggle
                        testID="billing-pending-toggle"
                        expanded={pendingExpanded()}
                        total={(billing()!.pending ?? []).length}
                        onToggle={() => pendingExpanded.set(!pendingExpanded())}
                      />
                    ) : null}

                    <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                      <Text class="text-foreground" style={{ fontSize: textSize(15), fontWeight: "700" }}>
                        {tr("历史账单与付款", "Billing history")}
                      </Text>
                      <Badge label={`${(billing()!.history ?? []).length}`} tone="muted" />
                    </View>
                    {(billing()!.history ?? []).length === 0 ? (
                      <View class="rounded-xl border border-border bg-muted" style={{ padding: 12 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: textSize(13) }}>
                          {tr("暂无历史账单与付款记录", "No billing or payment history yet")}
                        </Text>
                      </View>
                    ) : (
                      <View class="rounded-xl border border-border" style={{ overflow: "hidden" }}>
                        {(historyExpanded() ? (billing()!.history ?? []) : (billing()!.history ?? []).slice(0, 4)).map((entry, index) => (
                          <View
                            class={index > 0 ? "border-t border-border" : ""}
                            style={{ padding: 12, gap: 4 }}
                          >
                            <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "flex-start", gap: 8 }}>
                              <Text class="text-foreground" style={{ flex: 1, flexShrink: 1, fontSize: textSize(13), fontWeight: "600", lineHeight: textSize(18) }}>
                                {entry.description || billingTypeLabel(entry.type)}
                              </Text>
                              <Text
                                class={entry.amount.trim().startsWith("-") ? "text-success" : "text-foreground"}
                                style={{ fontSize: textSize(13), fontWeight: "700", flexShrink: 0 }}
                              >
                                {formatUsd(entry.amount)}
                              </Text>
                            </View>
                            <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                              <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                                {entry.date} · {billingTypeLabel(entry.type)}
                              </Text>
                              <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
                                {tr("余额", "Balance")} {formatUsd(entry.balance)}
                              </Text>
                            </View>
                          </View>
                        ))}
                      </View>
                    )}
                    {(billing()!.history ?? []).length > 4 ? (
                      <ListToggle
                        testID="billing-history-toggle"
                        expanded={historyExpanded()}
                        total={(billing()!.history ?? []).length}
                        onToggle={() => historyExpanded.set(!historyExpanded())}
                      />
                    ) : null}
                  </>
                ) : null}
              </>
            )}
          </DisclosureSection>
          </>
          }
          side={
            <>
          <Text class="text-muted-foreground" style={{ fontSize: textSize(12), fontWeight: "600", paddingLeft: 4 }}>
            {tr("本机与安全", "Device & security")}
          </Text>
          <DisclosureSection
            icon={keyIcon}
            title={tr("SSH 密钥", "SSH key")}
            subtitle={
              sshConfigured()
                ? tr("已自动生成 · 仅保存在本机", "Auto-generated · stored only on this device")
                : tr("添加服务器时会自动生成，无需手动配置", "Generated automatically when adding a server; no manual setup needed")
            }
            open={sshOpen()}
            onToggle={() => {
              sshRemoveConfirm.set(false);
              sshOpen.set(!sshOpen());
            }}
            testID="ssh-toggle"
          >
            <Row label={tr("状态", "Status")} value={sshConfigured() ? tr("已配置", "Configured") : tr("未配置", "Not configured")} />
            {sshDetail() ? (
              <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>{localizeMessage(sshDetail())}</Text>
            ) : null}
            <InlineNotice testID="ssh-feedback" text={sshNotice()} error={sshNoticeError()} />
            {!sshConfigured() ? (
              <>
                <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                  {tr("应用使用自动生成的 Ed25519 密钥；添加已有 VPS 时也会自动准备。", "The app uses an auto-generated Ed25519 key, prepared automatically when you add an existing VPS.")}
                </Text>
                <PrimaryButton
                  testID="ssh-generate"
                  label={tr("生成 SSH 密钥", "Generate SSH key")}
                  tone="primary"
                  onPress={generateSshKey}
                  disabled={currentBusy()}
                  busy={isBusyAction("ssh-generate")}
                />
              </>
            ) : null}
            {sshPublicKey() ? (
              <View style={{ gap: 4 }}>
                <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
                  {tr("公钥（添加到 VPS 的 authorized_keys 后即可连接）", "Public key (add to the VPS authorized_keys to connect)")}
                </Text>
                <Text class="text-foreground" style={{ fontSize: textSize(11), fontFamily: "Menlo", userSelect: "text" }}>
                  {sshPublicKey()}
                </Text>
              </View>
            ) : null}
            {sshConfigured() ? (
              sshRemoveConfirm() ? (
                <ConfirmPanel
                  testID="ssh-remove"
                  cancelTestID="ssh-remove-cancel"
                  title={tr("确认移除 SSH 密钥？", "Remove SSH key?")}
                  message={tr("仅删除本机保存的 SSH 私钥，不会修改远端 VPS 的 authorized_keys；移除后可能无法连接已有服务器。", "Deletes the SSH private key from this device only; remote VPS authorized_keys are unchanged. Existing servers may become unreachable.")}
                  confirmLabel={tr("确认移除 SSH 密钥", "Confirm remove SSH key")}
                  onConfirm={() => {
                    sshRemoveConfirm.set(false);
                    void removeSshKey();
                  }}
                  onCancel={() => sshRemoveConfirm.set(false)}
                  disabled={currentBusy()}
                  busy={isBusyAction("ssh-remove")}
                />
              ) : (
                <PrimaryButton
                  testID="ssh-remove"
                  label={tr("移除 SSH 密钥", "Remove SSH key")}
                  tone="danger"
                  onPress={() => {
                    if (!currentBusy()) sshRemoveConfirm.set(true);
                  }}
                  disabled={currentBusy()}
                />
              )
            ) : null}
          </DisclosureSection>
              <Section icon={globeIcon} title={tr("语言", "Language")}>
                <Text class="text-muted-foreground" style={{ fontSize: textSize(12), lineHeight: textSize(17) }}>
                  {tr("选择应用界面显示语言，切换后立即生效并保存在本机。", "Choose the app display language. Changes apply immediately and are saved on this device.")}
                </Text>
                <Select
                  testID="language-select"
                  items={[
                    { value: "zh", title: "简体中文" },
                    { value: "en", title: "English" },
                  ]}
                  value={language()}
                  onChange={(event) => {
                    if (event.value === "zh" || event.value === "en") setLanguage(event.value);
                  }}
                  accessibilityLabel={tr("应用语言", "App language")}
                  popupClass="rounded-2xl border border-border bg-card p-2"
                  popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                  backdropClass="bg-black/45"
                  listClass="p-2"
                  listStyle={{ gap: 4 }}
                  itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                  itemStyle={{ fontSize: textSize(15), lineHeight: textSize(20) }}
                  trigger={
                    <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                      <Text class="text-foreground" style={{ fontSize: textSize(14), fontWeight: "500", flexShrink: 1 }}>
                        {language() === "en" ? "English" : "简体中文"}
                      </Text>
                      <SelectChevron />
                    </View>
                  }
                />
              </Section>
              <Section icon={infoIcon} title={tr("关于 EasyNet", "About EasyNet")}>
                <Row label={tr("模式", "Mode")} value={tr("本地优先 · 无 EasyNet 账号", "Local-first · no EasyNet account")} />
                <Row label={tr("隐私", "Privacy")} value={tr("密钥与配置只保存在本机", "Keys and configs stay on this device")} />
                <Row label={tr("版本", "Version")} value="0.13.6" />
              </Section>
            </>
          }
        />
          ) : null}

            </View>
          </View>
        </Scroll>
        {adaptiveLayout().shell === "floating-tabs" ? <FloatingTabBar /> : null}
      </View>
    </Window>
  );
}

mount(App);
host.post("bridge.ready", { host: hostName() });
refresh();
