import { computed, host, platform, signal } from "nsh";
import { adaptiveLayout } from "./layout";
import { Haptics } from "nsh/mobile";
import type { DeviceInfo, TrafficStatus, VPN, ServerInfo, ServersResult, ProbeResult, Finding, CheckResult, TextResult, SshStatus, SshResult, DeployLog, CloudStatus, CloudAccount, CloudAccountsResult, CloudPlan, CloudPlansResult, CloudManaged, CloudManagedResult, CloudResult, BillingItem, BillingHistoryEntry, BillingData, BackupItem, BackupListResult, DnsAccount, DnsStatus, DnsResult, QrMatrix, SubscriptionLink, SubscriptionLinksResult, ProfileNode, NodeLatency, ImportedProfile, ProfilesResult, ProfileExportResult, ServerVerifyResult } from "./types";
import * as _env from "./env";
const { params, localeTag, english, tr, isAndroid, isAppleMobile, cardRadius, controlRadius, androidCard, compactForm, formRowStyle, formatUsd, formatSyncedTime, formatBillingUnit, formatBillingNumber, billingTypeLabel, billingItemDetail, localizeMessage, errorText, friendlyError, busyText, LONG_BUSY_KEYS, compactMiddle, vpnBadgeLabel, accountOptionTitle, nextAccountLabel, providerLabel, dnsCleanupSuffix } = _env;

export const hostName = signal(String(params.host ?? "unknown"));
export const hostMode = signal(String(params.mode ?? "tun"));
export const servers = signal<ServerInfo[]>([]);
export const selected = signal("");
export const vpn = signal<VPN>({ status: "disconnected" });
export const traffic = signal<TrafficStatus>({});
export const device = signal<DeviceInfo>({});
export const deviceNotice = signal("");
export const deviceNoticeError = signal(false);
export const appSplitSearch = signal("");
export const busy = signal("");
export const log = signal("");
export const probe = signal<ProbeResult | null>(null);
export const serverHealth = signal<Record<string, "checking" | "reachable" | "unreachable">>({});
export const serverHealthDetail = signal<Record<string, string>>({});
export const findings = signal<Finding[]>([]);
export const sourcePath = signal(String(params.source_dir ?? ""));
export const newName = signal("");
export const newHost = signal("");
export const newPort = signal("22");
export const newUser = signal("root");
export const logService = signal("");
export const sshConfigured = signal(false);
export const sshDetail = signal("");
export const sshPublicKey = signal("");
export const connectNotice = signal("");
export const connectNoticeError = signal(false);
export const serverNotice = signal("");
export const serverNoticeError = signal(false);
export const routingNotice = signal("");
export const routingNoticeError = signal(false);
export const routingRuleKind = signal("domain_suffix");
export const routingRuleValue = signal("");
export const routingRuleAction = signal("proxy");
export const routingDnsDraft = signal<string | null>(null);
export const deployNotice = signal("");
export const deployNoticeError = signal(false);
export const backupNotice = signal("");
export const backupNoticeError = signal(false);
export const logsNotice = signal("");
export const logsNoticeError = signal(false);
export const sshNotice = signal("");
export const sshNoticeError = signal(false);
export const cloudConfigured = signal(false);
export const cloudProvider = signal("vultr");
export const cloudAccounts = signal<CloudAccount[]>([]);
export const cloudAccountId = signal("");
export const cloudAccountsEnabled = signal(false);
export const cloudAddOpen = signal(false);
export const dnsProvider = signal("cloudflare");
export const dnsAccounts = signal<DnsAccount[]>([]);
export const dnsAccountId = signal("");
export const dnsAccountsEnabled = signal(false);
export const dnsAddOpen = signal(false);
export const cloudNotice = signal("");
export const cloudNoticeError = signal(false);
export const cloudManagedNotice = signal("");
export const cloudManagedNoticeError = signal(false);
export const cloudDestroyNotice = signal("");
export const cloudDestroyNoticeError = signal(false);
export const cloudDestroyTarget = signal("");
export const cloudAccountNotice = signal("");
export const cloudAccountNoticeError = signal(false);
export const cloudKey = signal("");
export const cloudPlans = signal<CloudPlan[]>([]);
export const cloudManaged = signal<CloudManaged[]>([]);
export const cloudName = signal("byoc");
export const cloudPlan = signal("vc2-1c-0.5gb");
export const cloudRegion = signal("ewr");
export const cloudOs = signal("Debian 13 x64 (trixie)");
export const cloudLabel = signal("EasyNet-BYOC");
export const cloudPublicKey = signal("");
export const cloudPending = signal<CloudPlan | null>(null);
export const cloudDestroyConfirm = signal("");
export const cloudLogoutConfirm = signal("");
export const dnsLogoutConfirm = signal("");
export const dnsConfigured = signal(false);
export const dnsZones = signal<{ domain: string; zone_id: string }[]>([]);
export const dnsDomain = signal("");
export const dnsToken = signal("");
export const dnsHost = signal("");
export const dnsIp = signal("");
export const dnsPending = signal(false);
export const dnsNotice = signal("");
export const dnsNoticeError = signal(false);
export const dnsAccountNotice = signal("");
export const dnsAccountNoticeError = signal(false);
export const dnsTokenFallback = signal(false);
export const dnsManualOpen = signal(false);
export const billing = signal<BillingData | null>(null);
export const billingError = signal("");
export const billingLoading = signal(false);
export const billingSyncedAt = signal(0);
export const backups = signal<BackupItem[]>([]);
export const backupSource = signal("");
export const backupSources = signal<string[]>([]);
export const backupArchive = signal("");
export const trafficReport = signal("");
export const serverTrafficReport = signal("");
export const backupPending = signal(false);
export const backupRestoreNotice = signal("");
export const backupRestoreNoticeError = signal(false);
export const tab = signal<"connect" | "servers" | "settings">("connect");
export const scrollResetTick = signal(0);
export const wizardAdd = signal(false);
export const removeConfirm = signal("");
export const addServerOpen = signal(true);
export const manualAddOpen = signal(false);
export const manualAdvancedOpen = signal(false);
export const sshOpen = signal(false);
export const sshRemoveConfirm = signal(false);
export const dnsFallbackConfirm = signal(false);
export const diagnosticsOpen = signal(false);
export const serverDnsOpen = signal(false);
export const deployOpen = signal(false);
export const routingOpen = signal(false);
export const removeOpen = signal(false);
export const maintenance = signal("");
export const upgradeTag = signal("");
export const upgradeDigest = signal("");
export const diagnosticsNotice = signal("");
export const diagnosticsNoticeError = signal(false);
export const logsOpen = signal(false);
export const backupsOpen = signal(false);
export const subscriptionLinksOpen = signal(false);
export const subscriptionLinks = signal<SubscriptionLink[]>([]);
export const subscriptionQr = signal("");
export const subscriptionNotice = signal("");
export const subscriptionNoticeError = signal(false);
export const subscriptionCopied = signal("");
export const importedProfiles = signal<ImportedProfile[]>([]);
export const profileLatencies = signal<Record<string, NodeLatency[]>>({});
export const profileUrl = signal("");
export const profilesNotice = signal("");
export const profilesNoticeError = signal(false);
export const profileNoticeTarget = signal("");
export const profileExport = signal<SubscriptionLink | null>(null);
export const profileExportId = signal("");
export const profileExportCopied = signal("");
export const profileDeleteConfirm = signal("");
export const LOG_MIN_FONT_SIZE = 5;
export const LOG_MAX_FONT_SIZE = 22;
export const logFontSize = signal(10);
export const logManualSize = signal(false);
export const cloudOpen = signal(false);
export const dnsOpen = signal(false);
export const costOpen = signal(false);
export const byocAdvancedOpen = signal(false);
export const serversExpanded = signal(false);
export const plansExpanded = signal(false);
export const pendingExpanded = signal(false);
export const historyExpanded = signal(false);
export const backupsExpanded = signal(false);
export const managedExpanded = signal(false);
export const wizardStep = signal<"idle" | "created" | "deployed" | "done">("idle");
export const wizardPlan = signal<CloudPlan | null>(null);
export const wizardRegion = signal("");
export const wizardServerId = signal("");
export const wizardHost = signal("");
export const wizardDomain = signal("");
export const wizardZone = signal("");
export const wizardDnsToken = signal("");
export const wizardOwnDomain = signal(false);
export const wizardCustomDomain = signal(false);
export const wizardRebuildConfirm = signal(false);
export const wizardTokenFallback = signal(false);
export const oauthAvailable = signal(String(params.cloudflare_oauth ?? "") === "1");
export const oauthUnavailableReason = signal(String(params.cloudflare_oauth_reason ?? ""));
export const qrCameraAvailable = signal(String(params.qr_camera ?? "1") !== "0");

export function oauthUnavailableMessage(): string {
  const reason = oauthUnavailableReason();
  if (reason === "android_webview_legacy") {
    return tr(
      "当前设备的系统 WebView 版本过旧（低于 Chrome 111），无法完成 Cloudflare 登录验证。请改用 Cloudflare API Token 配置 DNS。",
      "This device's system WebView is too old (older than Chrome 111) to complete Cloudflare sign-in verification. Use a Cloudflare API Token for DNS instead.",
    );
  }
  if (reason === "ios_webkit_legacy") {
    return tr(
      "当前系统的 WebKit 内核版本过旧（iOS 低于 16.4），无法完成 Cloudflare 登录验证。请改用 Cloudflare API Token 配置 DNS。",
      "This system's WebKit engine is too old (iOS below 16.4) to complete Cloudflare sign-in verification. Use a Cloudflare API Token for DNS instead.",
    );
  }
  return tr(
    "当前设备暂不支持 Cloudflare 登录授权。请改用 Cloudflare API Token 配置 DNS。",
    "Cloudflare sign-in is not supported on this device. Use a Cloudflare API Token for DNS instead.",
  );
}
export const progressStart = signal(0);
export const progressNow = signal(0);
export const LOG_SERVICE_OPTIONS = computed(() => [
  ["", tr("部署日志", "Deploy log")],
  ["xray", "Xray"],
  ["hysteria2", "Hysteria2"],
  ["shadowsocks", "Shadowsocks"],
  ["wireguard", "AmneziaWG"],
  ["nginx", "Nginx"],
  ["fail2ban", "fail2ban"],
] as const);
export const tabOrder = ["connect", "servers", "settings"] as const;
export type TabId = (typeof tabOrder)[number];
export function clearContextStatus() {
  maintenance.set("");
  upgradeTag.set("");
  upgradeDigest.set("");
  connectNotice.set("");
  connectNoticeError.set(false);
  serverNotice.set("");
  serverNoticeError.set(false);
  routingNotice.set("");
  routingNoticeError.set(false);
  routingRuleKind.set("domain_suffix");
  routingRuleValue.set("");
  routingRuleAction.set("proxy");
  routingDnsDraft.set(null);
  routingOpen.set(false);
  deployNotice.set("");
  deployNoticeError.set(false);
  backupNotice.set("");
  backupNoticeError.set(false);
  logsNotice.set("");
  logsNoticeError.set(false);
  subscriptionNotice.set("");
  subscriptionNoticeError.set(false);
  subscriptionCopied.set("");
  subscriptionQr.set("");
  subscriptionLinksOpen.set(false);
  profilesNotice.set("");
  profilesNoticeError.set(false);
  profileNoticeTarget.set("");
  profileExport.set(null);
  profileExportId.set("");
  profileExportCopied.set("");
  profileDeleteConfirm.set("");
  diagnosticsNotice.set("");
  diagnosticsNoticeError.set(false);
  sshNotice.set("");
  sshNoticeError.set(false);
  cloudNotice.set("");
  cloudNoticeError.set(false);
  cloudManagedNotice.set("");
  cloudManagedNoticeError.set(false);
  cloudDestroyNotice.set("");
  cloudDestroyNoticeError.set(false);
  cloudDestroyTarget.set("");
  cloudAccountNotice.set("");
  cloudAccountNoticeError.set(false);
  dnsNotice.set("");
  dnsNoticeError.set(false);
  dnsAccountNotice.set("");
  dnsAccountNoticeError.set(false);
  serverDnsOpen.set(false);
  sshRemoveConfirm.set(false);
  dnsFallbackConfirm.set(false);
}

export function switchTab(next: TabId) {
  if (tab() === next) return;
  Haptics.selection();
  clearContextStatus();
  tab.set(next);
  scrollResetTick.set(scrollResetTick() + 1);
}
let progressTimer: number | undefined;

export function startProgressTimer() {
  stopProgressTimer();
  progressStart.set(Date.now());
  progressNow.set(Date.now());
  progressTimer = setInterval(() => progressNow.set(Date.now()), 1000);
}

export function stopProgressTimer() {
  if (progressTimer !== undefined) {
    clearInterval(progressTimer);
    progressTimer = undefined;
  }
  progressStart.set(0);
  progressNow.set(0);
}
export function resetWizardState(serverId = selected()) {
  const server = servers().find((item) => item.id === serverId);
  wizardAdd.set(false);
  wizardStep.set("idle");
  wizardServerId.set(serverId);
  wizardHost.set(server?.host ?? "");
  wizardDomain.set(server?.domain ?? "");
  wizardZone.set("");
  wizardDnsToken.set("");
  wizardOwnDomain.set(false);
  wizardCustomDomain.set(false);
  wizardRebuildConfirm.set(false);
  wizardTokenFallback.set(false);
  connectNotice.set("");
  connectNoticeError.set(false);
}

export function applyServers(result: ServersResult) {
  const previous = servers();
  const previousSelected = selected();
  const list = result.servers ?? [];
  const health = { ...serverHealth() };
  const detail = { ...serverHealthDetail() };
  for (const id of [...Object.keys(health), ...Object.keys(detail)]) {
    const before = previous.find((server) => server.id === id);
    const current = list.find((server) => server.id === id);
    if (!current || !before || before.host !== current.host || before.port !== current.port) {
      delete health[id];
      delete detail[id];
    }
  }
  serverHealth.set(health);
  serverHealthDetail.set(detail);
  servers.set(list);
  if (result.vpn) vpn.set(result.vpn);
  if (result.mode) hostMode.set(result.mode);
  if (!list.some((server) => server.id === selected())) {
    selected.set(list.length > 0 ? list[0].id : "");
  }
  const nextSelected = selected();
  if (nextSelected !== previousSelected || !list.some((server) => server.id === wizardServerId())) {
    resetWizardState(nextSelected);
  }
}

export const LOG_MAX_CHARS = 160000;
export const LOG_FLUSH_DELAY_MS = 50;
export let pendingDeployLog = "";
export let pendingDeployLogTimer: number | undefined;

export function boundLog(text: string): string {
  if (text.length <= LOG_MAX_CHARS) return text;
  const cutoff = text.length - LOG_MAX_CHARS;
  const newline = text.indexOf("\n", cutoff);
  return text.slice(newline >= 0 && newline - cutoff < 4096 ? newline + 1 : cutoff);
}

export function appendLog(text: string) {
  if (!text) return;
  log.set(boundLog(log() + text));
}

export function queueDeployLog(text: string) {
  if (!text) return;
  if (typeof setTimeout !== "function") {
    appendLog(text);
    return;
  }
  pendingDeployLog = boundLog(pendingDeployLog + text);
  if (pendingDeployLogTimer !== undefined) return;
  pendingDeployLogTimer = setTimeout(() => {
    const chunk = pendingDeployLog;
    pendingDeployLog = "";
    pendingDeployLogTimer = undefined;
    appendLog(chunk);
  }, LOG_FLUSH_DELAY_MS);
}

export let deployLogStreamed = false;
export function resetDeployLogStream() {
  deployLogStreamed = false;
}
export function deployLogWasStreamed(): boolean {
  return deployLogStreamed;
}

export function flushDeployLog() {
  if (pendingDeployLogTimer !== undefined) {
    clearTimeout(pendingDeployLogTimer);
    pendingDeployLogTimer = undefined;
  }
  if (pendingDeployLog) {
    const chunk = pendingDeployLog;
    pendingDeployLog = "";
    appendLog(chunk);
  }
}

function vpnFailureNotice(detailRaw: string): string {
  const detail = detailRaw.trim();
  if (/VPN permission denied|consent denied/i.test(detail)) {
    return tr(
      "未允许 VPN 权限；请重试并在系统弹窗中允许 VPN 配置。",
      "VPN permission was not granted. Retry and allow VPN configuration in the system prompt.",
    );
  }
  if (detail) return tr(`VPN 连接失败：${detail}`, `VPN connection failed: ${detail}`);
  return tr("VPN 连接失败，请检查 VPN 权限或网络后重试。", "VPN connection failed. Check VPN permission or network and try again.");
}

host.on<VPN>("vpn.status", (payload) => {
  const previous = vpn().status;
  vpn.set(payload);
  const profileTarget = profileNoticeTarget();
  const profileMatches = Boolean(profileTarget && (payload.server ?? profileTarget) === profileTarget);
  let notice = "";
  let isError = false;
  let changed = true;
  if (payload.status === "connected" && previous !== "connected") {
    const id = payload.server ?? selected() ?? wizardServerId();
    notice = id
      ? (english()
          ? `Connected to ${id} (${payload.mode ?? hostMode()})`
          : `已连接到 ${id}（${payload.mode ?? hostMode()}）`)
      : tr("已连接，网络已就绪", "Connected. Your network is ready.");
    isError = false;
    if (wizardStep() === "deployed") wizardStep.set("done");
  } else if (payload.status === "error" && previous !== "error") {
    notice = vpnFailureNotice(payload.detail ?? "");
    isError = true;
  } else if (payload.status === "authorizing" && previous !== "authorizing") {
    notice = tr("等待系统 VPN 授权…", "Waiting for system VPN permission…");
    isError = false;
  } else if (payload.status === "disconnected" && (previous === "connected" || previous === "disconnecting")) {
    notice = tr("已断开连接", "Disconnected");
    isError = false;
  } else {
    changed = false;
  }
  if (!changed) return;
  connectNotice.set(notice);
  connectNoticeError.set(isError);
  if (profileMatches) {
    profilesNotice.set(notice);
    profilesNoticeError.set(isError);
  }
});

host.on<DeployLog>("deploy.log", (payload) => {
  if (payload.text) {
    deployLogStreamed = true;
    queueDeployLog(payload.text);
  }
});

export async function refreshSsh() {
  try {
    const status = await host.call<SshStatus>("ssh.status", null, { timeout: 15000 });
    sshConfigured.set(Boolean(status.configured));
    sshDetail.set(status.detail ?? "");
  } catch (error) {
    sshConfigured.set(false);
    sshDetail.set(errorText(error));
  }
}

export async function refreshCloud(preferAccount?: string, verifyManaged = false): Promise<CloudManagedResult | undefined> {
  try {
    let accounts: CloudAccount[] = [];
    let supported = false;
    try {
      const listed = await host.call<CloudAccountsResult>("cloud.accounts", null, { timeout: 15000 });
      accounts = listed.accounts ?? [];
      supported = true;
    } catch {
      const status = await host.call<CloudStatus>("cloud.status", { provider: "vultr" }, { timeout: 15000 });
      cloudProvider.set(status.provider ?? "vultr");
      cloudConfigured.set(Boolean(status.configured));
      cloudAccountsEnabled.set(false);
      cloudAccounts.set(status.configured ? [{ id: "vultr", provider: status.provider ?? "vultr", label: "Vultr", configured: true }] : []);
      cloudAccountId.set(status.configured ? "vultr" : "");
      if (status.configured) {
        const managed = await host.call<CloudManagedResult>(
          "cloud.managed",
          verifyManaged ? { verify: true } : null,
          { timeout: verifyManaged ? 30000 : 15000 },
        );
        cloudManaged.set(managed.instances ?? []);
        return managed;
      }
      cloudManaged.set([]);
      return undefined;
    }
    cloudAccountsEnabled.set(true);
    cloudAccounts.set(accounts);
    let selected = preferAccount || cloudAccountId();
    if (!accounts.some((account) => account.id === selected)) selected = accounts[0]?.id ?? "";
    cloudAccountId.set(selected);
    if (!selected) {
      cloudProvider.set("vultr");
      cloudConfigured.set(false);
      cloudManaged.set([]);
      return undefined;
    }
    const account = accounts.find((item) => item.id === selected);
    cloudProvider.set(account?.provider ?? "vultr");
    cloudConfigured.set(true);
    const managed = await host.call<CloudManagedResult>(
      "cloud.managed",
      verifyManaged ? { account: selected, verify: true } : { account: selected },
      { timeout: verifyManaged ? 30000 : 15000 },
    );
    cloudManaged.set(managed.instances ?? []);
    return managed;
  } catch {
    cloudConfigured.set(false);
    cloudManaged.set([]);
    return undefined;
  }
}

export async function refreshDns(preferAccount?: string) {
  try {
    const status = await host.call<DnsStatus>("dns.status", null, { timeout: 15000 });
    const supported = Array.isArray(status.accounts);
    let accounts: DnsAccount[] = supported ? (status.accounts ?? []) : [];
    if (!supported) {
      accounts = status.configured
        ? [{ id: "cloudflare", provider: status.provider ?? "cloudflare", label: "Cloudflare", configured: true, oauth: status.oauth, zones: status.zones ?? [] }]
        : [];
    }
    dnsAccountsEnabled.set(supported);
    dnsAccounts.set(accounts);
    const serverBinding = servers().find((server) => server.id === selected())?.dns_account ?? "";
    let selectedAccount = preferAccount || dnsAccountId() || serverBinding;
    if (!accounts.some((account) => account.id === selectedAccount)) {
      selectedAccount = status.account && accounts.some((account) => account.id === status.account) ? status.account! : (accounts[0]?.id ?? "");
    }
    dnsAccountId.set(selectedAccount);
    const account = accounts.find((item) => item.id === selectedAccount);
    if (account) {
      dnsProvider.set(account.provider);
      dnsConfigured.set(true);
      dnsZones.set(account.zones ?? []);
    } else {
      dnsProvider.set(status.provider ?? "cloudflare");
      dnsConfigured.set(false);
      dnsZones.set([]);
    }
    const zones = account ? (account.zones ?? []) : [];
    if (account && zones.length > 0) {
      if (!wizardZone().trim()) wizardZone.set(zones[0].domain);
      if (!zones.some((zone) => zone.domain === dnsDomain().trim())) dnsDomain.set(zones[0].domain);
      const server = servers().find((item) => item.id === selected()) ?? servers()[0];
      const host = server?.host?.trim() ?? "";
      const ipv4 = /^\d+\.\d+\.\d+\.\d+$/.test(host) ? host : "";
      if (!dnsIp().trim() && ipv4) dnsIp.set(ipv4);
      if (!dnsHost().trim()) {
        if (server?.domain) dnsHost.set(server.domain);
        else if (ipv4) dnsHost.set(`${ipv4.replace(/\./g, "-")}.sslip.io`);
        else dnsHost.set(`edge.${zones[0].domain}`);
      }
    }
  } catch {
    dnsConfigured.set(false);
    dnsZones.set([]);
    dnsAccounts.set([]);
  }
}

export async function refreshBilling() {
  if (!cloudConfigured()) {
    billing.set(null);
    billingError.set("");
    return;
  }
  billingLoading.set(true);
  billingError.set("");
  try {
    const result = await host.call<BillingData>(
      "billing.fetch",
      { provider: cloudProvider(), ...(cloudAccountsEnabled() && cloudAccountId() ? { account: cloudAccountId() } : {}) },
      { timeout: 30000 },
    );
    billing.set(result);
    billingSyncedAt.set(result.synced_unix ?? Math.floor(Date.now() / 1000));
  } catch (err) {
    billingError.set(friendlyError(err));
  } finally {
    billingLoading.set(false);
  }
}

let backupRequest = 0;
export async function refreshBackups(serverId = "", preferred = "") {
  const id = serverId || selected();
  const target = selected();
  const request = ++backupRequest;
  backupPending.set(false);
  backupSource.set(id);
  backups.set([]);
  backupArchive.set("");
  if (!id) return;
  try {
    const result = await host.call<BackupListResult>("backup.list", { id }, { timeout: 15000 });
    if (request !== backupRequest || selected() !== target) return;
    const rows = [...(result.backups ?? [])].sort((a, b) => b.created_unix - a.created_unix);
    backupSources.set([...new Set([target, id, ...(result.sources ?? [])])].filter(Boolean));
    backups.set(rows);
    backupArchive.set(rows.find(row => row.archive === preferred)?.archive ?? rows[0]?.archive ?? "");
  } catch (error) {
    if (request !== backupRequest) return;
    backupNoticeError.set(true);
    backupNotice.set(errorText(error));
  }
}

export async function refreshProfiles() {
  try {
    const result = await host.call<ProfilesResult>("profiles.list", null, { timeout: 15000 });
    importedProfiles.set(result.profiles ?? []);
  } catch {
    importedProfiles.set([]);
  }
}

export async function verifyServerHealth(id: string) {
  if (!id || !servers().some((server) => server.id === id)) return;
  serverHealth.set({ ...serverHealth(), [id]: "checking" });
  try {
    const result = await host.call<ServerVerifyResult>("server.verify", { id }, { timeout: 10000 });
    if (!servers().some((server) => server.id === id)) return;
    if (result.reachable === false) throw new Error(tr("服务器当前不可达", "Server is unreachable"));
    serverHealth.set({ ...serverHealth(), [id]: "reachable" });
    serverHealthDetail.set({ ...serverHealthDetail(), [id]: "" });
  } catch (error) {
    if (!servers().some((server) => server.id === id)) return;
    serverHealth.set({ ...serverHealth(), [id]: "unreachable" });
    serverHealthDetail.set({ ...serverHealthDetail(), [id]: friendlyError(error) });
  }
}

export function serverHealthLabel(id: string, profileFetched: boolean): string {
  const health = serverHealth()[id] ?? "unknown";
  if (health === "checking") return tr("检查中", "Checking");
  if (health === "unreachable") return tr("无法连接", "Unreachable");
  if (health === "reachable") return profileFetched ? tr("已就绪", "Ready") : tr("在线", "Online");
  return profileFetched ? tr("已缓存配置", "Cached profile") : tr("待配置", "Needs setup");
}

export function serverHealthTone(id: string, profileFetched: boolean): "success" | "info" | "danger" | "muted" {
  const health = serverHealth()[id] ?? "unknown";
  if (health === "checking") return "info";
  if (health === "unreachable") return "danger";
  if (health === "reachable" && profileFetched) return "success";
  return "muted";
}

export async function refreshDevice() {
  try {
    const result = await host.call<DeviceInfo>("vpn.device", null, { timeout: 15000 });
    device.set(result ?? {});
  } catch {
    device.set({});
  }
}

export async function refresh() {
  try {
    const result = await host.call<ServersResult>("servers.list", null, { timeout: 15000 });
    applyServers(result);
    await Promise.all([refreshSsh(), refreshCloud(), refreshDns(), refreshProfiles(), refreshDevice()]);
    for (const server of result.servers ?? []) {
      if (server.profile_fetched) void verifyServerHealth(server.id);
    }
  } catch (err) {
    connectNotice.set(friendlyError(err));
    connectNoticeError.set(true);
  }
}

export function actionErrorNotice(label: string, text: string) {
  if (["dns-prepare", "dns-set", "dns-fallback-temp"].includes(label)) {
    dnsNotice.set(text); dnsNoticeError.set(true);
  } else if (label === "dns-auth" || label === "dns-logout") {
    dnsAccountNotice.set(text); dnsAccountNoticeError.set(true);
  } else if (label === "cloud-plans" || label === "cloud-create") {
    cloudNotice.set(text); cloudNoticeError.set(true);
  } else if (label === "cloud-managed" || label === "cloud-logout") {
    cloudManagedNotice.set(text); cloudManagedNoticeError.set(true);
  } else if (label === "cloud-destroy") {
    cloudDestroyNotice.set(text); cloudDestroyNoticeError.set(true);
  } else if (label.startsWith("cloud-")) {
    cloudAccountNotice.set(text); cloudAccountNoticeError.set(true);
  } else if (label.startsWith("backup-")) {
    backupNotice.set(text); backupNoticeError.set(true);
  } else if (label.startsWith("routing-")) {
    routingNotice.set(text); routingNoticeError.set(true);
  } else if (label === "deploy") {
    deployNotice.set(text); deployNoticeError.set(true);
  } else if (label.startsWith("ssh-")) {
    sshNotice.set(text); sshNoticeError.set(true);
  } else if (["probe", "trust", "check", "fetch", "status"].includes(label)) {
    diagnosticsNotice.set(text); diagnosticsNoticeError.set(true);
  } else if (label === "logs") {
    logsNotice.set(text); logsNoticeError.set(true);
  } else if (label === "add" || label === "remove") {
    serverNotice.set(text); serverNoticeError.set(true);
  } else {
    connectNotice.set(text); connectNoticeError.set(true);
  }
}

export async function run(label: string, action: () => Promise<void>, onError?: (message: string) => void) {
  busy.set(label);
  if (label !== "dns-prepare" && label !== "dns-set" && label !== "dns-fallback-temp") {
    dnsNotice.set("");
    dnsNoticeError.set(false);
  }
  if (LONG_BUSY_KEYS.has(label)) startProgressTimer();
  try {
    await action();
  } catch (err) {
    const text = friendlyError(err);
    if (onError) onError(text);
    else actionErrorNotice(label, text);
  } finally {
    busy.set("");
    stopProgressTimer();
  }
}

export const selectedServer = () => {
  const id = selected();
  const list = servers();
  for (const server of list) {
    if (server.id === id) return server;
  }
  return undefined;
};
export const current = computed(() => selectedServer());
export const probeValue = computed(() => probe());
export const connected = computed(() => vpn().status === "connected");
export const vpnConnecting = computed(() => vpn().status === "connecting" || vpn().status === "authorizing");
export const vpnTransitioning = computed(() => vpn().status === "connecting" || vpn().status === "authorizing" || vpn().status === "disconnecting");
export const activeVpnServer = computed(() => {
  const status = vpn().status;
  if (status === "connected" || status === "connecting" || status === "authorizing" || status === "disconnecting") {
    return vpn().server ?? "";
  }
  return "";
});
export function serverConnectionState(id: string): "connected" | "connecting" | "disconnecting" | "disconnected" {
  const status = vpn().status;
  if (!id || (vpn().server ?? "") !== id) return "disconnected";
  if (status === "connected") return "connected";
  if (status === "connecting" || status === "authorizing") return "connecting";
  if (status === "disconnecting") return "disconnecting";
  return "disconnected";
}
export function otherConnectedServer(id: string): string {
  const active = activeVpnServer();
  return active && active !== id ? active : "";
}
export const currentBusy = computed(() => busy() !== "");
export function isBusyAction(key: string): boolean {
  return busy() === key;
}
export const waitElapsed = computed(() => {
  const start = progressStart();
  if (!start) return 0;
  return Math.max(0, Math.floor((progressNow() - start) / 1000));
});
export const waitPhase = computed(() => {
  const key = busy();
  const elapsed = waitElapsed();
  if (key === "wizard-create" || key === "cloud-create") {
    if (elapsed < 5) return tr("正在向 Vultr 提交创建请求…", "Submitting create request to Vultr…");
    if (elapsed < 18) return tr("Vultr 正在分配服务器并启动系统…", "Vultr is allocating your server and booting it…");
    return tr("正在等待系统启动并完成 SSH 主机信任（通常 1–3 分钟）…", "Waiting for the system to boot and trust the SSH host key (usually 1–3 minutes)…");
  }
  if (key === "wizard-deploy" || key === "deploy" || key === "wizard-temp" || key === "dns-set" || key === "dns-fallback-temp") {
    if (elapsed < 5) return tr("正在检查服务器连接并准备部署…", "Checking the server connection and preparing deployment…");
    if (elapsed < 25) return tr("正在上传部署脚本并安装服务…", "Uploading deployment scripts and installing services…");
    return tr("正在启动服务并拉取客户端配置（通常 1–3 分钟）…", "Starting services and fetching the client config (usually 1–3 minutes)…");
  }
  if (key === "wizard-dns") {
    if (elapsed < 2) return tr("正在保存 Cloudflare 配置并添加 A 记录…", "Saving Cloudflare settings and adding the A record…");
    if (elapsed < 5) return tr("DNS 已提交，等待解析生效…", "DNS submitted. Waiting for propagation…");
    if (elapsed < 25) return tr("正在上传部署脚本并安装服务…", "Uploading deployment scripts and installing services…");
    return tr("正在启动服务、拉取客户端配置并连接…", "Starting services, fetching the client config, and connecting…");
  }
  return "";
});
export const vpnStatusText = computed(() => {
  const status = vpn().status;
  if (status === "connected") return tr("已连接", "Connected");
  if (status === "authorizing") return tr("等待授权", "Authorization required");
  if (status === "connecting") return tr("正在连接", "Connecting");
  if (status === "disconnected") return tr("未连接", "Not connected");
  return status;
});
export const simpleResumable = computed(() => {
  if (wizardStep() !== "idle" && wizardStep() !== "created") return undefined;
  const list = servers();
  const byId =
    list.find((server) => server.id === wizardServerId() && !server.profile_fetched) ??
    list.find((server) => server.id === selected() && !server.profile_fetched);
  if (byId) return byId;
  return list.length === 1 && !list[0].profile_fetched ? list[0] : undefined;
});
export const simpleReadyServer = computed(() => {
  const server =
    servers().find((item) => item.id === selected()) ??
    (servers().length === 1 ? servers()[0] : undefined);
  return server && server.profile_fetched ? server : undefined;
});
export const selectedServerHealth = computed(() => serverHealth()[selected()] ?? "unknown");
export const readyServerHealth = computed(() => {
  const server = simpleReadyServer();
  return server ? (serverHealth()[server.id] ?? "unknown") : "unknown";
});
export const readyServerHealthDetail = computed(() => {
  const server = simpleReadyServer();
  return server ? (serverHealthDetail()[server.id] ?? "") : "";
});
export const selectedConnection = computed(() => serverConnectionState(selected()));
export const selectedOtherServer = computed(() => otherConnectedServer(selected()));
export const readyConnection = computed(() => {
  const server = simpleReadyServer();
  return server ? serverConnectionState(server.id) : "disconnected";
});
export const readyOtherServer = computed(() => {
  const server = simpleReadyServer();
  return server ? otherConnectedServer(server.id) : activeVpnServer();
});
export const tempDomainPreview = computed(() => {
  const host = wizardHost().trim() || simpleResumable()?.host?.trim() || "";
  return host ? `${host.replace(/\./g, "-")}.sslip.io` : "";
});
export const wizardManagedName = computed(() => {
  const id = wizardServerId() || simpleResumable()?.id || "";
  return id && cloudManaged().some((item) => item.server === id) ? id : "";
});
export function normalizeWizardDomain(value: string): string {
  return value.trim().toLowerCase().replace(/^\.+|\.+$/g, "");
}

export function deriveWizardSubdomain(domain: string, zone: string): string {
  const cleanDomain = normalizeWizardDomain(domain);
  const cleanZone = normalizeWizardDomain(zone);
  if (!cleanZone) return cleanDomain;
  if (!cleanDomain || cleanDomain === cleanZone) return "";
  return cleanDomain.endsWith(`.${cleanZone}`)
    ? cleanDomain.slice(0, -(cleanZone.length + 1))
    : cleanDomain;
}

export function normalizeWizardSubdomain(value: string, zone: string): string {
  let cleaned = value.trim().toLowerCase().replace(/^\.+|\.+$/g, "");
  const cleanZone = normalizeWizardDomain(zone);
  if (cleanZone && cleaned.endsWith(`.${cleanZone}`)) {
    cleaned = cleaned.slice(0, -(cleanZone.length + 1));
  }
  if (cleanZone && cleaned === cleanZone) return "";
  return cleaned;
}

export function validWizardSubdomain(value: string): boolean {
  if (!value || value.length > 253) return false;
  return value.split(".").every(
    (label) => label.length >= 1 && label.length <= 63 && /^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$/.test(label),
  );
}

export const wizardSubdomain = computed(() => deriveWizardSubdomain(wizardDomain(), wizardZone()));
export const wizardSubdomainError = computed(() => {
  const zone = normalizeWizardDomain(wizardZone());
  if (!zone) return "";
  const subdomain = wizardSubdomain();
  if (!subdomain) return tr("请输入子域名，例如 edge", "Enter a subdomain, e.g. edge");
  if (!validWizardSubdomain(subdomain)) {
    return tr(
      "子域名格式不正确：仅支持小写字母、数字、连字符和点，例如 edge 或 my.edge",
      "Invalid subdomain: use lowercase letters, digits, hyphens and dots, e.g. edge or my.edge",
    );
  }
  return "";
});

export const wizardDnsReady = computed(() => {
  if (dnsConfigured()) return true;
  if (oauthAvailable() && !wizardTokenFallback()) return false;
  return wizardDnsToken().trim() !== "";
});

export function connectionProgressMessage(payload: VPN, fallbackId = ""): string {
  const id = payload.server ?? fallbackId;
  if (payload.status === "connected") {
    return id
      ? (english()
          ? `Connected to ${id} (${payload.mode ?? hostMode()})`
          : `已连接到 ${id}（${payload.mode ?? hostMode()}）`)
      : tr("已连接，网络已就绪", "Connected. Your network is ready.");
  }
  if (payload.status === "error") return vpnFailureNotice(payload.detail ?? "");
  if (payload.status === "authorizing") return tr("等待系统 VPN 授权…", "Waiting for system VPN permission…");
  if (payload.status === "disconnecting") return tr("正在断开 VPN…", "Disconnecting VPN…");
  return tr("正在启动 VPN 隧道…", "Starting the VPN tunnel…");
}

export function applyConnectSnapshot(payload: VPN) {
  if (payload.status === "error" || payload.status === "connected") {
    vpn.set(payload);
    return;
  }
  if (vpn().status === "disconnected") vpn.set(payload);
}

export function selectServer(id: string) {
  if (currentBusy() || selected() === id) return;
  selected.set(id);
  trafficReport.set("");
  resetWizardState(id);
  probe.set(null);
  findings.set([]);
  diagnosticsNotice.set("");
  diagnosticsNoticeError.set(false);
  diagnosticsOpen.set(false);
  removeConfirm.set("");
  logsOpen.set(false);
  backupsOpen.set(false);
  subscriptionLinksOpen.set(false);
  subscriptionLinks.set([]);
  subscriptionQr.set("");
  subscriptionNotice.set("");
  subscriptionNoticeError.set(false);
  subscriptionCopied.set("");
  profileExportCopied.set("");
  log.set("");
  serverDnsOpen.set(false);
  deployOpen.set(false);
  removeOpen.set(false);
  dnsFallbackConfirm.set(false);
  dnsPending.set(null);
  dnsNotice.set("");
  dnsNoticeError.set(false);
  const next = servers().find((server) => server.id === id);
  if (next) {
    if (/^\d+\.\d+\.\d+\.\d+$/.test(next.host)) dnsIp.set(next.host);
    const zone = dnsDomain().trim().toLowerCase();
    if (zone && next.domain) {
      const lower = next.domain.toLowerCase();
      if (lower === zone || lower.endsWith(`.${zone}`)) dnsHost.set(next.domain);
    }
    if (
      dnsAccountsEnabled()
      && next.dns_account
      && next.dns_account !== dnsAccountId()
      && dnsAccounts().some((account) => account.id === next.dns_account)
    ) {
      void refreshDns(next.dns_account);
    }
  }
  deployNotice.set("");
  deployNoticeError.set(false);
  logsNotice.set("");
  logsNoticeError.set(false);
  backupNotice.set("");
  backupNoticeError.set(false);
  backupRestoreNotice.set("");
  backupRestoreNoticeError.set(false);
  void refreshBackups(id);
  if (next?.profile_fetched) void verifyServerHealth(id);
}

export function visibleServers() {
  const all = servers();
  if (serversExpanded() || all.length <= 4) return all;
  const active = all.find((server) => server.id === selected());
  const rest = all.filter((server) => server.id !== selected());
  return (active ? [active, ...rest] : rest).slice(0, 4);
}

export function dnsTargetServer() {
  return servers().find((server) => server.id === selected()) ?? servers()[0];
}

export function isTemporaryDomain(domain?: string | null): boolean {
  return (domain ?? "").trim().toLowerCase().endsWith(".sslip.io");
}

export function tempDomainForTarget(): string {
  const server = dnsTargetServer();
  const candidates = [server?.host, dnsIp()];
  const ip = candidates.map((value) => (value ?? "").trim()).find((value) => /^\d+\.\d+\.\d+\.\d+$/.test(value));
  return ip ? `${ip.replace(/\./g, "-")}.sslip.io` : "";
}

export function dnsHostOptions(): string[] {
  const zone = dnsDomain().trim().toLowerCase();
  const server = dnsTargetServer();
  const options: string[] = [];
  const add = (value: string) => {
    const host = value.trim();
    if (!host) return;
    if (options.some((item) => item.toLowerCase() === host.toLowerCase())) return;
    options.push(host);
  };
  if (zone) add(`edge.${zone}`);
  if (server?.domain) {
    const domain = server.domain.toLowerCase();
    if (!zone || domain === zone || domain.endsWith(`.${zone}`)) add(server.domain);
  }
  add(dnsHost());
  return options;
}

export function activeDnsDomain(): string {
  return (dnsTargetServer()?.domain ?? "").trim().toLowerCase();
}

export function isActiveHostOption(host: string): boolean {
  const active = activeDnsDomain();
  return active !== "" && active === host.trim().toLowerCase();
}

export function isSelectedHostOption(host: string): boolean {
  return dnsHost().trim().toLowerCase() === host.trim().toLowerCase();
}

export function resetDnsNotice() {
  dnsPending.set(false);
  dnsNotice.set("");
  dnsNoticeError.set(false);
}

export function selectDnsZone(domain: string) {
  resetDnsNotice();
  dnsDomain.set(domain);
  const server = dnsTargetServer();
  const current = dnsHost().trim();
  if (server?.domain) {
    const lower = server.domain.toLowerCase();
    if (lower === domain.toLowerCase() || lower.endsWith(`.${domain.toLowerCase()}`)) {
      dnsHost.set(server.domain);
      return;
    }
  }
  if (!current || current.startsWith("edge.") || current.endsWith(".sslip.io")) {
    dnsHost.set(`edge.${domain}`);
  }
}

export function selectDnsTarget(id: string) {
  const server = servers().find((item) => item.id === id);
  if (!server) return;
  resetDnsNotice();
  if (selected() !== id) selectServer(id);
  if (/^\d+\.\d+\.\d+\.\d+$/.test(server.host)) dnsIp.set(server.host);
  const zone = dnsDomain().trim().toLowerCase();
  if (zone && server.domain) {
    const lower = server.domain.toLowerCase();
    if (lower === zone || lower.endsWith(`.${zone}`)) dnsHost.set(server.domain);
  }
}

export function cloudAccountPayload(): { account?: string } {
  return cloudAccountsEnabled() && cloudAccountId() ? { account: cloudAccountId() } : {};
}

export function dnsAccountPayload(): { account?: string } {
  return dnsAccountsEnabled() && dnsAccountId() ? { account: dnsAccountId() } : {};
}

export function selectedCloudAccountLabel(): string {
  return cloudAccounts().find((account) => account.id === cloudAccountId())?.label || "Vultr";
}

export function selectedDnsAccountLabel(): string {
  return dnsAccounts().find((account) => account.id === dnsAccountId())?.label || "Cloudflare";
}

export function cloudLogoutKey(): string {
  return cloudAccountsEnabled() && cloudAccountId() ? cloudAccountId() : "vultr";
}

export function cloudLogoutButtonLabel(): string {
  const label = selectedCloudAccountLabel();
  const confirming = cloudLogoutConfirm() === cloudLogoutKey();
  if (label === "Vultr") {
    return confirming ? tr("确认退出 Vultr 账户", "Confirm Vultr sign out") : tr("退出 Vultr 账户", "Sign out of Vultr");
  }
  return confirming ? tr(`确认退出 ${label} 账户`, `Confirm ${label} sign out`) : tr(`退出 ${label} 账户`, `Sign out of ${label}`);
}

export function dnsLogoutKey(): string {
  return dnsAccountsEnabled() && dnsAccountId() ? dnsAccountId() : "cloudflare";
}

export function dnsLogoutButtonLabel(): string {
  const label = selectedDnsAccountLabel();
  const confirming = dnsLogoutConfirm() === dnsLogoutKey();
  if (label === "Cloudflare") {
    return confirming ? tr("确认断开 Cloudflare", "Confirm Cloudflare disconnect") : tr("断开 Cloudflare 连接", "Disconnect Cloudflare");
  }
  return confirming ? tr(`确认断开 ${label}`, `Confirm disconnect ${label}`) : tr(`断开 ${label} 连接`, `Disconnect ${label}`);
}

export function phoneLandscape(): boolean {
  const layout = adaptiveLayout();
  return layout.orientation === "landscape" && layout.heightClass === "short" && !layout.isDesktop;
}

export function topTabBar(): boolean {
  const shell = adaptiveLayout().shell;
  return shell === "top-tabs" || shell === "tv-tabs" || shell === "watch";
}

export function floatingTabs(): boolean {
  return adaptiveLayout().shell === "floating-tabs";
}

export function logServiceLabel(value: string): string {
  const found = LOG_SERVICE_OPTIONS().find(([option]) => option === value || (value === "deploy" && option === ""));
  return found?.[1] ?? value;
}


host.on<{ id?: string }>("menu.target", (payload) => {
  const id = (payload?.id ?? "").trim();
  if (!id) return;
  if (servers().some((server) => server.id === id)) {
    if (selected() !== id) selectServer(id);
  } else {
    void refreshProfiles();
  }
});

host.on<unknown>("profiles.updated", () => {
  void refreshProfiles();
});
