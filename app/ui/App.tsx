import { computed, host, Image, mount, PanResponder, platform, Scroll, signal, Text, token, View, windowSize } from "nsh";
import { Button, Input, Select } from "nsh/base";
import { Haptics } from "nsh/mobile";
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

type VPN = {
  status: string;
  mode?: string;
  detail?: string;
  server?: string | null;
  root?: boolean;
  helper_socket?: string;
};

type ServerInfo = {
  id: string;
  host: string;
  port: number;
  user: string;
  profile_fetched: boolean;
  domain?: string | null;
  provider?: string | null;
  dns_account?: string | null;
};

type ServersResult = {
  servers?: ServerInfo[];
  vpn?: VPN;
  mode?: string;
  state_dir?: string;
  message?: string;
  dns_cleanup?: { host?: string; removed?: number | null; error?: string | null } | null;
};

type ProbeResult = {
  id: string;
  address: string;
  algorithm: string;
  fingerprint: string;
  trust: string;
  trust_detail?: string;
  user_known_hosts: string;
};

type Finding = { name: string; status: string; detail: string };
type CheckResult = { id: string; findings: Finding[]; blocking: boolean };
type TextResult = { id: string; text: string };
type SshStatus = { configured: boolean; detail?: string; keys?: string[] };
type SshResult = { message?: string };
type DeployLog = { server?: string; text?: string };
type CloudStatus = { provider?: string; configured?: boolean };
type CloudAccount = { id: string; provider: string; label: string; configured?: boolean };
type CloudAccountsResult = { accounts?: CloudAccount[] };
type CloudPlan = {
  id: string;
  kind: string;
  vcpu_count: number;
  ram_mb: number;
  disk_gb: number;
  monthly_usd: number;
  hourly_usd: number;
  locations: string[];
  bandwidth_gb: number;
  supports_ipv4: boolean;
};
type CloudPlansResult = { provider?: string; plans?: CloudPlan[] };
type CloudManaged = {
  server: string;
  provider: string;
  instance_id: string;
  label: string;
  host: string;
  region: string;
  plan: string;
  monthly_usd: number;
  hourly_usd: number;
};
type CloudManagedResult = { instances?: CloudManaged[] };
type CloudResult = ServersResult & { message?: string; log?: string; instance_id?: string; ip?: string };
type BillingItem = {
  description: string;
  product: string;
  start_date: string;
  end_date: string;
  units: number;
  unit_type: string;
  unit_price: string;
  total: string;
};
type BillingHistoryEntry = {
  id: number;
  date: string;
  type: string;
  description: string;
  amount: string;
  balance: string;
};
type BillingData = {
  provider?: string;
  account?: {
    balance: string;
    pending_charges: string;
    last_payment_date: string;
    last_payment_amount: string;
  };
  pending?: BillingItem[];
  history?: BillingHistoryEntry[];
  synced_unix?: number;
};
type BackupItem = { archive: string; created_unix: number; size: number; sha256: string; env_keys: string[] };
type BackupListResult = { id?: string; backups?: BackupItem[] };
type DnsAccount = { id: string; provider: string; label: string; configured?: boolean; oauth?: boolean; zones?: { domain: string; zone_id: string }[] };
type DnsStatus = { configured?: boolean; provider?: string; oauth?: boolean; zones?: { domain: string; zone_id: string }[]; account?: string | null; accounts?: DnsAccount[]; message?: string };
type DnsResult = { message?: string; host?: string; ip?: string; action?: string; removed_aaaa?: number };
type QrMatrix = { width: number; lines: string[] };
type SubscriptionLink = { format: string; url: string; qr_payload?: string; qr?: QrMatrix };
type SubscriptionLinksResult = { id?: string; links?: SubscriptionLink[] };
type ProfileNode = {
  id: string;
  name: string;
  protocol: string;
  supported: boolean;
  risk: string;
  risk_reason: string;
};
type ImportedProfile = {
  id: string;
  name: string;
  source_format: string;
  engine: string;
  created_at: number;
  updated_at: number;
  selected_node_id: string;
  selected_node_name?: string;
  node_count: number;
  supported_node_count: number;
  error: string;
  warnings?: string[];
  source_masked?: string;
  last_refresh?: { unix?: number; etag?: string; last_modified?: string; error?: string };
  nodes?: ProfileNode[];
  skipped_nodes?: ProfileNode[];
};
type ProfilesResult = { profiles?: ImportedProfile[]; profile?: ImportedProfile; message?: string };
type ProfileExportResult = { id?: string; links?: SubscriptionLink[] };

const params = host.params as Record<string, unknown>;
const localeTag = String(params.locale ?? "zh-Hans").toLowerCase();
const english = localeTag.startsWith("en");
const tr = (zh: string, en: string) => (english ? en : zh);
const isAndroid = platform.os === "android";
const isAppleMobile = platform.os === "ios" && !platform.desktop;
const cardRadius = isAndroid ? 20 : platform.desktop ? 12 : 16;
const controlRadius = isAndroid ? 14 : platform.desktop ? 8 : 12;
const androidCard = { elevation: 1 };

function compactForm(): boolean {
  return windowSize().width < 480;
}

function formRowStyle() {
  const compact = compactForm();
  return {
    flexDirection: compact ? ("column" as const) : ("row" as const),
    gap: 8,
    alignItems: compact ? ("stretch" as const) : ("flex-end" as const),
    flexWrap: compact ? ("nowrap" as const) : ("wrap" as const),
  };
}
function formatUsd(amount: string): string {
  const text = amount.trim();
  return text.startsWith("-") ? `-$${text.slice(1)}` : `$${text}`;
}

function formatSyncedTime(unixSeconds: number): string {
  if (!unixSeconds) return "—";
  const date = new Date(unixSeconds * 1000);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function formatBillingUnit(unit: string): string {
  const value = unit.trim().toLowerCase();
  if (value === "hours" || value === "hour" || value === "hr") return tr("小时", "hour");
  if (value === "gb" || value === "gb_month") return "GB";
  if (value === "months" || value === "month") return tr("月", "month");
  return unit.trim() || tr("单位", "unit");
}

function formatBillingNumber(value: number): string {
  if (!Number.isFinite(value)) return "0";
  return Number.isInteger(value) ? String(value) : String(Math.round(value * 100) / 100);
}

function billingTypeLabel(kind: string): string {
  const value = kind.trim().toLowerCase();
  if (value === "invoice") return tr("账单", "Invoice");
  if (value === "payment") return tr("付款", "Payment");
  if (value === "credit") return tr("退款/抵扣", "Credit");
  if (value === "charge" || value === "debit") return tr("扣费", "Charge");
  return kind || tr("记录", "Entry");
}

function billingItemDetail(item: BillingItem): string {
  const parts: string[] = [];
  if (item.units > 0) {
    const unit = formatBillingUnit(item.unit_type);
    if (Number(item.unit_price) > 0) {
      parts.push(`${formatBillingNumber(item.units)} ${unit} × ${formatUsd(item.unit_price)}/${unit}`);
    } else {
      parts.push(`${formatBillingNumber(item.units)} ${unit}`);
    }
  }
  if (item.start_date && item.end_date) parts.push(`${item.start_date} ~ ${item.end_date}`);
  else if (item.start_date) parts.push(item.start_date);
  if (item.product && item.product !== item.description) parts.push(item.product);
  return parts.join(" · ");
}
function localizeMessage(raw: string): string {
  if (!english || !raw) return raw;
  if (/^应用私钥：/.test(raw)) return `App key: ${raw.replace(/^应用私钥：/, "")}`;
  if (raw === "未配置 SSH 私钥；请导入未加密 OpenSSH/PEM 私钥") return "No SSH private key configured. Import an unencrypted OpenSSH/PEM key.";
  if (raw === "请粘贴未加密的 PEM/OpenSSH 私钥") return "Paste an unencrypted PEM/OpenSSH private key.";
  if (raw === "SSH 私钥已保存（仅本机，mode 600）") return "SSH private key saved (local only, mode 600).";
  const removed = raw.match(/^已删除 (\d+) 个应用 SSH 密钥文件$/);
  if (removed) return `Removed ${removed[1]} app SSH key file(s).`;
  if (raw === "SSH 密钥已存在（仅本机保存）") return "SSH key already exists (stored locally).";
  if (raw === "已配置自定义 SSH 私钥但没有对应公钥文件；请在高级设置填写 SSH 公钥或重新导入密钥") return "A custom SSH key is configured without a matching public key. Enter the SSH public key in Settings or import the key again.";
  if (raw === "已生成 SSH 密钥（仅本机保存，mode 600）") return "SSH key generated (local only, mode 600).";
  if (raw === "请输入有效的服务器域名（例如 edge.example.com）") return "Enter a valid server domain (for example edge.example.com).";
  return raw;
}
const hostName = signal(String(params.host ?? "unknown"));
const hostMode = signal(String(params.mode ?? "tun"));
const servers = signal<ServerInfo[]>([]);
const selected = signal("");
const vpn = signal<VPN>({ status: "disconnected" });
const busy = signal("");
const log = signal("");
const probe = signal<ProbeResult | null>(null);
const findings = signal<Finding[]>([]);
const sourcePath = signal(String(params.source_dir ?? ""));
const newName = signal("");
const newHost = signal("");
const newPort = signal("22");
const newUser = signal("root");
const logService = signal("");
const sshConfigured = signal(false);
const sshDetail = signal("");
const sshPublicKey = signal("");
const connectNotice = signal("");
const connectNoticeError = signal(false);
const serverNotice = signal("");
const serverNoticeError = signal(false);
const deployNotice = signal("");
const deployNoticeError = signal(false);
const backupNotice = signal("");
const backupNoticeError = signal(false);
const logsNotice = signal("");
const logsNoticeError = signal(false);
const sshNotice = signal("");
const sshNoticeError = signal(false);
const cloudConfigured = signal(false);
const cloudProvider = signal("vultr");
const cloudAccounts = signal<CloudAccount[]>([]);
const cloudAccountId = signal("");
const cloudAccountsEnabled = signal(false);
const cloudAddOpen = signal(false);
const dnsProvider = signal("cloudflare");
const dnsAccounts = signal<DnsAccount[]>([]);
const dnsAccountId = signal("");
const dnsAccountsEnabled = signal(false);
const dnsAddOpen = signal(false);
const cloudNotice = signal("");
const cloudNoticeError = signal(false);
const cloudManagedNotice = signal("");
const cloudManagedNoticeError = signal(false);
const cloudDestroyNotice = signal("");
const cloudDestroyNoticeError = signal(false);
const cloudDestroyTarget = signal("");
const cloudAccountNotice = signal("");
const cloudAccountNoticeError = signal(false);
const cloudKey = signal("");
const cloudPlans = signal<CloudPlan[]>([]);
const cloudManaged = signal<CloudManaged[]>([]);
const cloudName = signal("byoc");
const cloudPlan = signal("vc2-1c-0.5gb");
const cloudRegion = signal("ewr");
const cloudOs = signal("Debian 13 x64 (trixie)");
const cloudLabel = signal("EasyNet-BYOC");
const cloudPublicKey = signal("");
const cloudPending = signal<CloudPlan | null>(null);
const cloudDestroyConfirm = signal("");
const cloudLogoutConfirm = signal("");
const dnsLogoutConfirm = signal("");
const dnsConfigured = signal(false);
const dnsZones = signal<{ domain: string; zone_id: string }[]>([]);
const dnsDomain = signal("");
const dnsToken = signal("");
const dnsHost = signal("");
const dnsIp = signal("");
const dnsPending = signal(false);
const dnsNotice = signal("");
const dnsNoticeError = signal(false);
const dnsAccountNotice = signal("");
const dnsAccountNoticeError = signal(false);
const dnsTokenFallback = signal(false);
const dnsManualOpen = signal(false);
const billing = signal<BillingData | null>(null);
const billingError = signal("");
const billingLoading = signal(false);
const billingSyncedAt = signal(0);
const backups = signal<BackupItem[]>([]);
const backupPending = signal(false);
const backupRestoreNotice = signal("");
const backupRestoreNoticeError = signal(false);
const tab = signal<"connect" | "servers" | "settings">("connect");
const wizardAdd = signal(false);
const removeConfirm = signal("");
const addServerOpen = signal(true);
const manualAddOpen = signal(false);
const manualAdvancedOpen = signal(false);
const sshOpen = signal(false);
const sshRemoveConfirm = signal(false);
const dnsFallbackConfirm = signal(false);
const diagnosticsOpen = signal(false);
const serverDnsOpen = signal(false);
const deployOpen = signal(false);
const removeOpen = signal(false);
const diagnosticsNotice = signal("");
const diagnosticsNoticeError = signal(false);
const logsOpen = signal(false);
const backupsOpen = signal(false);
const subscriptionLinksOpen = signal(false);
const subscriptionLinks = signal<SubscriptionLink[]>([]);
const subscriptionQr = signal("");
const subscriptionNotice = signal("");
const subscriptionNoticeError = signal(false);
const subscriptionCopied = signal("");
let subscriptionCopiedTimer: number | undefined;
const importedProfiles = signal<ImportedProfile[]>([]);
const profileUrl = signal("");
const profilesNotice = signal("");
const profilesNoticeError = signal(false);
const profileNoticeTarget = signal("");
const profileExport = signal<SubscriptionLink | null>(null);
const profileExportId = signal("");
const profileExportCopied = signal("");
let profileExportCopiedTimer: number | undefined;
const profileDeleteConfirm = signal("");
const LOG_MIN_FONT_SIZE = 5;
const LOG_MAX_FONT_SIZE = 22;
const logFontSize = signal(10);
const logManualSize = signal(false);
const cloudOpen = signal(false);
const dnsOpen = signal(false);
const costOpen = signal(false);
const byocAdvancedOpen = signal(false);
const serversExpanded = signal(false);
const plansExpanded = signal(false);
const pendingExpanded = signal(false);
const historyExpanded = signal(false);
const backupsExpanded = signal(false);
const managedExpanded = signal(false);
const wizardStep = signal<"idle" | "created" | "deployed" | "done">("idle");
const wizardPlan = signal<CloudPlan | null>(null);
const wizardRegion = signal("");
const wizardServerId = signal("");
const wizardHost = signal("");
const wizardDomain = signal("");
const wizardZone = signal("");
const wizardDnsToken = signal("");
const wizardOwnDomain = signal(false);
const wizardCustomDomain = signal(false);
const wizardRebuildConfirm = signal(false);
const wizardTokenFallback = signal(false);
const oauthAvailable = signal(String(params.cloudflare_oauth ?? "") === "1");
const progressStart = signal(0);
const progressNow = signal(0);
const LOG_SERVICE_OPTIONS = [
  ["", tr("部署日志", "Deploy log")],
  ["xray", "Xray"],
  ["hysteria2", "Hysteria2"],
  ["shadowsocks", "Shadowsocks"],
  ["wireguard", "AmneziaWG"],
  ["nginx", "Nginx"],
  ["fail2ban", "fail2ban"],
] as const;
const tabOrder = ["connect", "servers", "settings"] as const;
type TabId = (typeof tabOrder)[number];

function clearContextStatus() {
  connectNotice.set("");
  connectNoticeError.set(false);
  serverNotice.set("");
  serverNoticeError.set(false);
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

function switchTab(next: TabId) {
  if (tab() === next) return;
  Haptics.selection();
  clearContextStatus();
  tab.set(next);
}

function errorText(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

function friendlyError(error: unknown): string {
  const raw = errorText(error);
  if (/Failed getting banner|handshake failed|Connection reset|Broken pipe|connection lost/i.test(raw)) {
    return tr("连接服务器失败（SSH 握手超时或网络波动，应用已自动重试）。请确认网络后重试；如仍失败可稍后再试。", "Could not connect to the server (SSH handshake timed out or the network fluttered; the app retried automatically). Check your network and try again; if it still fails, try again later.");
  }
  if (/SSH authentication failed|Username\/PublicKey combination invalid|publickey/i.test(raw)) {
    return tr("服务器拒绝了应用的 SSH 密钥（常见于旧版本创建的实例使用了同名旧密钥）。请点击下方“服务器连接异常？销毁并重新创建”，或到高级设置销毁后重新创建；新版本已修复该问题。", "The server rejected the app SSH key (usually an older instance reusing a stale key with the same name). Tap “Server connection issue? Destroy and recreate” below, or destroy and recreate it from Servers; newer app versions fix this.");
  }
  if (/OAuth session expired|OAuth refresh failed|Cloudflare OAuth/i.test(raw)) {
    return tr("Cloudflare 授权已过期或失效，请到设置重新登录 Cloudflare，或改用 API Token。", "Cloudflare authorization expired or is no longer valid. Sign in to Cloudflare again in Settings, or use an API Token.");
  }
  if (/Cloudflare 登录页加载超时|Cloudflare 登录超时|无法打开 Cloudflare 登录页|dash\.cloudflare\.com/i.test(raw)) {
    return tr("当前网络无法打开 Cloudflare 登录页（常见于中国大陆网络）。已切换到 API Token 方式；请在有代理/海外网络创建 Token 后粘贴，或改用手动解析 / 免费临时域名。", "This network cannot open the Cloudflare sign-in page (common on mainland China networks). Switched to the API Token option; create a token on a network where dash.cloudflare.com is reachable and paste it, or use manual DNS / a free temporary domain.");
  }
  if (/已取消 Cloudflare 登录|canceledLogin|Cloudflare 登录已在进行中/i.test(raw)) {
    return tr("已取消或正在进行 Cloudflare 登录，请重试；也可以改用 API Token。", "Cloudflare sign-in was cancelled or is already in progress. Try again, or use an API Token instead.");
  }
  if (/Cloudflare 登录失败|Cloudflare 未返回授权码|Cloudflare 登录校验失败/i.test(raw)) {
    return english ? `${raw} Try again, or use an API Token instead.` : `${raw} 可重试，或改用 API Token。`;
  }
  if (/cloudflare|zone.*not found|dns.*record/i.test(raw) && /\b(401|403|404)\b|unauthorized|forbidden|invalid|not found|OAuth/i.test(raw)) {
    return tr("Cloudflare 授权或域名配置失败：请确认已登录并授权免费 DNS 权限（Zone:Read / DNS:Read / DNS:Write），域名已托管在 Cloudflare 免费版。", "Cloudflare authorization or DNS setup failed. Make sure you signed in and granted free DNS permissions (Zone:Read / DNS:Read / DNS:Write), and that the domain is on Cloudflare’s free plan.");
  }
  if (/\b(401|403)\b|unauthorized|forbidden|invalid api|invalid key|api key.*invalid/i.test(raw)) {
    return tr("Vultr API Key 无效或权限不足，请检查 Key 后重试。", "The Vultr API key is invalid or lacks permissions. Check it and try again.");
  }
  if (/timed out waiting for instance|is not active|not ready/i.test(raw)) {
    return tr("服务器仍在启动或暂时无法连接，请等待 1–2 分钟后重试；如果已创建成功，可在“高级”中查看实例。", "The server is still starting or temporarily unreachable. Wait 1–2 minutes and try again; if it was created, you can inspect it in Servers.");
  }
  if (/created, but SSH trust failed/i.test(raw)) {
    return tr("服务器已创建，但 SSH 连接尚未就绪。请稍后重试，不要重复创建实例。", "The server was created, but SSH is not ready yet. Try again shortly and do not create another instance.");
  }
  if (/preflight failed/i.test(raw)) {
    return tr("服务器预检未通过，尚未修改服务器。请确认系统版本和资源符合要求后重试。", "Preflight checks failed; the server was not changed. Make sure the OS and resources meet the requirements, then try again.");
  }
  if (/deploy\.sh exited/i.test(raw)) {
    return tr("服务器部署失败。请确认域名已解析到上面的服务器 IP、服务器网络正常，然后重试。", "Deployment failed. Confirm the domain resolves to the server IP above and the server network is healthy, then try again.");
  }
  if (/does not contain server\/deploy\.sh|source.*not found/i.test(raw)) {
    return tr("应用内缺少部署源码，请使用最新版本，或到“高级”设置源码目录。", "The deployment source is missing in this app build. Use the latest version, or set the source directory in Settings.");
  }
  if (/HOST KEY CHANGED|fingerprint|untrusted/i.test(raw)) {
    return tr("服务器主机指纹尚未信任或发生变化，请到“高级”中检查主机指纹后重试。", "The server host key is untrusted or changed. Check the host key in Servers, then try again.");
  }
  if (/no_supported_nodes/.test(raw) || /没有安全且当前引擎支持的节点/.test(raw)) {
    return tr("订阅中没有安全且当前引擎支持的节点（仅支持 VLESS+Reality、Hysteria2、Shadowsocks 2022）。", "No safe nodes supported by the current engine (only VLESS+Reality, Hysteria2 and Shadowsocks 2022).");
  }
  if (/format_unsupported|仅支持 sing-box JSON/.test(raw)) {
    return tr("无法识别订阅格式，仅支持 sing-box JSON、Clash YAML 子集与 URI/Base64 URI。", "Unsupported subscription format. Only sing-box JSON, Clash YAML subset and URI/Base64 URI are supported.");
  }
  if (/sub:\/\/ 链接解析失败|sub:\/\/ 链接缺少/.test(raw)) {
    return tr("sub:// 链接解析失败，请确认它是 Shadowrocket 导出的有效订阅链接。", "Could not decode the sub:// link. Make sure it is a valid subscription link exported by Shadowrocket.");
  }
  if (/订阅链接仅支持|必须使用 HTTPS|私有或本地网络|订阅链接无效|订阅链接格式|订阅内容为空|订阅内容不是有效|订阅请求失败|订阅内容超过/.test(raw)) {
    if (!english) return raw;
    if (/5 MB/.test(raw)) return "Subscription is larger than the 5 MB limit.";
    if (/必须使用 HTTPS/.test(raw)) return "Subscription URLs must use HTTPS.";
    if (/私有或本地网络/.test(raw)) return "The subscription host resolves to a private or local network and was blocked.";
    if (/订阅请求失败/.test(raw)) return "Could not fetch the subscription. Check the URL and network.";
    return "Invalid or unsupported subscription URL/content.";
  }
  if (/服务器尚未完成部署|服务器脚本版本过旧/.test(raw)) {
    if (!english) return raw;
    if (/尚未完成部署/.test(raw)) return "The server has not completed deployment yet. Deploy it before viewing subscription links.";
    return "The server scripts are outdated. Redeploy the server and try again.";
  }
  if (/没有找到可公开访问的订阅域名|no public subscription domain/i.test(raw)) {
    return tr("尚未配置可公开访问的域名，请先部署域名解析后再查看订阅链接。", "No public domain is configured yet. Deploy domain access before viewing subscription links.");
  }
  if (/public_key|OpenSSH public key/i.test(raw)) {
    return tr("SSH 密钥生成失败，请重试。", "Could not generate an SSH key. Try again.");
  }
  if (/unknown plan|unknown region|not available in/i.test(raw)) {
    return tr("所选套餐在目标地区不可用，请重新查询推荐套餐。", "This plan is unavailable in the selected region. Check the recommended plan again.");
  }
  if (/already exists|already in inventory/i.test(raw)) {
    return tr("已有同名服务器或实例，请不要重复创建；可在“高级”中查看和管理已有实例。", "A server or instance with this name already exists. Do not create it again; manage existing instances in Servers.");
  }
  if (/Dns Failed|failed to lookup|nodename nor servname|HTTP transport error|Network is unreachable|No route to host|Connection refused|TLS handshake|SSL handshake/i.test(raw)) {
    return tr("网络连接失败。请确认手机已允许 EasyNet 使用无线数据/蜂窝网络，并检查网络后重试。", "Network connection failed. Make sure EasyNet is allowed to use cellular data, check your connection, and try again.");
  }
  return raw;
}

function busyText(key: string): string {
  const labels: Record<string, string> = {
    "add": tr("添加服务器", "Add server"),
    "remove": tr("移除服务器", "Remove server"),
    "probe": tr("探测主机密钥", "Probe host key"),
    "trust": tr("信任主机密钥", "Trust host key"),
    "check": tr("预检查服务器", "Check server"),
    "fetch": tr("获取客户端配置", "Fetch profile"),
    "deploy": tr("重新部署服务器", "Redeploy server"),
    "status": tr("加载服务状态", "Load status"),
    "logs": tr("加载日志", "Load logs"),
    "subscription-links": tr("获取订阅链接", "Load subscription links"),
    "clipboard-write": tr("复制订阅链接", "Copy subscription link"),
    "profile-import": tr("导入订阅", "Import subscription"),
    "profile-scan": tr("扫描订阅二维码", "Scan subscription QR"),
    "profile-refresh": tr("刷新订阅", "Refresh subscription"),
    "profile-select": tr("切换节点", "Select node"),
    "profile-delete": tr("删除订阅", "Delete subscription"),
    "profile-export": tr("获取订阅链接", "Get subscription link"),
    "connect": tr("连接 VPN", "Connect VPN"),
    "disconnect": tr("断开 VPN", "Disconnect VPN"),
    "ssh-generate": tr("生成 SSH 密钥", "Generate SSH key"),
    "ssh-remove": tr("移除 SSH 密钥", "Remove SSH key"),
    "cloud-key": tr("保存 Vultr API Key", "Save Vultr API Key"),
    "cloud-logout": tr("退出 Vultr 账户", "Sign out of Vultr"),
    "wizard-price": tr("查询推荐套餐", "Check recommended plan"),
    "wizard-create": tr("创建 Vultr 服务器", "Create Vultr server"),
    "wizard-deploy": tr("部署并连接", "Deploy and connect"),
    "wizard-temp": tr("使用临时域名并部署", "Deploy with temporary domain"),
    "wizard-dns": tr("配置 DNS 并部署", "Configure DNS and deploy"),
    "wizard-oauth": tr("登录 Cloudflare", "Sign in to Cloudflare"),
    "wizard-rebuild": tr("销毁并重建服务器", "Destroy and recreate server"),
    "cloud-price": tr("查询套餐价格", "Check plan price"),
    "cloud-plans": tr("加载套餐", "Load plans"),
    "cloud-create": tr("创建 Vultr 服务器", "Create Vultr server"),
    "cloud-destroy": tr("销毁 Vultr 实例", "Destroy Vultr instance"),
    "cloud-managed": tr("刷新受管实例", "Refresh managed instances"),
    "dns-auth": tr("保存 DNS 配置", "Save DNS settings"),
    "dns-prepare": tr("准备 DNS 更新", "Prepare DNS update"),
    "dns-set": tr("更新 DNS 并重新部署", "Update DNS and redeploy"),
    "dns-fallback-temp": tr("回退到临时域名并部署", "Fall back to temporary domain"),
    "dns-logout": tr("断开 Cloudflare", "Disconnect Cloudflare"),
    "backup-list": tr("加载备份", "Load backups"),
    "backup-create": tr("创建备份", "Create backup"),
    "backup-restore": tr("恢复备份", "Restore backup"),
  };
  return labels[key] ?? key;
}

const LONG_BUSY_KEYS = new Set([
  "wizard-create",
  "cloud-create",
  "wizard-deploy",
  "wizard-temp",
  "deploy",
  "wizard-dns",
  "dns-set",
  "dns-fallback-temp",
]);

let progressTimer: number | undefined;

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => {
    if (typeof setTimeout !== "function") {
      resolve();
      return;
    }
    setTimeout(() => resolve(), ms);
  });
}

function startProgressTimer() {
  stopProgressTimer();
  progressStart.set(Date.now());
  progressNow.set(Date.now());
  progressTimer = setInterval(() => progressNow.set(Date.now()), 1000);
}

function stopProgressTimer() {
  if (progressTimer !== undefined) {
    clearInterval(progressTimer);
    progressTimer = undefined;
  }
  progressStart.set(0);
  progressNow.set(0);
}

function applyServers(result: ServersResult) {
  const list = result.servers ?? [];
  servers.set(list);
  if (result.vpn) vpn.set(result.vpn);
  if (result.mode) hostMode.set(result.mode);
  if (!list.some((server) => server.id === selected())) {
    selected.set(list.length > 0 ? list[0].id : "");
  }
}

const LOG_MAX_CHARS = 160000;
const LOG_FLUSH_DELAY_MS = 50;
let pendingDeployLog = "";
let pendingDeployLogTimer: number | undefined;

function boundLog(text: string): string {
  if (text.length <= LOG_MAX_CHARS) return text;
  const cutoff = text.length - LOG_MAX_CHARS;
  const newline = text.indexOf("\n", cutoff);
  return text.slice(newline >= 0 && newline - cutoff < 4096 ? newline + 1 : cutoff);
}

function appendLog(text: string) {
  if (!text) return;
  log.set(boundLog(log() + text));
}

function queueDeployLog(text: string) {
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

function flushDeployLog() {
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

host.on<VPN>("vpn.status", (payload) => {
  const previous = vpn().status;
  vpn.set(payload);
  if (payload.status === "connected" && previous !== "connected") {
    const id = payload.server ?? selected() ?? wizardServerId();
    connectNotice.set(
      id
        ? (english
            ? `Connected to ${id} (${payload.mode ?? hostMode()})`
            : `已连接到 ${id}（${payload.mode ?? hostMode()}）`)
        : tr("已连接，网络已就绪", "Connected. Your network is ready."),
    );
    connectNoticeError.set(false);
    if (wizardStep() === "deployed") wizardStep.set("done");
  } else if (payload.status === "error" && previous !== "error") {
    connectNotice.set(tr("VPN 连接失败，请检查 VPN 权限或网络后重试。", "VPN connection failed. Check VPN permission or network and try again."));
    connectNoticeError.set(true);
  } else if (payload.status === "disconnected" && (previous === "connected" || previous === "disconnecting")) {
    connectNotice.set(tr("已断开连接", "Disconnected"));
    connectNoticeError.set(false);
  }
});

host.on<DeployLog>("deploy.log", (payload) => {
  if (payload.text) queueDeployLog(payload.text);
});

async function refreshSsh() {
  try {
    const status = await host.call<SshStatus>("ssh.status", null, { timeout: 15000 });
    sshConfigured.set(Boolean(status.configured));
    sshDetail.set(status.detail ?? "");
  } catch (error) {
    sshConfigured.set(false);
    sshDetail.set(errorText(error));
  }
}

async function refreshCloud(preferAccount?: string) {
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
        const managed = await host.call<CloudManagedResult>("cloud.managed", null, { timeout: 15000 });
        cloudManaged.set(managed.instances ?? []);
      } else {
        cloudManaged.set([]);
      }
      return;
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
      return;
    }
    const account = accounts.find((item) => item.id === selected);
    cloudProvider.set(account?.provider ?? "vultr");
    cloudConfigured.set(true);
    const managed = await host.call<CloudManagedResult>("cloud.managed", { account: selected }, { timeout: 15000 });
    cloudManaged.set(managed.instances ?? []);
  } catch {
    cloudConfigured.set(false);
    cloudManaged.set([]);
  }
}

async function refreshDns(preferAccount?: string) {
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

async function refreshBilling() {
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

async function refreshBackups(serverId = "") {
  const id = serverId || selected();
  if (!id) {
    backups.set([]);
    return;
  }
  try {
    const result = await host.call<BackupListResult>("backup.list", { id }, { timeout: 15000 });
    backups.set([...(result.backups ?? [])].sort((a, b) => b.created_unix - a.created_unix));
  } catch {
    backups.set([]);
  }
}

async function refreshProfiles() {
  try {
    const result = await host.call<ProfilesResult>("profiles.list", null, { timeout: 15000 });
    importedProfiles.set(result.profiles ?? []);
  } catch {
    importedProfiles.set([]);
  }
}

async function refresh() {
  try {
    const result = await host.call<ServersResult>("servers.list", null, { timeout: 15000 });
    applyServers(result);
    await Promise.all([refreshSsh(), refreshCloud(), refreshDns(), refreshProfiles()]);
  } catch (err) {
    connectNotice.set(friendlyError(err));
    connectNoticeError.set(true);
  }
}

function actionErrorNotice(label: string, text: string) {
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

async function run(label: string, action: () => Promise<void>, onError?: (message: string) => void) {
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

const selectedServer = () => {
  const id = selected();
  const list = servers();
  for (const server of list) {
    if (server.id === id) return server;
  }
  return undefined;
};

type LogTone = "default" | "muted" | "error" | "accent" | "warning";

type LogSegment = { text: string; tone: LogTone; bold: boolean };

function logToneClass(tone: LogTone): string {
  if (tone === "error") return "text-destructive";
  if (tone === "accent") return "text-primary";
  if (tone === "warning") return "text-warning";
  if (tone === "muted") return "text-muted-foreground";
  return "text-foreground";
}

function ansiToneFrom256(index: number): LogTone {
  if (index >= 9 && index <= 15) {
    if (index === 9 || index === 13) return "error";
    if (index === 11 || index === 14) return "accent";
    if (index === 10 || index === 12) return "accent";
    if (index === 15) return "default";
    return "muted";
  }
  if (index >= 196 && index <= 201 || index >= 160 && index <= 195 && index % 36 >= 16) return "error";
  if (index >= 46 && index <= 51 || index >= 82 && index <= 87 || index >= 118 && index <= 123) return "accent";
  if (index >= 226 && index <= 231) return "warning";
  if (index >= 232 && index <= 255) return "muted";
  return "default";
}

function ansiToneFromRgb(r: number, g: number, b: number): LogTone {
  if (r > 180 && r >= g + 40 && r >= b + 40) return "error";
  if (r > 160 && g > 130 && b < 110) return "warning";
  if (g >= r && g >= b && g > 80) return "accent";
  if (b > r + 30 || (g > 100 && b > 100)) return "accent";
  if (r < 120 && g < 120 && b < 120) return "muted";
  return "default";
}

function parseTerminalLog(raw: string): LogSegment[] {
  const out: LogSegment[] = [];
  let tone: LogTone = "default";
  let bold = false;
  let lineStart = 0;
  let column = 0;

  const pushText = (text: string) => {
    if (!text) return;
    const last = out[out.length - 1];
    if (last && last.text !== "\n" && last.tone === tone && last.bold === bold) {
      last.text += text;
    } else {
      out.push({ text, tone, bold });
    }
  };

  const applySgr = (params: string) => {
    const parts = params === "" ? [0] : params.split(";").map((part) => (part === "" ? 0 : Number(part)));
    for (let i = 0; i < parts.length; i += 1) {
      const code = Number.isFinite(parts[i]) ? parts[i] : 0;
      if (code === 0) {
        tone = "default";
        bold = false;
      } else if (code === 1) {
        bold = true;
      } else if (code === 2) {
        tone = "muted";
      } else if (code === 22) {
        bold = false;
      } else if (code === 39 || code === 49) {
        tone = "default";
      } else if (code >= 30 && code <= 37) {
        if (code === 31 || code === 35) tone = "error";
        else if (code === 32 || code === 36 || code === 34) tone = "accent";
        else if (code === 33) tone = "warning";
        else if (code === 30) tone = "muted";
        else tone = "default";
      } else if (code >= 90 && code <= 97) {
        if (code === 91 || code === 95) tone = "error";
        else if (code === 92 || code === 96 || code === 94) tone = "accent";
        else if (code === 93) tone = "warning";
        else if (code === 90) tone = "muted";
        else tone = "default";
      } else if (code === 38 && parts[i + 1] === 5) {
        tone = ansiToneFrom256(parts[i + 2] ?? 0);
        i += 2;
      } else if (code === 38 && parts[i + 1] === 2) {
        tone = ansiToneFromRgb(parts[i + 2] ?? 0, parts[i + 3] ?? 0, parts[i + 4] ?? 0);
        i += 4;
      }
    }
  };

  for (let i = 0; i < raw.length; i += 1) {
    const ch = raw[i];
    const code = raw.charCodeAt(i);
    if (ch === "") {
      const next = raw[i + 1];
      if (next === "[") {
        let j = i + 2;
        while (j < raw.length) {
          const c = raw.charCodeAt(j);
          if (c >= 0x40 && c <= 0x7e) break;
          j += 1;
        }
        const final = raw[j] ?? "";
        const params = raw.slice(i + 2, j);
        if (final === "m") applySgr(params);
        i = j;
      } else if (next === "]") {
        let j = i + 2;
        while (j < raw.length) {
          if (raw.charCodeAt(j) === 0x07) break;
          if (raw[j] === "" && raw[j + 1] === "\\") {
            j += 1;
            break;
          }
          j += 1;
        }
        i = j;
      } else if (next === "(" || next === ")" || next === "#" || next === "%") {
        i += 2;
      } else if (next !== undefined) {
        i += 1;
      }
      continue;
    }
    if (ch === "\r") {
      if (raw[i + 1] === "\n") continue;
      while (out.length > lineStart) out.pop();
      column = 0;
      continue;
    }
    if (ch === "\n") {
      out.push({ text: "\n", tone: "default", bold: false });
      lineStart = out.length;
      column = 0;
      continue;
    }
    if (ch === "\b") {
      if (out.length > lineStart) {
        const last = out[out.length - 1];
        if (last.text.length > 1) last.text = last.text.slice(0, -1);
        else out.pop();
        column = Math.max(0, column - 1);
      }
      continue;
    }
    if (ch === "\t") {
      const spaces = 8 - (column % 8);
      pushText(" ".repeat(spaces));
      column += spaces;
      continue;
    }
    if (code < 0x20 || code === 0x7f) continue;
    pushText(ch);
    column += 1;
  }
  return out;
}

function splitLogLines(segments: LogSegment[]): LogSegment[][] {
  const lines: LogSegment[][] = [[]];
  for (const segment of segments) {
    if (segment.text === "\n") {
      lines.push([]);
      continue;
    }
    const parts = segment.text.split("\n");
    parts.forEach((part, index) => {
      if (index > 0) lines.push([]);
      if (part) lines[lines.length - 1].push({ ...segment, text: part });
    });
  }
  return lines;
}

function logLineText(line: LogSegment[]): string {
  return line.map((segment) => segment.text).join("");
}

function renderLogLineSpans(line: LogSegment[]) {
  return line.map((segment) => (
    <Text class={logToneClass(segment.tone)} style={{ fontWeight: segment.bold ? "700" : "400" }}>
      {segment.text}
    </Text>
  ));
}

function isQrLine(line: LogSegment[]): boolean {
  const text = logLineText(line);
  const blocks = (text.match(/[█▀▄]/g) ?? []).length;
  return blocks >= 1 && text.trim().length >= 8;
}

function qrFittedFontSize(lines: LogSegment[][], baseSize: number): number {
  const qrWidths = lines.filter(isQrLine).map((line) => logLineText(line).length);
  if (qrWidths.length === 0) return baseSize;
  const maxColumns = Math.max(...qrWidths, 1);
  const fitted = Math.floor((200 / (maxColumns * 0.62)) * 10) / 10;
  return Math.max(4.5, Math.min(baseSize, fitted));
}

function renderTerminalLog(raw: string, baseSize: number, autoFitQr: boolean) {
  const lines = splitLogLines(parseTerminalLog(raw));
  const fontSize = autoFitQr && raw.length <= 60000 ? qrFittedFontSize(lines, baseSize) : baseSize;
  const lineHeight = Math.round(fontSize * 1.5 * 10) / 10;
  const groups: { kind: "text" | "qr"; lines: LogSegment[][] }[] = [];
  for (const line of lines) {
    const kind = isQrLine(line) ? "qr" : "text";
    const last = groups[groups.length - 1];
    if (last && last.kind === kind) last.lines.push(line);
    else groups.push({ kind, lines: [line] });
  }
  return (
    <View selectable style={{ gap: 0, paddingLeft: 12, paddingRight: 12, paddingTop: 10, paddingBottom: 10 }}>
      {groups.map((group) => {
        if (group.kind === "text") {
          return group.lines.map((line) => (
            <Text
              class="text-foreground whitespace-nowrap"
              style={{ fontSize, lineHeight, fontFamily: "Menlo" }}
            >
              {renderLogLineSpans(line)}
            </Text>
          ));
        }
        const qrLineHeight = Math.round(fontSize * 10) / 10;
        return (
          <View
            testID="log-qr"
            class="rounded-lg"
            style={{ backgroundColor: "#000000", paddingLeft: 8, paddingRight: 8, paddingTop: 6, paddingBottom: 6, marginTop: 6, marginBottom: 6, alignSelf: "flex-start" }}
          >
            {group.lines.map((line) => (
              <Text
                class="whitespace-nowrap"
                style={{ color: "#FFFFFF", fontSize, lineHeight: qrLineHeight, fontFamily: "Menlo" }}
              >
                {logLineText(line)}
              </Text>
            ))}
          </View>
        );
      })}
    </View>
  );
}

function LogOutput(props: { text: string }) {
  return (
    <View style={{ gap: platform.desktop ? 8 : 0 }}>
      {platform.desktop ? (
        <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "flex-end", gap: 6 }}>
          <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
            {tr("日志字号", "Log size")}
          </Text>
          <PrimaryButton
            testID="log-font-smaller"
            compact
            label="A−"
            onPress={() => {
              logManualSize.set(true);
              logFontSize.update((size) => Math.max(LOG_MIN_FONT_SIZE, size - 1));
            }}
            disabled={logFontSize() <= LOG_MIN_FONT_SIZE}
          />
          <Text testID="log-font-value" class="text-foreground" style={{ fontSize: 13, fontWeight: "600", minWidth: 28, textAlign: "center" }}>
            {logFontSize()}
          </Text>
          <PrimaryButton
            testID="log-font-larger"
            compact
            label="A+"
            onPress={() => {
              logManualSize.set(true);
              logFontSize.update((size) => Math.min(LOG_MAX_FONT_SIZE, size + 1));
            }}
            disabled={logFontSize() >= LOG_MAX_FONT_SIZE}
          />
        </View>
      ) : null}
      <Scroll
        testID="log-scroll"
        zoomable
        minimumZoomScale={0.5}
        maximumZoomScale={4}
        bouncesZoom
        scrollbar
        class="rounded-xl border border-border bg-muted"
        style={{ height: 260, width: "100%", maxWidth: "100%" }}
        contentStyle={{ padding: 0 }}
      >
        {renderTerminalLog(props.text, logFontSize(), !logManualSize())}
      </Scroll>
    </View>
  );
}

function compactMiddle(value: string, max = 44): string {
  const text = value.trim();
  if (text.length <= max) return text;
  const head = Math.ceil(max / 2) - 1;
  const tail = Math.floor(max / 2) - 1;
  return `${text.slice(0, head)}…${text.slice(-tail)}`;
}

type BadgeTone = "success" | "muted" | "danger" | "info";

function badgeBorder(tone: BadgeTone): string {
  if (tone === "success") return "border border-success";
  if (tone === "info") return "border border-primary";
  if (tone === "danger") return "border border-destructive";
  return "border border-border bg-muted";
}

function badgeText(tone: BadgeTone): string {
  if (tone === "success") return "text-success";
  if (tone === "info") return "text-primary";
  if (tone === "danger") return "text-destructive";
  return "text-muted-foreground";
}

function badgeDot(tone: BadgeTone): string {
  if (tone === "success") return "bg-success";
  if (tone === "info") return "bg-primary";
  if (tone === "danger") return "bg-destructive";
  return "bg-muted-foreground";
}

function Badge(props: { label: string; tone?: BadgeTone; testID?: string; dot?: boolean }) {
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

function vpnBadgeLabel(status: string): string {
  if (status === "connected") return tr("已连接", "Connected");
  if (status === "connecting") return tr("连接中", "Connecting");
  if (status === "error") return tr("连接失败", "Connection failed");
  return tr("未连接", "Not connected");
}

function PermissionHint() {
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

function Row(props: { label: string; value: string }) {
  return (
    <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "flex-start", gap: 8, width: "100%", maxWidth: "100%" }}>
      <Text class="text-muted-foreground" style={{ fontSize: 14, flexShrink: 0, maxWidth: "45%", lineHeight: 19 }}>{props.label}</Text>
      <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flex: 1, flexShrink: 1, textAlign: "right", lineHeight: 19 }}>
        {compactMiddle(props.value)}
      </Text>
    </View>
  );
}

function sectionIconTint(tone?: "primary" | "muted" | "danger"): string {
  if (tone === "danger") return token("destructive");
  if (tone === "muted") return token("muted-foreground");
  return token("primary");
}

function Section(props: { title: string; accessory?: any; children?: any; prominent?: boolean; icon?: any; iconTone?: "primary" | "muted" | "danger" }) {
  return (
    <View
      class="rounded-2xl border border-border bg-card"
      android={androidCard}
      style={{ padding: props.prominent ? (platform.desktop ? 16 : 18) : (platform.desktop ? 14 : 16), gap: 12, width: "100%", maxWidth: "100%", borderRadius: cardRadius }}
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

type ButtonTone = "primary" | "secondary" | "danger";

function buttonBackground(tone: ButtonTone): string {
  if (tone === "primary") return "bg-primary";
  if (tone === "danger") return "bg-destructive";
  return "border border-border bg-background";
}

function buttonText(tone: ButtonTone): string {
  if (tone === "primary") return "text-primary-foreground";
  if (tone === "danger") return "text-white";
  return "text-foreground";
}

function DisclosureSection(props: {
  title: string;
  subtitle?: string;
  open: boolean;
  onToggle: () => void;
  testID?: string;
  tone?: "default" | "danger";
  icon?: any;
  iconTone?: "primary" | "muted" | "danger";
  children?: any;
}) {
  return (
    <View
      class="rounded-2xl border border-border bg-card"
      android={androidCard}
      style={{ width: "100%", maxWidth: "100%", overflow: "hidden", borderRadius: cardRadius }}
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

function ListToggle(props: { expanded: boolean; total: number; onToggle: () => void; testID?: string }) {
  return (
    <PrimaryButton
      testID={props.testID}
      label={props.expanded ? tr("收起", "Show less") : tr(`显示全部（${props.total}）`, `Show all (${props.total})`)}
      onPress={props.onToggle}
    />
  );
}

function buttonSpinner(tone: ButtonTone): string {
  if (tone === "primary") return "border-primary-foreground/30 border-t-primary-foreground";
  if (tone === "danger") return "border-white/30 border-t-white";
  return "border-primary/30 border-t-primary";
}

function PrimaryButton(props: { label: string; onPress: () => void; disabled?: boolean; tone?: ButtonTone; testID?: string; large?: boolean; busy?: boolean; compact?: boolean }) {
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
        {props.busy ? (
          <View
            class={`animate-spin rounded-full border-2 ${buttonSpinner(props.tone ?? "secondary")}`}
            style={{ width: 14, height: 14, flexShrink: 0 }}
          />
        ) : null}
        <Text class={buttonText(props.tone ?? "secondary")} style={{ fontSize: platform.desktop ? (props.large ? 15 : 14) : (props.large ? 16 : 15), fontWeight: props.tone === "primary" || props.tone === "danger" ? "600" : "500", flexShrink: 1, textAlign: "center", lineHeight: platform.desktop ? 19 : 21 }}>{props.label}</Text>
      </View>
    </Button>
  );
}

function ConfirmPanel(props: {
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

function Field(props: {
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
        {props.clearable && props.value ? (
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

const current = computed(() => selectedServer());
const probeValue = computed(() => probe());
const connected = computed(() => vpn().status === "connected");
const vpnConnecting = computed(() => vpn().status === "connecting");
const vpnTransitioning = computed(() => vpn().status === "connecting" || vpn().status === "disconnecting");
const currentBusy = computed(() => busy() !== "");
function isBusyAction(key: string): boolean {
  return busy() === key;
}
const waitElapsed = computed(() => {
  const start = progressStart();
  if (!start) return 0;
  return Math.max(0, Math.floor((progressNow() - start) / 1000));
});
const waitPhase = computed(() => {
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
const vpnStatusText = computed(() => {
  const status = vpn().status;
  if (status === "connected") return tr("已连接", "Connected");
  if (status === "connecting") return tr("正在连接", "Connecting");
  if (status === "disconnected") return tr("未连接", "Not connected");
  return status;
});
const simpleResumable = computed(() => {
  if (wizardStep() !== "idle" && wizardStep() !== "created") return undefined;
  const list = servers();
  const byId =
    list.find((server) => server.id === wizardServerId() && !server.profile_fetched) ??
    list.find((server) => server.id === selected() && !server.profile_fetched);
  if (byId) return byId;
  return list.length === 1 && !list[0].profile_fetched ? list[0] : undefined;
});
const simpleReadyServer = computed(() => {
  const server =
    servers().find((item) => item.id === selected()) ??
    (servers().length === 1 ? servers()[0] : undefined);
  return server && server.profile_fetched ? server : undefined;
});
const tempDomainPreview = computed(() => {
  const host = wizardHost().trim() || simpleResumable()?.host?.trim() || "";
  return host ? `${host.replace(/\./g, "-")}.sslip.io` : "";
});
const wizardManagedName = computed(() => {
  const id = wizardServerId() || simpleResumable()?.id || "";
  return id && cloudManaged().some((item) => item.server === id) ? id : "";
});
function normalizeWizardDomain(value: string): string {
  return value.trim().toLowerCase().replace(/^\.+|\.+$/g, "");
}

function deriveWizardSubdomain(domain: string, zone: string): string {
  const cleanDomain = normalizeWizardDomain(domain);
  const cleanZone = normalizeWizardDomain(zone);
  if (!cleanZone) return cleanDomain;
  if (!cleanDomain || cleanDomain === cleanZone) return "";
  return cleanDomain.endsWith(`.${cleanZone}`)
    ? cleanDomain.slice(0, -(cleanZone.length + 1))
    : cleanDomain;
}

function normalizeWizardSubdomain(value: string, zone: string): string {
  let cleaned = value.trim().toLowerCase().replace(/^\.+|\.+$/g, "");
  const cleanZone = normalizeWizardDomain(zone);
  if (cleanZone && cleaned.endsWith(`.${cleanZone}`)) {
    cleaned = cleaned.slice(0, -(cleanZone.length + 1));
  }
  if (cleanZone && cleaned === cleanZone) return "";
  return cleaned;
}

function validWizardSubdomain(value: string): boolean {
  if (!value || value.length > 253) return false;
  return value.split(".").every(
    (label) => label.length >= 1 && label.length <= 63 && /^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$/.test(label),
  );
}

const wizardSubdomain = computed(() => deriveWizardSubdomain(wizardDomain(), wizardZone()));
const wizardSubdomainError = computed(() => {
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

const wizardDnsReady = computed(() => {
  if (dnsConfigured()) return true;
  if (oauthAvailable() && !wizardTokenFallback()) return false;
  return wizardDnsToken().trim() !== "";
});

function connectionProgressMessage(payload: VPN, fallbackId = ""): string {
  const id = payload.server ?? fallbackId;
  if (payload.status === "connected") {
    return id
      ? (english
          ? `Connected to ${id} (${payload.mode ?? hostMode()})`
          : `已连接到 ${id}（${payload.mode ?? hostMode()}）`)
      : tr("已连接，网络已就绪", "Connected. Your network is ready.");
  }
  if (payload.status === "error") {
    return tr("VPN 连接失败，请检查 VPN 权限或网络后重试。", "VPN connection failed. Check VPN permission or network and try again.");
  }
  if (payload.status === "disconnecting") return tr("正在断开 VPN…", "Disconnecting VPN…");
  return tr("正在启动 VPN 隧道…", "Starting the VPN tunnel…");
}

function applyConnectSnapshot(payload: VPN) {
  if (payload.status === "error" || payload.status === "connected") {
    vpn.set(payload);
    return;
  }
  if (vpn().status === "disconnected") vpn.set(payload);
}

function selectServer(id: string) {
  if (currentBusy() || selected() === id) return;
  selected.set(id);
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
}

function visibleServers() {
  const all = servers();
  if (serversExpanded() || all.length <= 4) return all;
  const active = all.find((server) => server.id === selected());
  const rest = all.filter((server) => server.id !== selected());
  return (active ? [active, ...rest] : rest).slice(0, 4);
}

function dnsTargetServer() {
  return servers().find((server) => server.id === selected()) ?? servers()[0];
}

function isTemporaryDomain(domain?: string | null): boolean {
  return (domain ?? "").trim().toLowerCase().endsWith(".sslip.io");
}

function tempDomainForTarget(): string {
  const server = dnsTargetServer();
  const candidates = [server?.host, dnsIp()];
  const ip = candidates.map((value) => (value ?? "").trim()).find((value) => /^\d+\.\d+\.\d+\.\d+$/.test(value));
  return ip ? `${ip.replace(/\./g, "-")}.sslip.io` : "";
}

function dnsHostOptions(): string[] {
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

function activeDnsDomain(): string {
  return (dnsTargetServer()?.domain ?? "").trim().toLowerCase();
}

function isActiveHostOption(host: string): boolean {
  const active = activeDnsDomain();
  return active !== "" && active === host.trim().toLowerCase();
}

function isSelectedHostOption(host: string): boolean {
  return dnsHost().trim().toLowerCase() === host.trim().toLowerCase();
}

function resetDnsNotice() {
  dnsPending.set(false);
  dnsNotice.set("");
  dnsNoticeError.set(false);
}

function selectDnsZone(domain: string) {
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

function selectDnsTarget(id: string) {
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

function cloudAccountPayload(): { account?: string } {
  return cloudAccountsEnabled() && cloudAccountId() ? { account: cloudAccountId() } : {};
}

function dnsAccountPayload(): { account?: string } {
  return dnsAccountsEnabled() && dnsAccountId() ? { account: dnsAccountId() } : {};
}

function selectedCloudAccountLabel(): string {
  return cloudAccounts().find((account) => account.id === cloudAccountId())?.label || "Vultr";
}

function selectedDnsAccountLabel(): string {
  return dnsAccounts().find((account) => account.id === dnsAccountId())?.label || "Cloudflare";
}

function cloudLogoutKey(): string {
  return cloudAccountsEnabled() && cloudAccountId() ? cloudAccountId() : "vultr";
}

function cloudLogoutButtonLabel(): string {
  const label = selectedCloudAccountLabel();
  const confirming = cloudLogoutConfirm() === cloudLogoutKey();
  if (label === "Vultr") {
    return confirming ? tr("确认退出 Vultr 账户", "Confirm Vultr sign out") : tr("退出 Vultr 账户", "Sign out of Vultr");
  }
  return confirming ? tr(`确认退出 ${label} 账户`, `Confirm ${label} sign out`) : tr(`退出 ${label} 账户`, `Sign out of ${label}`);
}

function dnsLogoutKey(): string {
  return dnsAccountsEnabled() && dnsAccountId() ? dnsAccountId() : "cloudflare";
}

function dnsLogoutButtonLabel(): string {
  const label = selectedDnsAccountLabel();
  const confirming = dnsLogoutConfirm() === dnsLogoutKey();
  if (label === "Cloudflare") {
    return confirming ? tr("确认断开 Cloudflare", "Confirm Cloudflare disconnect") : tr("断开 Cloudflare 连接", "Disconnect Cloudflare");
  }
  return confirming ? tr(`确认断开 ${label}`, `Confirm disconnect ${label}`) : tr(`断开 ${label} 连接`, `Disconnect ${label}`);
}

function accountOptionTitle(label: string, provider: string): string {
  const providerName = providerLabel(provider);
  const clean = (label ?? "").trim();
  if (!clean) return providerName;
  const lower = clean.toLowerCase();
  const providerLower = providerName.toLowerCase();
  if (lower === providerLower) return `${providerName} · ${tr("默认", "Default")}`;
  if (lower.startsWith(providerLower)) return clean;
  return `${clean} · ${providerName}`;
}

function nextAccountLabel(providerName: string, existing: { label: string }[]): string {
  const base = providerName === "vultr" ? "Vultr" : providerName === "cloudflare" ? "Cloudflare" : providerName;
  const used = new Set(existing.map((account) => account.label.trim().toLowerCase()));
  let n = 2;
  while (used.has(`${base} ${n}`.toLowerCase())) n += 1;
  return `${base} ${n}`;
}

function providerLabel(provider?: string | null): string {
  const value = (provider ?? "").trim().toLowerCase();
  if (value === "vultr") return "Vultr";
  if (value === "cloudflare") return "Cloudflare";
  return tr("手动 VPS", "Manual VPS");
}

function dnsCleanupSuffix(cleanup: ServersResult["dns_cleanup"]): string {
  if (!cleanup?.host) return "";
  if (cleanup.error) {
    return english
      ? ` Old DNS record cleanup failed for ${cleanup.host}: ${cleanup.error}`
      : `；旧域名 ${cleanup.host} 的 Cloudflare 记录清理失败：${cleanup.error}`;
  }
  return english
    ? ` Removed ${cleanup.removed ?? 0} old DNS record(s) for ${cleanup.host}.`
    : `；已清理旧域名 ${cleanup.host} 的 ${cleanup.removed ?? 0} 条 Cloudflare DNS 记录。`;
}

function phoneLandscape(): boolean {
  return !platform.desktop && windowSize().width > windowSize().height && windowSize().height < 540;
}

function topTabBar(): boolean {
  return !platform.desktop && (phoneLandscape() || windowSize().width >= 700);
}

function floatingTabs(): boolean {
  return !platform.desktop && !topTabBar();
}

function logServiceLabel(value: string): string {
  const found = LOG_SERVICE_OPTIONS.find(([option]) => option === value || (value === "deploy" && option === ""));
  return found?.[1] ?? value;
}

function SelectChevron() {
  return (
    <Image
      src={chevronDownIcon}
      accessible={false}
      style={{ width: 16, height: 16, flexShrink: 0, tintColor: token("muted-foreground") }}
    />
  );
}

function InlineNotice(props: { text: string; error?: boolean; testID?: string }) {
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

function ProgressCard(props: { active: boolean; title: string; phase: string; elapsed: number; testID?: string }) {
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
              label={props.elapsed > 0 ? (english ? `${props.elapsed}s` : `已等待 ${props.elapsed} 秒`) : tr("进行中", "In progress")}
            />
          </View>
          <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "500", lineHeight: 19 }}>{props.phase}</Text>
          <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
            {english
              ? `Waiting ${props.elapsed}s. This usually takes 1–3 minutes. Keep the app open and connected, and do not tap again or exit.`
              : `已等待 ${props.elapsed} 秒。通常需要 1–3 分钟，请保持应用在前台和网络连接，不要重复点击或退出。`}
          </Text>
        </View>
      ) : null}
    </>
  );
}

function Tabs(props: { variant: "desktop" | "landscape" | "floating" }) {
  const items = [
    ["connect", tr("连接", "Connect"), connectIcon],
    ["servers", tr("服务器", "Servers"), serversIcon],
    ["settings", tr("设置", "Settings"), settingsIcon],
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
  const activeClass = props.variant === "desktop" ? "bg-primary/10" : props.variant === "landscape" ? "bg-primary/15" : (isAndroid ? "bg-primary/15" : "bg-primary/10");
  return (
    <View
      {...responder.panHandlers}
      onLayout={(e) => { barWidth = e.bounds.width; }}
      style={{ flexDirection: "row", gap: props.variant === "desktop" ? 4 : 2, flex: 1, minWidth: 0, alignSelf: "stretch" }}
    >
      {items.map(([id, label, icon], index) => (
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
            minHeight: props.variant === "desktop" ? 32 : (isAndroid ? 48 : 44),
            flexDirection: props.variant === "desktop" ? "row" : "column",
            alignItems: "center",
            justifyContent: "center",
            gap: props.variant === "desktop" ? 6 : 2,
            paddingTop: props.variant === "desktop" ? 4 : (props.variant === "floating" ? 5 : 3),
            paddingBottom: props.variant === "desktop" ? 4 : (props.variant === "floating" ? 5 : 3),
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
              width: props.variant === "desktop" ? 16 : (props.variant === "landscape" ? 18 : 20),
              height: props.variant === "desktop" ? 16 : (props.variant === "landscape" ? 18 : 20),
              tintColor: tab() === id ? token("primary") : token("muted-foreground"),
            }}
          />
          <Text
            class={tab() === id ? "text-primary" : "text-muted-foreground"}
            style={{ fontSize: props.variant === "desktop" ? 13 : 11, fontWeight: tab() === id ? "700" : "500", lineHeight: props.variant === "desktop" ? 16 : 13 }}
          >
            {label}
          </Text>
        </View>
      ))}
    </View>
  );
}
function AppHeader(props: { layout: "desktop" | "embedded" }) {
  if (props.layout === "desktop") {
    return (
      <View
        class="border-b border-border"
        style={{ paddingLeft: 28, paddingRight: 28, paddingTop: 12, paddingBottom: 10, gap: 8 }}
      >
        <View style={{ flexDirection: "row", alignItems: "center", gap: 8, flexWrap: "wrap", minHeight: 34 }}>
          <Text class="text-foreground" style={{ fontSize: 22, fontWeight: "700" }}>EasyNet</Text>
          <Badge
            testID="vpn-status-badge"
            dot
            label={vpnBadgeLabel(vpn().status)}
            tone={vpn().status === "connected" ? "success" : vpn().status === "error" ? "danger" : vpn().status === "connecting" ? "info" : "muted"}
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
        <Text class="text-foreground" style={{ fontSize: 22, fontWeight: "700" }}>EasyNet</Text>
        <Badge
          testID="vpn-status-badge"
          dot
          label={vpnBadgeLabel(vpn().status)}
          tone={vpn().status === "connected" ? "success" : vpn().status === "error" ? "danger" : vpn().status === "connecting" ? "info" : "muted"}
        />
      </View>
    </View>
  );
}

function LandscapeBar() {
  return (
    <View
      testID="landscape-bar"
      style={{
        paddingTop: "env(safe-area-inset-top)",
        paddingLeft: "env(safe-area-inset-left)",
        paddingRight: "env(safe-area-inset-right)",
      }}
    >
      <View style={{ width: "100%", alignItems: "center", paddingLeft: 10, paddingRight: 10, paddingTop: 4, paddingBottom: 4 }}>
        <View
          class="border border-border/50 bg-background/35"
          ios={{ backdropMaterial: "thick" }}
          style={{
            width: "100%",
            maxWidth: 760,
            flexDirection: "row",
            alignItems: "center",
            gap: 8,
            paddingLeft: 12,
            paddingRight: 4,
            paddingTop: 2,
            paddingBottom: 2,
            borderRadius: 999,
            backdropFilter: "blur(24px)",
            backgroundImage: "linear-gradient(180deg, rgba(255,255,255,0.16) 0%, rgba(255,255,255,0.03) 48%, rgba(255,255,255,0.08) 100%)",
            glassEffect: "regular interactive",
            boxShadow: "0 6px 24px rgba(0,0,0,0.18), inset 0 1px 0 rgba(255,255,255,0.24)",
          }}
        >
          <Text class="text-foreground" style={{ fontSize: 16, fontWeight: "700" }}>EasyNet</Text>
          <Badge
            testID="vpn-status-badge"
            dot
            label={vpnBadgeLabel(vpn().status)}
            tone={vpn().status === "connected" ? "success" : vpn().status === "error" ? "danger" : vpn().status === "connecting" ? "info" : "muted"}
          />
          <View style={{ flexDirection: "row", gap: 2, flexGrow: 1, flexShrink: 1, flexBasis: 0, maxWidth: 440, marginLeft: "auto" }}>
            <Tabs variant="landscape" />
          </View>
        </View>
      </View>
    </View>
  );
}

function FloatingTabBar() {
  return (
    <View
      testID="floating-tab-bar"
      style={{
        width: "100%",
        alignItems: "center",
        paddingBottom: "env(safe-area-inset-bottom)",
        paddingLeft: "env(safe-area-inset-left)",
        paddingRight: "env(safe-area-inset-right)",
      }}
    >
      <View style={{ width: "100%", alignItems: "center", paddingLeft: 16, paddingRight: 16, paddingBottom: 8 }}>
        <View
          class="border border-border/50 bg-background/35"
          ios={{ backdropMaterial: "thick" }}
          style={{
            width: "100%",
            maxWidth: 360,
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
    </View>
  );
}

function subscriptionFormatLabel(format: string): string {
  if (format === "uri") return tr("URI 订阅", "URI subscription");
  if (format === "clash") return tr("Clash / Mihomo", "Clash / Mihomo");
  if (format === "singbox") return tr("sing-box", "sing-box");
  return format;
}

function subscriptionFormatHint(format: string): string {
  if (format === "uri") return tr("适用于 Shadowrocket / v2rayN / v2rayNG", "For Shadowrocket / v2rayN / v2rayNG");
  if (format === "clash") return tr("适用于 Clash Verge Rev / Mihomo", "For Clash Verge Rev / Mihomo");
  if (format === "singbox") return tr("适用于 sing-box / 卡片机 / 无界面客户端", "For sing-box / embedded / headless clients");
  return "";
}

type QrRun = { margin: number; length: number };

function qrRows(qr: QrMatrix): boolean[][] {
  const rows: boolean[][] = Array.from({ length: qr.width }, () =>
    Array.from({ length: qr.width }, () => false),
  );
  qr.lines.forEach((line, lineIndex) => {
    const chars = Array.from(line);
    chars.forEach((char, x) => {
      const top = char === "█" || char === "▀";
      const bottom = char === "█" || char === "▄";
      if (lineIndex * 2 < qr.width) rows[lineIndex * 2][x] = top;
      if (lineIndex * 2 + 1 < qr.width) rows[lineIndex * 2 + 1][x] = bottom;
    });
  });
  return rows;
}

function qrDarkRuns(row: boolean[]): QrRun[] {
  const runs: QrRun[] = [];
  let previousEnd = 0;
  let index = 0;
  while (index < row.length) {
    while (index < row.length && !row[index]) index += 1;
    if (index >= row.length) break;
    const start = index;
    while (index < row.length && row[index]) index += 1;
    runs.push({ margin: start - previousEnd, length: index - start });
    previousEnd = index;
  }
  return runs;
}

const qrRunCache = new Map<string, QrRun[][]>();
const QR_RUN_CACHE_LIMIT = 8;

function qrRowRuns(qr: QrMatrix): QrRun[][] {
  const key = `${qr.width}:${qr.lines.join("|")}`;
  const cached = qrRunCache.get(key);
  if (cached) return cached;
  const runs = qrRows(qr).map(qrDarkRuns);
  if (qrRunCache.size >= QR_RUN_CACHE_LIMIT) {
    const oldest = qrRunCache.keys().next().value;
    if (oldest !== undefined) qrRunCache.delete(oldest);
  }
  qrRunCache.set(key, runs);
  return runs;
}

function QrMatrixView(props: { qr: QrMatrix; testID?: string }) {
  const cell = Math.max(3, Math.min(6, Math.floor(176 / Math.max(props.qr.width, 1))));
  const pixels = cell * props.qr.width;
  return (
    <View testID={props.testID} style={{ alignItems: "center", gap: 8 }}>
      <View
        style={{
          backgroundColor: "#FFFFFF",
          padding: 12,
          borderRadius: 18,
          borderWidth: 1,
          borderColor: token("border"),
          boxShadow: "0 4px 18px rgba(0,0,0,0.10)",
        }}
      >
        <View accessible={false} style={{ width: pixels, height: pixels, backgroundColor: "#FFFFFF" }}>
          {qrRowRuns(props.qr).map((runs) => (
            <View style={{ flexDirection: "row", width: pixels, height: cell, backgroundColor: "#FFFFFF" }}>
              {runs.map((run) => (
                <View
                  style={{
                    marginLeft: run.margin * cell,
                    width: run.length * cell,
                    height: cell,
                    backgroundColor: "#0B1220",
                  }}
                />
              ))}
            </View>
          ))}
        </View>
      </View>
      <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
        {tr("使用对应客户端扫描二维码", "Scan with the matching client")}
      </Text>
    </View>
  );
}

function profileRiskLabel(risk: string): string {
  if (risk === "recommended") return tr("推荐", "Recommended");
  if (risk === "caution") return tr("谨慎", "Caution");
  if (risk === "unsafe") return tr("不安全", "Unsafe");
  return tr("不支持", "Unsupported");
}

function profileRiskTone(risk: string): "success" | "info" | "danger" | "muted" {
  if (risk === "recommended") return "success";
  if (risk === "caution") return "info";
  if (risk === "unsafe") return "danger";
  return "muted";
}

function profileRiskReason(node: ProfileNode): string {
  if (node.risk === "caution" && node.protocol === "shadowsocks") {
    return tr(
      "Shadowsocks 2022 加密安全，但抗 DPI/主动探测能力弱于 TLS/QUIC，不建议在严格审查网络使用",
      "Shadowsocks 2022 is cryptographically sound, but its anti-DPI/active-probing resistance is weaker than TLS/QUIC; avoid on heavily filtered networks.",
    );
  }
  return node.risk_reason;
}

function profileFormatLabel(format: string): string {
  if (format === "singbox") return "sing-box";
  if (format === "clash") return "Clash";
  if (format === "uri") return "URI";
  return format;
}

function App() {
  const addServer = () =>
    run("add", async () => {
      const port = Number(newPort());
      if (!Number.isInteger(port) || port < 1 || port > 65535) {
        throw new Error("port must be 1-65535");
      }
      const result = await host.call<ServersResult>(
        "server.add",
        { id: newName(), host: newHost(), port, user: newUser() },
        { timeout: 15000 },
      );
      applyServers(result);
      selected.set(newName());
      newName.set("");
      newHost.set("");
      let generated = false;
      if (!sshConfigured()) {
        try {
          const key = await host.call<{ public_key?: string }>("ssh.generate_key", null, { timeout: 15000 });
          sshPublicKey.set(key.public_key ?? "");
          await refreshSsh();
          generated = true;
        } catch {
          generated = false;
        }
      }
      serverNoticeError.set(false);
      serverNotice.set(
        generated
          ? tr("服务器已添加；已自动生成 SSH 密钥，将公钥加入 VPS 即可", "Server added; generated an SSH key — add its public key to the VPS")
          : tr("服务器已添加", "Server added"),
      );
    });

  const removeServer = (id: string) =>
    run("remove", async () => {
      const result = await host.call<ServersResult>("server.remove", { id }, { timeout: 15000 });
      applyServers(result);
      probe.set(null);
      findings.set([]);
      serverNoticeError.set(false);
      serverNotice.set(tr("服务器已从本机列表移除", "Server removed from this device"));
    });

  const setDiagnosticsNotice = (text: string, isError = false) => {
    diagnosticsNotice.set(text);
    diagnosticsNoticeError.set(isError);
  };
  const diagnosticError = (text: string) => setDiagnosticsNotice(text, true);

  const probeServer = (id: string) => {
    setDiagnosticsNotice("");
    return run("probe", async () => {
      const result = await host.call<ProbeResult>("server.probe", { id }, { timeout: 0 });
      probe.set(result);
      setDiagnosticsNotice(result.trust === "trusted" ? tr("主机密钥已信任", "Host key is already trusted") : tr("已获取主机密钥", "Host key fetched"));
    }, diagnosticError);
  };

  const trustServer = (id: string) => {
    const currentProbe = probe();
    if (!currentProbe || currentProbe.id !== id) {
      setDiagnosticsNotice(tr("请先探测主机密钥", "Probe the host key first"), true);
      return;
    }
    setDiagnosticsNotice("");
    return run("trust", async () => {
      const result = await host.call<ServersResult>(
        "server.trust",
        { id, fingerprint: currentProbe.fingerprint },
        { timeout: 0 },
      );
      applyServers(result);
      const refreshed = await host.call<ProbeResult>("server.probe", { id }, { timeout: 0 });
      probe.set(refreshed);
      setDiagnosticsNotice(localizeMessage(result.message ?? tr("主机密钥已信任", "Host key trusted")));
    }, diagnosticError);
  };

  const checkServer = (id: string) => {
    setDiagnosticsNotice("");
    return run("check", async () => {
      const result = await host.call<CheckResult>("server.check", { id }, { timeout: 0 });
      findings.set(result.findings);
      if (result.blocking) {
        setDiagnosticsNotice(tr("预检查未通过：存在阻塞项", "Preflight failed: blocking issues found"), true);
      } else {
        setDiagnosticsNotice(tr("预检查通过，可以部署", "Preflight passed; ready to deploy"));
      }
    }, diagnosticError);
  };

  const fetchProfile = (id: string) => {
    setDiagnosticsNotice("");
    return run("fetch", async () => {
      const result = await host.call<ServersResult>("profile.fetch", { id }, { timeout: 0 });
      applyServers(result);
      appendLog(result.message ? `${result.message}\n` : "");
      setDiagnosticsNotice(localizeMessage(result.message ?? tr("已获取客户端配置", "Client profile fetched")));
    }, diagnosticError);
  };

  const loadSubscriptionLinks = (id: string) =>
    run("subscription-links", async () => {
      subscriptionQr.set("");
      const result = await host.call<SubscriptionLinksResult>(
        "subscription.server_links",
        { id },
        { timeout: 30000 },
      );
      const links = result.links ?? [];
      subscriptionLinks.set(links);
      subscriptionNoticeError.set(false);
      subscriptionNotice.set(
        links.length > 0
          ? tr("订阅链接已加载", "Subscription links loaded")
          : tr("没有可用的订阅链接", "No subscription links available"),
      );
    }, (text) => {
      subscriptionNotice.set(text);
      subscriptionNoticeError.set(true);
    });

  const copySubscriptionLink = (link: SubscriptionLink) =>
    run("clipboard-write", async () => {
      await host.call("clipboard.write", { text: link.url }, { timeout: 15000 });
      subscriptionNoticeError.set(false);
      subscriptionNotice.set("");
      subscriptionCopied.set(link.format);
      if (subscriptionCopiedTimer !== undefined) clearTimeout(subscriptionCopiedTimer);
      subscriptionCopiedTimer = setTimeout(() => {
        if (subscriptionCopied() === link.format) subscriptionCopied.set("");
      }, 1800);
    }, (text) => {
      subscriptionNotice.set(text);
      subscriptionNoticeError.set(true);
      subscriptionCopied.set("");
    });

  const deployServer = (id: string) =>
    run("deploy", async () => {
      const server = servers().find((item) => item.id === id);
      const domain = (server?.domain ?? "").trim();
      if (!domain) {
        throw new Error(tr("当前服务器还没有生效域名，请先在连接页或设置 → 域名解析中完成域名配置", "This server has no active domain yet. Configure a domain from Connect or Settings → DNS first."));
      }
      log.set("");
      const result = await host.call<ServersResult>(
        "deploy.quick",
        { id, domain, profile: "balanced", source: sourcePath() },
        { timeout: 0 },
      );
      applyServers(result);
      appendLog(result.log ?? "");
      deployNoticeError.set(false);
      deployNotice.set(localizeMessage(result.message ?? "deployed"));
    });

  const statusServer = (id: string) =>
    run("status", async () => {
      const result = await host.call<TextResult>("server.status", { id }, { timeout: 0 });
      log.set(result.text);
      logsOpen.set(true);
      setDiagnosticsNotice(tr("服务状态已加载，见下方日志", "Service status loaded — see Logs below"));
    }, diagnosticError);

  const logsServer = (id: string) =>
    run("logs", async () => {
      log.set("");
      logsNotice.set("");
      logsNoticeError.set(false);
      const result = await host.call<TextResult>(
        "server.logs",
        { id, service: logService() },
        { timeout: 0 },
      );
      log.set(result.text);
    });

  const connect = (id: string) =>
    run("connect", async () => {
      connectNoticeError.set(false);
      connectNotice.set(tr("正在启动 VPN 隧道…", "Starting the VPN tunnel…"));
      const payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
      applyConnectSnapshot(payload);
      connectNoticeError.set(payload.status === "error");
      connectNotice.set(connectionProgressMessage(payload, id));
    });

  const disconnect = () =>
    run("disconnect", async () => {
      const payload = await host.call<VPN>("vpn.disconnect", null, { timeout: 15000 });
      vpn.set(payload);
      connectNoticeError.set(false);
      connectNotice.set(tr("已断开连接", "Disconnected"));
    });

  const toggleVpn = () => {
    if (vpnTransitioning()) return;
    if (connected()) {
      void disconnect();
      return;
    }
    const server = current();
    if (server) void connect(server.id);
  };

  const setProfileError = (text: string) => {
    profilesNotice.set(text);
    profilesNoticeError.set(true);
  };

  const importProfileRequest = async (url: string) => {
    const result = await host.call<ProfilesResult>("profiles.import", { url }, { timeout: 0 });
    importedProfiles.set(result.profiles ?? importedProfiles());
    profileNoticeTarget.set("");
    profilesNoticeError.set(false);
    profilesNotice.set(result.message ?? tr("订阅已导入", "Subscription imported"));
  };

  const importProfile = (overrideUrl?: string) =>
    run("profile-import", async () => {
      const url = (overrideUrl ?? profileUrl()).trim();
      if (!url) throw new Error(tr("请输入订阅链接", "Enter a subscription URL"));
      await importProfileRequest(url);
      profileUrl.set("");
    }, setProfileError);

  const scanProfile = () =>
    run("profile-scan", async () => {
      const scanned = await host.call<{ text?: string }>("qr.scan", null, { timeout: 0 });
      const text = (scanned.text ?? "").trim();
      if (!/^(https:|sub:)\/\//i.test(text)) {
        throw new Error(tr("二维码内容不是 HTTPS 或 sub:// 订阅链接", "The QR code is not an HTTPS or sub:// subscription URL"));
      }
      profileUrl.set(text);
      await importProfileRequest(text);
      profileUrl.set("");
    }, setProfileError);

  const connectProfile = (id: string) => {
    profileNoticeTarget.set(id);
    return run("connect", async () => {
      profilesNoticeError.set(false);
      profilesNotice.set(tr("正在启动 VPN 隧道…", "Starting the VPN tunnel…"));
      const payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
      applyConnectSnapshot(payload);
      profilesNoticeError.set(payload.status === "error");
      profilesNotice.set(connectionProgressMessage(payload, id));
    }, setProfileError);
  };

  const disconnectProfile = () => {
    const target = vpn().server ?? "";
    profileNoticeTarget.set(target);
    return run("disconnect", async () => {
      const payload = await host.call<VPN>("vpn.disconnect", null, { timeout: 15000 });
      vpn.set(payload);
      profilesNoticeError.set(false);
      profilesNotice.set(tr("已断开连接", "Disconnected"));
    }, setProfileError);
  };

  const refreshProfile = (id: string) => {
    profileNoticeTarget.set(id);
    return run("profile-refresh", async () => {
      const result = await host.call<ProfilesResult>("profiles.refresh", { id }, { timeout: 0 });
      importedProfiles.set(result.profiles ?? importedProfiles());
      profilesNoticeError.set(false);
      profilesNotice.set(result.message ?? tr("订阅已刷新", "Subscription refreshed"));
    }, setProfileError);
  };

  const selectProfileNode = (id: string, nodeId: string) => {
    profileNoticeTarget.set(id);
    return run("profile-select", async () => {
      const result = await host.call<ProfilesResult>(
        "profiles.select_node",
        { id, node_id: nodeId },
        { timeout: 15000 },
      );
      importedProfiles.set(result.profiles ?? importedProfiles());
      profilesNoticeError.set(false);
      profilesNotice.set(result.message ?? tr("节点已切换", "Node selected"));
    }, setProfileError);
  };

  const deleteProfile = (id: string) => {
    profileNoticeTarget.set(id);
    return run("profile-delete", async () => {
      const result = await host.call<ProfilesResult>("profiles.delete", { id }, { timeout: 15000 });
      importedProfiles.set(result.profiles ?? importedProfiles());
      profileDeleteConfirm.set("");
      profileNoticeTarget.set("");
      profileExportCopied.set("");
      profileUrl.set("");
      if (profileExportId() === id) {
        profileExportId.set("");
        profileExport.set(null);
      }
      profilesNoticeError.set(false);
      profilesNotice.set(result.message ?? tr("订阅已删除", "Subscription deleted"));
    }, setProfileError);
  };

  const toggleProfileExport = (profile: ImportedProfile) => {
    profileNoticeTarget.set(profile.id);
    return run("profile-export", async () => {
      if (profileExportId() === profile.id) {
        profileExportId.set("");
        profileExport.set(null);
        return;
      }
      const result = await host.call<ProfileExportResult>(
        "profiles.export",
        { id: profile.id },
        { timeout: 15000 },
      );
      const link = result.links?.[0] ?? null;
      profileExport.set(link);
      profileExportId.set(link ? profile.id : "");
      profilesNoticeError.set(false);
      profilesNotice.set(link ? tr("已生成订阅链接与二维码", "Subscription link and QR ready") : "");
    }, setProfileError);
  };

  const copyProfileExport = (profileId: string, link: SubscriptionLink) => {
    profileNoticeTarget.set(profileId);
    return run("clipboard-write", async () => {
      await host.call("clipboard.write", { text: link.url }, { timeout: 15000 });
      profilesNoticeError.set(false);
      profilesNotice.set("");
      profileExportCopied.set(profileId);
      if (profileExportCopiedTimer !== undefined) clearTimeout(profileExportCopiedTimer);
      profileExportCopiedTimer = setTimeout(() => {
        if (profileExportCopied() === profileId) profileExportCopied.set("");
      }, 1800);
    }, (text) => {
      profileExportCopied.set("");
      setProfileError(text);
    });
  };

  const generateSshKey = () =>
    run("ssh-generate", async () => {
      const result = await host.call<{ configured?: boolean; public_key?: string; message?: string }>(
        "ssh.generate_key",
        null,
        { timeout: 15000 },
      );
      await refreshSsh();
      sshPublicKey.set(result.public_key ?? "");
      sshNoticeError.set(false);
      sshNotice.set(localizeMessage(result.message ?? tr("SSH 密钥已生成（仅本机保存，mode 600）", "SSH key generated (local only, mode 600)")));
    });

  const removeSshKey = () =>
    run("ssh-remove", async () => {
      const result = await host.call<SshResult>("ssh.remove_key", null, { timeout: 15000 });
      sshPublicKey.set("");
      await refreshSsh();
      sshNoticeError.set(false);
      sshNotice.set(localizeMessage(result.message ?? tr("SSH 私钥已删除", "SSH private key deleted")));
    });

  const saveCloudKey = () =>
    run("cloud-key", async () => {
      if (!cloudKey().trim()) throw new Error(tr("请输入 Vultr API Key", "Enter your Vultr API Key"));
      const adding = cloudAccountsEnabled() && cloudAddOpen();
      const payload: Record<string, unknown> = { provider: cloudProvider(), key: cloudKey() };
      if (adding) {
        payload.label = nextAccountLabel(cloudProvider(), cloudAccounts());
      } else if (cloudAccountsEnabled() && cloudAccountId()) {
        payload.account = cloudAccountId();
      }
      const result = await host.call<SshResult & { account?: string }>("cloud.auth", payload, { timeout: 15000 });
      cloudKey.set("");
      const wasAdding = adding;
      cloudAddOpen.set(false);
      if (wasAdding) {
        cloudPlans.set([]);
        cloudPending.set(null);
      }
      await refreshCloud(result.account);
      await refreshBilling();
      cloudAccountNoticeError.set(false);
      cloudAccountNotice.set(result.message ?? tr("Vultr API Key 已保存", "Vultr API Key saved"));
    });

  const logoutCloud = () =>
    run("cloud-logout", async () => {
      const accountId = cloudAccountsEnabled() ? cloudAccountId() : "";
      const confirmKey = accountId || "vultr";
      const label = selectedCloudAccountLabel();
      if (cloudLogoutConfirm() !== confirmKey) {
        cloudLogoutConfirm.set(confirmKey);
        cloudManagedNoticeError.set(false);
        cloudManagedNotice.set("");
        return;
      }
      cloudLogoutConfirm.set("");
      const payload: Record<string, unknown> = { provider: cloudProvider() };
      if (accountId) payload.account = accountId;
      const result = await host.call<{ configured?: boolean }>("cloud.logout", payload, { timeout: 15000 });
      cloudPlans.set([]);
      cloudPending.set(null);
      await refreshCloud();
      if (cloudConfigured()) await refreshBilling();
      if (!cloudConfigured()) {
        cloudManaged.set([]);
        cloudKey.set("");
        cloudDestroyConfirm.set("");
        billing.set(null);
        billingError.set("");
        billingSyncedAt.set(0);
      }
      const loggedOutText = result.configured
        ? tr("本机 Key 已移除，但环境变量中的 Vultr Key 仍生效", "Local key removed, but an environment Vultr key is still active")
        : label === "Vultr"
          ? tr("已退出 Vultr 账户（仅移除本机 Key，云端实例不受影响）", "Signed out of Vultr (local key removed; cloud instances are unchanged)")
          : tr(`已退出 ${label} 账户（仅移除本机 Key，云端实例不受影响）`, `Signed out of ${label} (local key removed; cloud instances are unchanged)`);
      cloudManagedNoticeError.set(false);
      cloudManagedNotice.set(loggedOutText);
      if (!cloudConfigured()) {
        cloudAccountNoticeError.set(false);
        cloudAccountNotice.set(loggedOutText);
      }
    });

  const logoutDns = () =>
    run("dns-logout", async () => {
      const accountId = dnsAccountsEnabled() ? dnsAccountId() : "";
      const confirmKey = accountId || "cloudflare";
      const label = selectedDnsAccountLabel();
      if (dnsLogoutConfirm() !== confirmKey) {
        dnsLogoutConfirm.set(confirmKey);
        dnsAccountNoticeError.set(false);
        dnsAccountNotice.set("");
        return;
      }
      dnsLogoutConfirm.set("");
      const payload = accountId ? { account: accountId } : null;
      await host.call<DnsStatus>("dns.logout", payload, { timeout: 15000 });
      dnsDomain.set("");
      dnsToken.set("");
      dnsHost.set("");
      dnsIp.set("");
      dnsPending.set(null);
      dnsLogoutConfirm.set("");
      dnsTokenFallback.set(false);
      dnsAddOpen.set(false);
      await refreshDns();
      dnsAccountNoticeError.set(false);
      dnsAccountNotice.set(
        label === "Cloudflare"
          ? tr("已断开 Cloudflare 连接（仅移除本机配置，不删除 DNS 记录）", "Disconnected Cloudflare (local settings removed; DNS records unchanged)")
          : tr(`已断开 ${label} 连接（仅移除本机配置，不删除 DNS 记录）`, `Disconnected ${label} (local settings removed; DNS records unchanged)`),
      );
    });

  const selectCloudPlan = (plan: CloudPlan) => {
    const locations = plan.locations ?? [];
    const preferred = ["sgp", "nrt", "hnd", "syd", "lax", "ewr"].find((region) => locations.includes(region)) ?? locations[0] ?? "ewr";
    cloudPlan.set(plan.id);
    cloudRegion.set(preferred);
    cloudPending.set(plan);
  };

  const selectCloudAccount = (id: string) => {
    if (!id || id === cloudAccountId()) return;
    cloudAccountId.set(id);
    cloudManaged.set([]);
    cloudPlans.set([]);
    cloudPending.set(null);
    cloudAccountNotice.set("");
    cloudAccountNoticeError.set(false);
    cloudManagedNotice.set("");
    cloudManagedNoticeError.set(false);
    cloudDestroyNotice.set("");
    cloudDestroyNoticeError.set(false);
    cloudDestroyTarget.set("");
    void refreshCloud(id).then(() => refreshBilling());
  };

  const selectDnsAccount = (id: string) => {
    if (!id || id === dnsAccountId()) return;
    resetDnsNotice();
    dnsPending.set(null);
    void refreshDns(id);
  };

  const loadCloudPlans = () =>
    run("cloud-plans", async () => {
      cloudNotice.set("");
      cloudNoticeError.set(false);
      try {
        const result = await host.call<CloudPlansResult>(
          "cloud.plans",
          { provider: cloudProvider(), ipv4: true, limit: 20, ...cloudAccountPayload() },
          { timeout: 30000 },
        );
        const plans = result.plans ?? [];
        cloudPlans.set(plans);
        if (plans.length > 0) selectCloudPlan(plans[0]);
        cloudNotice.set(english ? `Loaded ${plans.length} plans` : `已加载 ${plans.length} 个可用套餐`);
      } catch (err) {
        const text = friendlyError(err);
        cloudNotice.set(text);
        cloudNoticeError.set(true);
        throw err;
      }
    });

  const createCloud = () =>
    run("cloud-create", async () => {
      const plan = cloudPending();
      if (!plan) throw new Error(tr("请先查询并确认价格", "Check and confirm the price first"));
      if (!cloudName().trim()) throw new Error(tr("请输入服务器名", "Enter a server name"));
      const result = await host.call<CloudResult>(
        "cloud.create",
        {
          id: cloudName().trim(),
          provider: cloudProvider(),
          ...cloudAccountPayload(),
          plan: plan.id,
          region: cloudRegion().trim(),
          os_name: cloudOs().trim(),
          label: cloudLabel().trim() || cloudName().trim(),
          public_key: cloudPublicKey().trim() || undefined,
          dns_host: dnsConfigured() && dnsHost().trim() ? dnsHost().trim() : undefined,
          confirmed: true,
          source: sourcePath(),
        },
        { timeout: 0 },
      );
      applyServers(result);
      appendLog(result.log ?? "");
      cloudPending.set(null);
      cloudNoticeError.set(false);
      cloudNotice.set(result.message ?? tr("BYOC 实例已创建", "BYOC instance created"));
      await refreshCloud();
    });

  const destroyCloud = (name: string) =>
    run("cloud-destroy", async () => {
      if (cloudDestroyConfirm() !== name) {
        cloudDestroyConfirm.set(name);
        cloudDestroyTarget.set(name);
        cloudDestroyNoticeError.set(false);
        cloudDestroyNotice.set("");
        return;
      }
      cloudDestroyConfirm.set("");
      cloudDestroyTarget.set(name);
      cloudDestroyNoticeError.set(false);
      cloudDestroyNotice.set("");
      const result = await host.call<SshResult>("cloud.destroy", { id: name, confirmed: true }, { timeout: 60000 });
      await Promise.all([refreshCloud(), refresh()]);
      cloudDestroyNotice.set("");
      cloudDestroyTarget.set("");
      cloudManagedNoticeError.set(false);
      cloudManagedNotice.set(result.message ?? tr("实例销毁请求已提交", "Instance destroy request submitted"));
    }, (text) => {
      cloudDestroyTarget.set(name);
      cloudDestroyNoticeError.set(true);
      cloudDestroyNotice.set(text);
    });

  const saveDnsConfig = (newAccount = false) =>
    run("dns-auth", async () => {
      if (!dnsToken().trim()) throw new Error(tr("请输入 Cloudflare API Token", "Enter a Cloudflare API Token"));
      const payload: Record<string, unknown> = { provider: dnsProvider(), token: dnsToken().trim() };
      if (newAccount && dnsAccountsEnabled()) {
        payload.label = nextAccountLabel(dnsProvider(), dnsAccounts());
      } else if (dnsAccountsEnabled() && dnsAccountId()) {
        payload.account = dnsAccountId();
      }
      const result = await host.call<DnsStatus>(
        "dns.auth",
        payload,
        { timeout: 30000 },
      );
      dnsToken.set("");
      dnsTokenFallback.set(false);
      dnsAddOpen.set(false);
      await refreshDns(result.account ?? undefined);
      dnsAccountNoticeError.set(false);
      dnsAccountNotice.set(result.message ?? tr("Cloudflare 已连接，域名已自动加载", "Cloudflare connected; zones loaded automatically"));
    });

  const prepareDns = () =>
    run("dns-prepare", async () => {
      const host = dnsHost().trim();
      const ip = dnsIp().trim();
      if (!host || !ip) {
        const text = !host
          ? tr("请先选择或填写主机名", "Choose or enter a hostname first")
          : tr("当前服务器缺少 IPv4，请展开下方“手动设置主机名 / IPv4”填写", "This server has no IPv4; expand \"Set hostname / IPv4 manually\" below and fill it in");
        dnsPending.set(false);
        dnsNotice.set(text);
        dnsNoticeError.set(true);
        return;
      }
      const text = english
        ? `Confirm setting A ${host} -> ${ip} (DNS-only; AAAA for this host will be removed)`
        : `请确认将 ${host} 的 A 记录设为 ${ip}（DNS-only，删除该主机 AAAA）`;
      dnsPending.set(true);
      dnsNotice.set(text);
      dnsNoticeError.set(false);
    });

  const applyDns = () =>
    run("dns-set", async () => {
      const domain = dnsHost().trim();
      const ip = dnsIp().trim();
      const id = selected() || dnsTargetServer()?.id || "";
      if (!id) {
        const text = tr("缺少目标服务器，无法重新部署", "No target server to redeploy");
        dnsNotice.set(text);
        dnsNoticeError.set(true);
        throw new Error(text);
      }
      let result: DnsResult;
      try {
        result = await host.call<DnsResult>(
          "dns.set",
          { host: domain, ip, server: id, confirmed: true, ...dnsAccountPayload() },
          { timeout: 30000 },
        );
      } catch (err) {
        const text = friendlyError(err);
        dnsNotice.set(text);
        dnsNoticeError.set(true);
        throw err;
      }
      dnsPending.set(false);
      const dnsText = localizeMessage(result.message ?? tr("DNS 已更新", "DNS updated"));
      const deploying = tr(`DNS 已更新（${dnsText}），等待解析生效后自动使用 ${domain} 重新部署服务器…`, `${dnsText}; waiting for DNS propagation, then redeploying with ${domain}…`);
      dnsNotice.set(deploying);
      dnsNoticeError.set(false);
      await delay(2500);
      try {
        const deployed = await host.call<ServersResult>(
          "deploy.quick",
          { id, domain, profile: "balanced", source: sourcePath() },
          { timeout: 0 },
        );
        applyServers(deployed);
        selected.set(id);
        appendLog(deployed.log ?? "");
        const done = tr(`DNS 已更新，并已使用新域名 ${domain} 完成重新部署；VPS 当前仅使用该域名。`, `${dnsText}; redeployed with ${domain}. This is now the only active server domain.`) + dnsCleanupSuffix(deployed.dns_cleanup);
        dnsNotice.set(done);
        dnsNoticeError.set(false);
      } catch (err) {
        const text = friendlyError(err);
        const failed = tr(`DNS 已更新，但使用新域名 ${domain} 重新部署失败：${text}。可重试，或回退到临时域名部署。`, `${dnsText}, but redeploying with ${domain} failed: ${text}. Retry, or fall back to the temporary domain.`);
        dnsNotice.set(failed);
        dnsNoticeError.set(true);
      }
    });

  const fallbackToTempDomain = () =>
    run("dns-fallback-temp", async () => {
      const server = dnsTargetServer();
      const id = selected() || server?.id || "";
      const temp = tempDomainForTarget();
      if (!id || !temp) {
        const text = tr("无法生成临时域名：当前服务器缺少 IPv4 地址", "Cannot build a temporary domain: the server has no IPv4 address");
        dnsNotice.set(text);
        dnsNoticeError.set(true);
        throw new Error(text);
      }
      if (isTemporaryDomain(server?.domain) && (server?.domain ?? "").trim().toLowerCase() === temp) {
        const text = tr(`当前已在使用临时域名 ${temp}，无需重复部署`, `Already serving temporary domain ${temp}; no redeploy needed`);
        dnsPending.set(false);
        dnsNotice.set(text);
        dnsNoticeError.set(false);
        return;
      }
      dnsPending.set(false);
      const starting = tr(`正在回退到临时域名 ${temp} 并重新部署服务器…`, `Falling back to temporary domain ${temp} and redeploying…`);
      dnsNotice.set(starting);
      dnsNoticeError.set(false);
      try {
        const deployed = await host.call<ServersResult>(
          "deploy.quick",
          { id, domain: temp, profile: "balanced", source: sourcePath() },
          { timeout: 0 },
        );
        applyServers(deployed);
        selected.set(id);
        appendLog(deployed.log ?? "");
        const done = tr(`已回退到临时域名 ${temp} 并完成部署；VPS 当前仅使用临时域名，自定义域名不再生效。`, `Fell back to temporary domain ${temp} and redeployed. Only the temporary domain is active on the server; the custom domain is no longer served.`) + dnsCleanupSuffix(deployed.dns_cleanup);
        dnsNotice.set(done);
        dnsNoticeError.set(false);
      } catch (err) {
        const text = friendlyError(err);
        const failed = tr(`回退到临时域名部署失败：${text}`, `Fallback deployment with the temporary domain failed: ${text}`);
        dnsNotice.set(failed);
        dnsNoticeError.set(true);
      }
    });

  const loadBackups = () =>
    run("backup-list", async () => {
      await refreshBackups(selected());
      backupNoticeError.set(false);
      backupNotice.set(english ? `Loaded ${backups().length} backups` : `已加载 ${backups().length} 个备份`);
    });

  const createBackup = () =>
    run("backup-create", async () => {
      const id = selected();
      if (!id) throw new Error(tr("请选择服务器", "Select a server"));
      const result = await host.call<SshResult>("backup.create", { id }, { timeout: 0 });
      await refreshBackups(id);
      backupNoticeError.set(false);
      backupNotice.set(result.message ?? tr("备份完成", "Backup completed"));
    });

  const restoreBackup = () =>
    run("backup-restore", async () => {
      const id = selected();
      if (!id) throw new Error(tr("请选择目标服务器", "Select a target server"));
      const sourceServer = id;
      const archive = "latest";
      if (!backupPending()) {
        backupPending.set(true);
        backupRestoreNoticeError.set(false);
        backupRestoreNotice.set("");
        return;
      }
      backupPending.set(false);
      backupRestoreNotice.set("");
      const result = await host.call<CloudResult>(
        "backup.restore",
        {
          id,
          backup_server: sourceServer,
          archive,
          source: sourcePath(),
          confirmed: true,
        },
        { timeout: 0 },
      );
      applyServers(result);
      appendLog(result.log ?? "");
      await refreshBackups(id);
      backupRestoreNoticeError.set(false);
      backupRestoreNotice.set(result.message ?? tr("恢复完成", "Restore completed"));
    }, (text) => {
      backupRestoreNoticeError.set(true);
      backupRestoreNotice.set(text);
    });

  const prepareWizard = () =>
    run("wizard-price", async () => {
      if (!cloudConfigured()) {
        if (!cloudKey().trim()) throw new Error(tr("请输入 Vultr API Key", "Enter your Vultr API Key"));
        await host.call<SshResult>(
          "cloud.auth",
          { provider: "vultr", key: cloudKey().trim() },
          { timeout: 15000 },
        );
        cloudKey.set("");
        await refreshCloud();
      }
      let list = cloudPlans();
      if (list.length === 0) {
        const result = await host.call<CloudPlansResult>(
          "cloud.plans",
          { provider: cloudProvider(), ipv4: true, limit: 100, ...cloudAccountPayload() },
          { timeout: 30000 },
        );
        list = result.plans ?? [];
        cloudPlans.set(list);
      }
      const plan = list.find((item) => item.id === "vc2-1c-0.5gb") ?? list[0];
      if (!plan) throw new Error(tr("Vultr 暂无可用的 IPv4 套餐，请检查 API Key 或账户", "No Vultr IPv4 plans are available. Check your API key or account."));
      const region =
        ["sgp", "nrt", "lax", "ewr"].find((item) => plan.locations.includes(item)) ??
        plan.locations[0];
      if (!region) throw new Error(tr("该套餐没有可用地区", "This plan has no available regions"));
      wizardPlan.set(plan);
      wizardRegion.set(region);
      connectNoticeError.set(false);
      connectNotice.set(english ? `Recommended: ${plan.id} · ${region} · $${plan.monthly_usd.toFixed(2)}/month. Nothing is created until you confirm.` : `推荐套餐 ${plan.id} · ${region} · $${plan.monthly_usd.toFixed(2)}/月，确认后才会创建`);
    });

  const createWizard = () =>
    run("wizard-create", async () => {
      const plan = wizardPlan();
      if (!plan) throw new Error(tr("请先查询推荐套餐与价格", "Check the recommended plan and price first"));
      if (!cloudConfigured()) {
        if (!cloudKey().trim()) throw new Error(tr("请输入 Vultr API Key", "Enter your Vultr API Key"));
        await host.call<SshResult>(
          "cloud.auth",
          { provider: "vultr", key: cloudKey().trim() },
          { timeout: 15000 },
        );
        cloudKey.set("");
        await refreshCloud();
      }
      const ssh = await host.call<SshStatus>("ssh.status", null, { timeout: 15000 });
      if (!ssh.configured) {
        await host.call<SshResult>("ssh.generate_key", null, { timeout: 15000 });
        await refreshSsh();
      }
      const id = wizardServerId() || `vps-${Date.now().toString(36).slice(-6)}`;
      wizardServerId.set(id);
      let result: CloudResult;
      try {
        result = await host.call<CloudResult>(
          "cloud.create",
          {
            id,
            provider: cloudProvider(),
            ...cloudAccountPayload(),
            plan: plan.id,
            region: wizardRegion(),
            os_name: cloudOs().trim() || "Debian 13 x64 (trixie)",
            label: `EasyNet-${id}`,
            confirmed: true,
            source: sourcePath(),
          },
          { timeout: 0 },
        );
      } catch (err) {
        await refreshCloud();
        const listed = await host.call<ServersResult>("servers.list", null, { timeout: 15000 }).catch(() => null);
        if (listed) applyServers(listed);
        const managed = cloudManaged().find((item) => item.server === id);
        let server = servers().find((item) => item.id === id);
        if (managed && !server && managed.host && managed.host !== "0.0.0.0") {
          try {
            const added = await host.call<ServersResult>(
              "server.add",
              { id, host: managed.host, port: 22, user: "root" },
              { timeout: 15000 },
            );
            applyServers(added);
            server = { id, host: managed.host, port: 22, user: "root", profile_fetched: false };
          } catch {
            // Keep the error below; the instance metadata is still visible in advanced.
          }
        }
        if (server || managed) {
          wizardHost.set(server?.host || managed?.host || "");
          selected.set(id);
          if (server) wizardStep.set("created");
          throw new Error(
            english
          ? `Server created${wizardHost() ? ` (${wizardHost()})` : ""}, but setup is not finished or the server is temporarily unreachable. Wait 1–2 minutes and try again; do not create another instance.`
          : `服务器已创建${wizardHost() ? `（${wizardHost()}）` : ""}，但初始化尚未完成或暂时无法连接。请等待 1–2 分钟后重试，不要重复创建。`,
          );
        }
        throw err;
      }
      applyServers(result);
      selected.set(id);
      if (result.log) appendLog(result.log);
      wizardServerId.set(id);
      wizardHost.set(result.ip ?? result.servers?.find((item) => item.id === id)?.host ?? "");
      wizardPlan.set(null);
      wizardAdd.set(false);
      wizardStep.set("created");
      connectNoticeError.set(false);
      connectNotice.set(result.message ?? tr("服务器已创建，请配置域名解析", "Server created. Configure DNS next"));
      await refreshCloud();
    });

  const deployWizardAction = async (id: string, domain: string) => {
    const server = servers().find((item) => item.id === id);
    if (!server) throw new Error(tr("找不到新服务器，请在高级设置中检查后重试", "Could not find the new server. Check Servers and try again."));
    if (!wizardHost()) wizardHost.set(server.host);
    if (!server.profile_fetched) {
      connectNoticeError.set(false);
      connectNotice.set(tr("正在确认服务器连接…", "Confirming the server connection…"));
      const probe = await host.call<ProbeResult>("server.probe", { id }, { timeout: 30000 });
      if (probe.trust !== "trusted") {
        await host.call<SshResult>(
          "server.trust",
          { id, fingerprint: probe.fingerprint, replace: probe.trust === "changed" },
          { timeout: 15000 },
        );
      }
      connectNotice.set(tr("正在部署服务器，请保持应用在前台和网络连接…", "Deploying the server. Keep this app open and connected…"));
      const result = await host.call<CloudResult>(
        "deploy.quick",
        { id, domain, profile: "balanced", source: sourcePath() },
        { timeout: 0 },
      );
      applyServers(result);
      selected.set(id);
      appendLog(result.log ?? "");
      wizardStep.set("deployed");
    }
    connectNoticeError.set(false);
    connectNotice.set(tr("服务器已部署，正在连接…", "Server deployed. Connecting…"));
    const payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
    applyConnectSnapshot(payload);
    if (payload.status === "connected") {
      wizardStep.set("done");
      connectNotice.set(tr("已连接，网络已就绪", "Connected. Your network is ready."));
    } else {
      wizardStep.set("deployed");
      connectNotice.set(connectionProgressMessage(payload, id));
    }
  };

  const deployWizard = () =>
    run("wizard-deploy", async () => {
      const id = wizardServerId() || simpleResumable()?.id || "";
      if (!id) throw new Error(tr("缺少服务器信息，请打开高级设置继续", "Server information is missing. Open Servers to continue."));
      wizardServerId.set(id);
      if (wizardSubdomainError()) throw new Error(wizardSubdomainError());
      const domain = normalizeWizardDomain(wizardDomain());
      if (!domain) throw new Error(tr("请输入已解析到服务器的域名", "Enter a domain that resolves to the server"));
      await deployWizardAction(id, domain);
    });

  const useTempDomainAndDeploy = () =>
    run("wizard-temp", async () => {
      const id = wizardServerId() || simpleResumable()?.id || "";
      if (!id) throw new Error(tr("缺少服务器信息，请打开高级设置继续", "Server information is missing. Open Servers to continue."));
      wizardServerId.set(id);
      const server = servers().find((item) => item.id === id);
      const host = wizardHost().trim() || server?.host?.trim() || "";
      if (!host) throw new Error(tr("缺少服务器 IP，请刷新后重试", "Server IP is missing. Refresh and try again."));
      const domain = `${host.replace(/\./g, "-")}.sslip.io`;
      wizardDomain.set(domain);
      connectNoticeError.set(false);
      connectNotice.set(english ? `Using free temporary domain ${domain}…` : `正在使用免费临时域名 ${domain}…`);
      await deployWizardAction(id, domain);
    });

  const loginCloudflare = (newAccount = false) =>
    run("wizard-oauth", async () => {
      const inSettings = tab() !== "connect";
      try {
        const payload = newAccount && dnsAccountsEnabled() ? { label: nextAccountLabel(dnsProvider(), dnsAccounts()) } : null;
        const status = await host.call<DnsStatus>("dns.oauth_login", payload, { timeout: 0 });
        if (newAccount) dnsAddOpen.set(false);
        await refreshDns(status.account ?? undefined);
        if (!inSettings) {
          const zones = status.zones && status.zones.length > 0 ? status.zones : dnsZones();
          if (!wizardZone().trim() && zones.length > 0) {
            handleWizardZone(zones[0].domain);
          } else if (zones.length === 1 && wizardZone().trim() === zones[0].domain && !wizardDomain().trim()) {
            wizardDomain.set(`edge.${zones[0].domain}`);
          }
        }
        const message = status.message ?? tr("已通过 Cloudflare 登录，仅使用免费 DNS 权限", "Signed in with Cloudflare using free DNS permissions only");
        if (inSettings) {
          dnsAccountNoticeError.set(false);
          dnsAccountNotice.set(message);
        } else {
          connectNoticeError.set(false);
          connectNotice.set(message);
        }
      } catch (err) {
        if (inSettings) {
          dnsTokenFallback.set(true);
        } else {
          wizardOwnDomain.set(true);
          wizardTokenFallback.set(true);
        }
        throw err;
      }
    }, (text) => {
      if (tab() === "connect") {
        connectNotice.set(text);
        connectNoticeError.set(true);
      } else {
        dnsAccountNotice.set(text);
        dnsAccountNoticeError.set(true);
      }
    });

  const handleWizardZone = (value: string) => {
    const previousZone = normalizeWizardDomain(wizardZone());
    const clean = normalizeWizardDomain(value);
    const previousDomain = normalizeWizardDomain(wizardDomain());
    const previousSubdomain = previousZone ? deriveWizardSubdomain(previousDomain, previousZone) : "";
    wizardZone.set(value);
    if (!clean) return;
    if (previousDomain && previousDomain.endsWith(`.${clean}`)) {
      return;
    }
    if (previousSubdomain && validWizardSubdomain(previousSubdomain)) {
      wizardDomain.set(`${previousSubdomain}.${clean}`);
    } else {
      wizardDomain.set(`edge.${clean}`);
    }
  };

  const handleWizardSubdomain = (value: string) => {
    const zone = normalizeWizardDomain(wizardZone());
    if (!zone) {
      wizardDomain.set(value);
      return;
    }
    const subdomain = normalizeWizardSubdomain(value, zone);
    wizardDomain.set(subdomain ? `${subdomain}.${zone}` : "");
  };

  const autoDnsAndDeploy = () =>
    run("wizard-dns", async () => {
      const id = wizardServerId() || simpleResumable()?.id || "";
      if (!id) throw new Error(tr("缺少服务器信息，请打开高级设置继续", "Server information is missing. Open Servers to continue."));
      wizardServerId.set(id);
      const server = servers().find((item) => item.id === id);
      if (!server) throw new Error(tr("找不到新服务器，请打开高级设置检查", "Could not find the new server. Check Servers."));
      const zone = wizardZone().trim().toLowerCase().replace(/^\.+|\.+$/g, "");
      if (!zone || !zone.includes(".") || zone.startsWith(".") || zone.endsWith(".")) {
        throw new Error(tr("请输入有效的根域名（例如 example.com）", "Enter a valid root domain (for example example.com)"));
      }
      if (wizardSubdomainError()) throw new Error(wizardSubdomainError());
      let fqdn = normalizeWizardDomain(wizardDomain());
      if (!fqdn) {
        fqdn = `edge.${zone}`;
        wizardDomain.set(fqdn);
      }
      if (fqdn !== zone && !fqdn.endsWith(`.${zone}`)) {
        throw new Error(english ? `The server domain must belong to ${zone} (for example edge.${zone})` : `服务器域名需要属于根域名 ${zone}（例如 edge.${zone}）`);
      }
      if (!dnsConfigured()) {
        if (oauthAvailable() && !wizardTokenFallback()) {
          throw new Error(tr("请先点击“通过 Cloudflare 登录”授权免费 DNS 权限", "Tap “Sign in to Cloudflare” first to grant free DNS permissions"));
        }
        const token = wizardDnsToken().trim();
        if (!token) throw new Error(tr("请输入 Cloudflare API Token，或通过 Cloudflare 登录", "Enter a Cloudflare API Token, or sign in to Cloudflare"));
        await host.call<SshResult>(
          "dns.auth",
          { provider: "cloudflare", domain: zone, token },
          { timeout: 30000 },
        );
        wizardDnsToken.set("");
        await refreshDns();
      } else if (dnsZones().length > 0 && !dnsZones().some((item) => item.domain.toLowerCase() === zone)) {
        throw new Error(english ? `Configured Cloudflare domains: ${dnsZones().map((item) => item.domain).join(", ")}. Use one of those domains, or update DNS settings in Settings.` : `已配置的 Cloudflare 域名为 ${dnsZones().map((item) => item.domain).join("、")}；请使用该域名，或到高级设置更新 DNS 配置`);
      }
      const ip = wizardHost() || server.host;
      if (!ip) throw new Error(tr("缺少服务器 IP，请刷新后重试", "Server IP is missing. Refresh and try again."));
      connectNoticeError.set(false);
      connectNotice.set(tr("正在通过 Cloudflare 添加域名 A 记录…", "Adding the domain A record through Cloudflare…"));
      const applied = await host.call<DnsResult>(
        "dns.set",
        { host: fqdn, ip, server: id, confirmed: true, ...dnsAccountPayload() },
        { timeout: 30000 },
      );
      connectNotice.set(english ? tr("DNS 已更新，等待解析生效后自动部署…", "DNS updated. Deployment will start automatically after propagation…") : applied.message ? `${applied.message}；等待解析生效后自动部署…` : tr("DNS 已更新，等待解析生效后自动部署…", "DNS updated. Deployment will start automatically after propagation…"));
      await delay(2500);
      await deployWizardAction(id, fqdn);
    });

  const startAddWizard = () => {
    wizardAdd.set(true);
    wizardStep.set("idle");
    wizardPlan.set(null);
    wizardServerId.set("");
    wizardHost.set("");
    wizardDomain.set("");
    wizardZone.set("");
    wizardDnsToken.set("");
    wizardTokenFallback.set(false);
    wizardCustomDomain.set(false);
    wizardRebuildConfirm.set(false);
    clearContextStatus();
    switchTab("connect");
  };

  const rebuildWizardServer = () =>
    run("wizard-rebuild", async () => {
      const id = wizardManagedName();
      if (!id) throw new Error(tr("当前服务器不是应用管理的 Vultr 实例，无法自动销毁；请到高级设置手动处理", "This server is not a Vultr instance managed by the app, so it cannot be destroyed automatically. Handle it manually in Servers."));
      if (!wizardRebuildConfirm()) {
        wizardRebuildConfirm.set(true);
        connectNoticeError.set(false);
        connectNotice.set("");
        return;
      }
      wizardRebuildConfirm.set(false);
      await host.call<SshResult>("cloud.destroy", { id, confirmed: true }, { timeout: 60000 });
      await Promise.all([refreshCloud(), refresh()]);
      wizardServerId.set("");
      wizardHost.set("");
      wizardDomain.set("");
      wizardZone.set("");
      wizardDnsToken.set("");
      wizardPlan.set(null);
      wizardOwnDomain.set(false);
      wizardCustomDomain.set(false);
      wizardStep.set("idle");
      connectNoticeError.set(false);
      connectNotice.set(tr("旧服务器已销毁；请重新查询套餐并创建（API Key 已保存）", "Old server destroyed. Check plans and create a new one (API Key is saved)."));
    });

  const connectWizard = () =>
    run("connect", async () => {
      const id = wizardServerId() || simpleReadyServer()?.id || "";
      if (!id) throw new Error(tr("缺少服务器信息，请打开高级设置", "Server information is missing. Open Servers."));
      wizardServerId.set(id);
      const payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
      applyConnectSnapshot(payload);
      if (payload.status === "connected") {
        wizardStep.set("done");
        connectNoticeError.set(false);
        connectNotice.set(tr("已连接，网络已就绪", "Connected. Your network is ready."));
      } else {
        wizardStep.set("deployed");
        connectNoticeError.set(payload.status === "error");
        connectNotice.set(connectionProgressMessage(payload, id));
      }
    });

  return (
    <View
      class="flex-1 bg-background"
      style={{
        flex: 1,
        width: "100%",
        maxWidth: "100%",
        paddingTop: platform.desktop ? "env(safe-area-inset-top)" : 0,
        paddingBottom: platform.desktop ? "env(safe-area-inset-bottom)" : 0,
        paddingLeft: platform.desktop ? "env(safe-area-inset-left)" : 0,
        paddingRight: platform.desktop ? "env(safe-area-inset-right)" : 0,
      }}
    >
      {platform.desktop ? <AppHeader layout="desktop" /> : topTabBar() ? <LandscapeBar /> : null}

      <Scroll
        testID="main-scroll"
        class="flex-1"
        style={{ flex: 1, width: "100%", maxWidth: "100%" }}
        contentStyle={{ width: "100%", maxWidth: "100%" }}
        contentClass={platform.desktop ? "px-7 py-4" : ""}
      >
        <View
          style={{
            width: "100%",
            maxWidth: 760,
            alignSelf: "center",
            paddingLeft: platform.desktop ? 0 : "env(safe-area-inset-left)",
            paddingRight: platform.desktop ? 0 : "env(safe-area-inset-right)",
          }}
        >
          <View
            testID="main-content"
            style={{
              gap: 12,
              width: "100%",
              maxWidth: "100%",
              paddingLeft: platform.desktop ? 0 : (isAndroid ? 16 : 18),
              paddingRight: platform.desktop ? 0 : (isAndroid ? 16 : 18),
              paddingTop: platform.desktop ? 0 : topTabBar() ? 12 : "calc(env(safe-area-inset-top) + 8px)",
              paddingBottom: platform.desktop ? 0 : 24,
            }}
          >
            {floatingTabs() ? <AppHeader layout="embedded" /> : null}
          {tab() === "connect" ? (
            <View style={{ gap: 12 }}>
              {servers().length > 1 ? (
                <Section icon={serversIcon} title={tr("当前服务器", "Current server")}>
                  <Scroll horizontal scrollbar={false} style={{ width: "100%", maxWidth: "100%", height: 78 }}>
                    <View style={{ flexDirection: "row", gap: 8, paddingBottom: 2 }}>
                      {servers().map((server) => (
                        <View
                          testID={`switch-server-${server.id}`}
                          role="button"
                          accessibilityState={{ selected: selected() === server.id }}
                          onPress={() => selectServer(server.id)}
                          class={selected() === server.id ? "rounded-xl border border-primary bg-muted" : "rounded-xl border border-border"}
                          style={{ paddingLeft: 12, paddingRight: 12, paddingTop: 10, paddingBottom: 10, gap: 6, minHeight: 58, width: 158, flexShrink: 0 }}
                        >
                          <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "600", flexShrink: 1 }}>
                            {compactMiddle(server.id, 22)}
                          </Text>
                          <View style={{ flexDirection: "row", gap: 4, flexWrap: "wrap" }}>
                            <Badge label={server.profile_fetched ? tr("已就绪", "Ready") : tr("待配置", "Needs setup")} tone={server.profile_fetched ? "success" : "muted"} />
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
                    <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "600" }}>
                      {tr("自己的 VPS，一键连上", "Your own VPS, one tap to connect")}
                    </Text>
                    <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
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
                      <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                        {tr("在 Vultr 控制台创建 API Key（权限选 All APIs）后粘贴；只保存在本机。", "Create an API Key in the Vultr console (All APIs) and paste it here. Stored only on this device.")}
                      </Text>
                    </View>
                  ) : (
                    <Row label="Vultr API Key" value={tr("已保存", "Saved")} />
                  )}
                  {cloudConfigured() && cloudAccountsEnabled() && cloudAccounts().length > 0 ? (
                    <View style={{ gap: 6 }}>
                      <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>{tr("云账户", "Cloud account")}</Text>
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
                        itemStyle={{ fontSize: 15, lineHeight: 20 }}
                        trigger={
                          <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                            <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flexShrink: 1 }}>{accountOptionTitle(selectedCloudAccountLabel(), cloudProvider())}</Text>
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
                    <Text testID="cloud-key-hint" class="text-foreground" style={{ fontSize: 12 }}>
                      {tr("已填写 API Key。若键盘遮挡按钮，请点键盘“完成”或收起键盘。", "API Key entered. If the keyboard covers the button, tap Done or dismiss it.")}
                    </Text>
                  ) : null}
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                    {tr("推荐约 $3.50/月，自动备份已关闭；确认价格后才会创建。", "Recommended plan is about $3.50/month with backups off. Nothing is created until you confirm.")}
                    {tr("首次联网请允许“无线局域网与蜂窝网络”。", " Allow WLAN & Cellular Data when asked on first use.")}
                  </Text>
                  {wizardPlan() ? (
                    <View class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 8 }}>
                      <Text class="text-foreground" style={{ fontSize: 15, fontWeight: "600" }}>
                        {english
                          ? `$${wizardPlan()!.monthly_usd.toFixed(2)}/month · ${wizardRegion()}`
                          : `$${wizardPlan()!.monthly_usd.toFixed(2)}/月 · ${wizardRegion()}`}
                      </Text>
                      <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
                        {english
                          ? `${wizardPlan()!.id} · $${wizardPlan()!.hourly_usd.toFixed(3)}/hour · backups disabled`
                          : `${wizardPlan()!.id} · $${wizardPlan()!.hourly_usd.toFixed(3)}/小时 · 自动备份已关闭`}
                      </Text>
                      <PrimaryButton
                        testID="wizard-create"
                        label={english ? `Create for $${wizardPlan()!.monthly_usd.toFixed(2)}/month` : `确认创建 $${wizardPlan()!.monthly_usd.toFixed(2)}/月`}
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
                </Section>
              ) : null}
              {wizardStep() === "created" || (wizardStep() === "idle" && simpleResumable()) ? (
                <Section icon={globeIcon} title={tr("配置域名并连接", "Configure domain & connect")} accessory={<Badge label={tr("待完成", "To do")} tone="muted" />}>
                  <Row label={tr("服务器 IP", "Server IP")} value={wizardHost() || simpleResumable()?.host || ""} />
                  <PermissionHint />
                  {!wizardOwnDomain() ? (
                    <>
                      <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                      <ProgressCard
                        testID="wizard-progress"
                        active={busy() === "wizard-deploy" || busy() === "wizard-temp" || busy() === "wizard-dns"}
                        title={busyText(busy())}
                        phase={waitPhase()}
                        elapsed={waitElapsed()}
                      />
                    </>
                  ) : null}
                  <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
                    {tr("没有域名也能继续：使用免费临时域名（基于服务器 IP 自动解析），无需注册或配置 DNS。", "No domain? Continue with a free temporary domain that resolves from the server IP automatically. No signup or DNS setup needed.")}
                  </Text>
                  <View class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 8 }}>
                    <View style={{ gap: 3 }}>
                      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                        {tr("免费临时域名（无需注册）", "Free temporary domain (no signup)")}
                      </Text>
                      <Text testID="wizard-temp-domain-preview" class="text-foreground" style={{ fontSize: 15, fontWeight: "600", lineHeight: 21 }}>
                        {tempDomainPreview() || tr("等待服务器 IP", "Waiting for server IP")}
                      </Text>
                    </View>
                    <PrimaryButton
                      testID="wizard-temp-domain"
                      label={tr("使用免费临时域名并连接", "Use temporary domain & connect")}
                      tone="primary"
                      onPress={useTempDomainAndDeploy}
                      disabled={currentBusy() || !tempDomainPreview()}
                    busy={isBusyAction("wizard-temp")}
                  />
                    <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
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
                      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                        {tr("推荐用 Cloudflare 免费 DNS 自动完成；如果域名不在 Cloudflare，也可以手动添加 A 记录。", "Recommended: finish automatically with Cloudflare free DNS. If your domain is not on Cloudflare, you can add an A record manually.")}
                      </Text>
                      {dnsAccountsEnabled() && dnsAccounts().length > 0 ? (
                        <View style={{ gap: 6 }}>
                          <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>{tr("解析账户", "DNS account")}</Text>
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
                            itemStyle={{ fontSize: 15, lineHeight: 20 }}
                            trigger={
                              <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                                <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flexShrink: 1 }}>{accountOptionTitle(selectedDnsAccountLabel(), dnsProvider())}</Text>
                                <SelectChevron />
                              </View>
                            }
                          />
                        </View>
                      ) : null}
                      {dnsConfigured() && dnsZones().length > 0 ? (
                        <View style={{ gap: 6 }}>
                          <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>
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
                            itemStyle={{ fontSize: 15, lineHeight: 20 }}
                            searchClass="rounded-xl border border-input bg-background"
                            searchStyle={{ fontSize: 15, paddingLeft: 12, paddingRight: 12, minHeight: 44 }}
                            trigger={
                              <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                                <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flexShrink: 1 }}>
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
                      <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                        {oauthAvailable()
                          ? tr("只申请免费 DNS 权限，不开启付费功能。若登录页无法加载，可改用 API Token 或手动解析。", "Requests free DNS permissions only. If the sign-in page won't load, use an API Token or manual DNS instead.")
                          : tr("只使用 Cloudflare 免费 DNS。Token 可在 My Profile → API Tokens 创建，只保存在本机。", "Uses Cloudflare free DNS only. Create a token in My Profile → API Tokens; stored only on this device.")}
                      </Text>
                      <View style={{ gap: 6 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>
                          {tr("服务器域名", "Server domain")}
                        </Text>
                        {wizardDomain().trim() ? (
                          <View style={{ flexDirection: "row", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                            <Badge label={wizardCustomDomain() ? tr("自定义", "Custom") : tr("自动推荐", "Recommended")} tone="info" />
                            <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "600" }}>{wizardDomain().trim()}</Text>
                          </View>
                        ) : (
                          <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
                            {tr("选择根域名后会自动生成，例如 edge.example.com。", "Generated automatically after choosing a root domain, e.g. edge.example.com.")}
                          </Text>
                        )}
                        <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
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
                                style={{ fontSize: 12, lineHeight: 17 }}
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
                        active={busy() === "wizard-deploy" || busy() === "wizard-temp" || busy() === "wizard-dns"}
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
                      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                        {tr("首次连接会请求 VPN 权限；中国区请允许“无线局域网与蜂窝网络”。若域名不在 Cloudflare，请在服务商添加 A 记录指向服务器 IP，再点下方手动部署。", "Allow VPN permission on first connect. In mainland China, allow WLAN & Cellular Data. If your domain is not on Cloudflare, add an A record pointing to the server IP, then deploy below.")}
                      </Text>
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
                  <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                  <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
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
                  title={connected() ? tr("已连接", "Connected") : vpn().status === "error" ? tr("连接失败", "Connection failed") : tr("服务器已就绪", "Server ready")}
                  accessory={
                    <Badge
                      label={vpnBadgeLabel(vpn().status)}
                      tone={connected() ? "success" : vpn().status === "error" ? "danger" : "muted"}
                    />
                  }
                >
                  {simpleReadyServer()!.domain || wizardDomain() ? (
                    <Row label={tr("访问域名", "Access domain")} value={simpleReadyServer()!.domain || wizardDomain()} />
                  ) : null}
                  <Row label={tr("服务器", "Server")} value={simpleReadyServer()!.host} />
                  <Row label={tr("服务商", "Provider")} value={providerLabel(simpleReadyServer()!.provider)} />
                  <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                  <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
                    {connected()
                      ? tr("网络已就绪，可以正常使用；更多管理功能在服务器页。", "Connected. You are ready to go; more tools are on the Servers tab.")
                      : vpn().status === "error"
                        ? tr("未能建立 VPN 隧道。可能原因：未允许 VPN 配置，或当前网络无法访问服务器。请检查后重试。", "Couldn't establish the VPN tunnel. This may be because VPN permission wasn't granted or the server is unreachable. Check and try again.")
                        : tr("服务器已部署并获取配置，点击下方按钮连接 VPN。", "Your server is ready. Tap below to connect VPN.")}
                  </Text>
                  {!connected() ? (
                    <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
                      {tr("首次连接需要在系统弹窗中允许 VPN 配置。", "On first connect, allow VPN configuration in the system prompt.")}
                    </Text>
                  ) : null}
                  <PrimaryButton
                    testID="wizard-connect"
                    large
                    label={
                      connected()
                        ? tr("断开 VPN", "Disconnect VPN")
                        : vpnConnecting()
                          ? tr("正在连接…", "Connecting…")
                          : vpn().status === "error"
                            ? tr("重试连接", "Retry connection")
                            : tr("连接 VPN", "Connect VPN")
                    }
                    tone={connected() ? "danger" : "primary"}
                    onPress={toggleVpn}
                    disabled={currentBusy() || vpnTransitioning()}
                    busy={vpnConnecting() || isBusyAction("connect") || isBusyAction("disconnect")}
                  />
                  <PrimaryButton testID="open-advanced-manage" label={tr("管理服务器", "Manage servers")} onPress={() => switchTab("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "done" ? (
                <Section
                  icon={shieldCheckIcon}
                  title={connected() ? tr("连接已就绪", "Connection ready") : tr("服务器已就绪", "Server ready")}
                  accessory={<Badge label={vpnBadgeLabel(vpn().status)} tone={connected() ? "success" : "muted"} />}
                >
                  <Text class="text-foreground" style={{ fontSize: 13 }}>
                    {connected()
                      ? tr("服务器已部署并连接，网络已就绪。", "Server deployed and connected. Your network is ready.")
                      : tr("服务器已部署；点击下方按钮重新连接。", "Server deployed. Tap below to reconnect.")}
                  </Text>
                  {wizardDomain() ? <Row label={tr("访问域名", "Access domain")} value={wizardDomain()} /> : null}
                  <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                  {wizardDomain().endsWith(".sslip.io") ? (
                    <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                      {tr("当前使用免费临时域名；长期使用可在“高级”设置中绑定自己的域名并重新部署。", "You are using a free temporary domain. For long-term use, bind your own domain in Servers and redeploy.")}
                    </Text>
                  ) : null}
                  <PrimaryButton
                    testID="wizard-connect"
                    label={
                      connected()
                        ? tr("断开 VPN", "Disconnect VPN")
                        : vpnConnecting()
                          ? tr("正在连接…", "Connecting…")
                          : tr("连接 VPN", "Connect VPN")
                    }
                    tone={connected() ? "danger" : "primary"}
                    onPress={toggleVpn}
                    disabled={currentBusy() || vpnTransitioning()}
                    busy={vpnConnecting() || isBusyAction("connect") || isBusyAction("disconnect")}
                  />
                  <PrimaryButton testID="open-advanced-done" label={tr("管理服务器", "Manage servers")} onPress={() => switchTab("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "idle" && servers().length > 0 && !simpleResumable() && !simpleReadyServer() ? (
                <Section icon={serversIcon} title={tr("我的服务器", "My servers")}>
                  <InlineNotice testID="connect-feedback" text={connectNotice()} error={connectNoticeError()} />
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                    {english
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
              <Section
                icon={linkIcon}
                title={tr("导入的配置 / 订阅", "Imported profiles & subscriptions")}
                accessory={importedProfiles().length > 0 ? <Badge label={String(importedProfiles().length)} tone="muted" /> : undefined}
              >
                <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 18 }}>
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
                  {isAppleMobile ? (
                    <View style={{ flex: 1, minWidth: 0 }}>
                      <PrimaryButton
                        testID="profile-scan"
                        label={tr("扫描二维码", "Scan QR")}
                        onPress={scanProfile}
                        disabled={currentBusy()}
                        busy={isBusyAction("profile-scan")}
                      />
                    </View>
                  ) : null}
                </View>
                <Text class="text-muted-foreground" style={{ fontSize: 11, lineHeight: 16 }}>
                  {tr(
                    "仅支持 VLESS+Reality（非 XHTTP）、Hysteria2、Shadowsocks 2022；SS2022 会标注风险。导入后会剥离 experimental/远程 rule_set 并移除不安全 TLS 节点。",
                    "Supports VLESS+Reality (non-XHTTP), Hysteria2 and Shadowsocks 2022; SS2022 is flagged with a risk warning. Imported experimental/remote rule-sets are stripped and insecure-TLS nodes are rejected.",
                  )}
                </Text>
                {importedProfiles().map((profile) => {
                  const supportedNodes = (profile.nodes ?? []).filter((node) => node.supported);
                  const selectedNode = (profile.nodes ?? []).find((node) => node.id === profile.selected_node_id);
                  const profileConnected = connected() && vpn().server === profile.id;
                  const skipped = profile.skipped_nodes ?? [];
                  const warnings = profile.warnings ?? [];
                  return (
                    <View
                      testID={`imported-profile-${profile.id}`}
                      class="rounded-xl border border-border bg-muted"
                      style={{ padding: 12, gap: 8 }}
                    >
                      <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                        <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "600", flexShrink: 1 }}>
                          {profile.name}
                        </Text>
                        <Badge label={profileFormatLabel(profile.source_format)} tone="muted" />
                      </View>
                      <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
                        {`${profile.supported_node_count}/${profile.node_count} ${tr("可用节点", "usable nodes")} · ${profile.engine} · ${profile.source_masked ?? ""}`}
                      </Text>
                      {profile.error ? (
                        <Text testID={`profile-error-${profile.id}`} class="text-destructive" style={{ fontSize: 12, lineHeight: 17 }}>
                          {localizeMessage(profile.error)}
                        </Text>
                      ) : null}
                      {skipped.length > 0 ? (
                        <Text testID={`profile-skipped-${profile.id}`} class="text-warning" style={{ fontSize: 12, lineHeight: 17 }}>
                          {tr(
                            `已跳过 ${skipped.length} 个不支持或不安全的节点（${skipped.slice(0, 2).map((node) => `${node.name}: ${node.protocol}`).join("；")}${skipped.length > 2 ? "…" : ""}）`,
                            `Skipped ${skipped.length} unsupported or unsafe node(s) (${skipped.slice(0, 2).map((node) => `${node.name}: ${node.protocol}`).join("; ")}${skipped.length > 2 ? "…" : ""})`,
                          )}
                        </Text>
                      ) : null}
                      {warnings.length > 0 ? (
                        <Text testID={`profile-warnings-${profile.id}`} class="text-muted-foreground" style={{ fontSize: 11, lineHeight: 16 }}>
                          {warnings.slice(0, 3).join(" · ") + (warnings.length > 3 ? "…" : "")}
                        </Text>
                      ) : null}
                      <Select
                        testID={`profile-node-select-${profile.id}`}
                        items={supportedNodes.map((node) => ({ value: node.id, title: node.name }))}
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
                        itemStyle={{ fontSize: 15, lineHeight: 20 }}
                        trigger={
                          <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                            <View style={{ flex: 1, gap: 3, minWidth: 0 }}>
                              <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flexShrink: 1 }}>
                                {selectedNode?.name ?? tr("选择节点", "Choose node")}
                              </Text>
                              {selectedNode ? (
                                <View style={{ flexDirection: "row", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
                                  <Badge label={profileRiskLabel(selectedNode.risk)} tone={profileRiskTone(selectedNode.risk)} />
                                  <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{selectedNode.protocol}</Text>
                                </View>
                              ) : null}
                            </View>
                            <SelectChevron />
                          </View>
                        }
                      />
                      {selectedNode?.risk === "caution" ? (
                        <Text testID={`profile-risk-${profile.id}`} class="text-warning" style={{ fontSize: 12, lineHeight: 17 }}>
                          {profileRiskReason(selectedNode)}
                        </Text>
                      ) : null}
                      <PrimaryButton
                        testID={`profile-connect-${profile.id}`}
                        label={
                          profileConnected
                            ? tr("断开 VPN", "Disconnect VPN")
                            : vpnConnecting()
                              ? tr("正在连接…", "Connecting…")
                              : tr("连接 VPN", "Connect VPN")
                        }
                        tone={profileConnected ? "danger" : "primary"}
                        onPress={() => (profileConnected ? disconnectProfile() : connectProfile(profile.id))}
                        disabled={currentBusy() || vpnTransitioning()}
                        busy={vpnConnecting() || isBusyAction("connect") || isBusyAction("disconnect")}
                      />
                      <View style={{ flexDirection: "row", gap: 8, width: "100%" }}>
                        <View style={{ flex: 1, minWidth: 0 }}>
                          <PrimaryButton
                            testID={`profile-refresh-${profile.id}`}
                            label={tr("刷新订阅", "Refresh")}
                            onPress={() => refreshProfile(profile.id)}
                            disabled={currentBusy()}
                            busy={isBusyAction("profile-refresh")}
                          />
                        </View>
                        <View style={{ flex: 1, minWidth: 0 }}>
                          <PrimaryButton
                            testID={`profile-export-${profile.id}`}
                            label={profileExportId() === profile.id ? tr("隐藏链接", "Hide link") : tr("链接/二维码", "Link / QR")}
                            onPress={() => toggleProfileExport(profile)}
                            disabled={currentBusy()}
                            busy={isBusyAction("profile-export")}
                          />
                        </View>
                      </View>
                      {profileExportId() === profile.id && profileExport() ? (
                        <View testID={`profile-export-card-${profile.id}`} class="rounded-xl border border-border bg-background" style={{ padding: 10, gap: 8 }}>
                          <Text testID={`profile-export-hidden-${profile.id}`} class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
                            {tr("订阅链接已隐藏，点击复制后会进入剪贴板，可直接粘贴到客户端。", "The subscription link is hidden. Copy it to the clipboard and paste it into your client.")}
                          </Text>
                          <PrimaryButton
                            testID={`profile-export-copy-${profile.id}`}
                            tone={profileExportCopied() === profile.id ? "primary" : "secondary"}
                            label={profileExportCopied() === profile.id ? tr("已复制", "Copied") : tr("复制订阅链接", "Copy subscription link")}
                            onPress={() => copyProfileExport(profile.id, profileExport()!)}
                            disabled={currentBusy()}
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
                          busy={isBusyAction("profile-delete")}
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
                        />
                      )}
                    </View>
                  );
                })}
              </Section>
            </View>
          ) : null}
          {tab() === "servers" ? (
            <View style={{ gap: 12 }}>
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
                      <View style={{ width: compactForm() ? "100%" : 88 }}>
                        <Field testID="input-port" label={tr("端口", "PORT")} value={newPort()} onChange={newPort.set} placeholder="22" />
                      </View>
                      <View style={{ width: compactForm() ? "100%" : 112 }}>
                        <Field testID="input-user" label={tr("用户", "USER")} value={newUser()} onChange={newUser.set} placeholder="root" />
                      </View>
                    </View>
                  </DisclosureSection>
                  {sshPublicKey() ? (
                    <View class="rounded-xl border border-border bg-muted" style={{ padding: 10, gap: 4 }}>
                      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                        {tr("公钥已自动生成；添加到 VPS 的 authorized_keys 即可：", "Public key generated automatically; add it to the VPS authorized_keys:")}
                      </Text>
                      <Text class="text-foreground" style={{ fontSize: 11, fontFamily: "Menlo", userSelect: "text" }}>
                        {sshPublicKey()}
                      </Text>
                    </View>
                  ) : null}
                </View>
              </DisclosureSection>
              </DisclosureSection>

              <Section icon={serversIcon} title={tr("服务器", "Servers")}>
                <InlineNotice testID="server-feedback" text={serverNotice()} error={serverNoticeError()} />
                {servers().length === 0 ? (
                  <View class="rounded-lg border border-border bg-muted" style={{ padding: 14, gap: 6 }}>
                    <Text class="text-foreground" style={{ fontSize: 15, fontWeight: "600" }}>
                      {tr("还没有服务器", "No servers yet")}
                    </Text>
                    <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
                      {tr("使用上方「添加服务器」通过 Vultr 一键创建，或手动添加已有 VPS。", "Use Add server above to create one with Vultr in a few taps, or add an existing VPS manually.")}
                    </Text>
                    {!sshConfigured() ? (
                      <Text class="text-destructive" style={{ fontSize: 12, lineHeight: 17 }}>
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
                      style={{ padding: platform.desktop ? 10 : 12, gap: 4, borderRadius: cardRadius }}
                    >
                      <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                        <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "600", flexShrink: 1 }}>
                          {compactMiddle(server.id, 28)}
                        </Text>
                        <View style={{ flexDirection: "row", gap: 4, flexShrink: 0, flexWrap: "wrap", justifyContent: "flex-end" }}>
                          <Badge label={providerLabel(server.provider)} tone={(server.provider ?? "manual") === "vultr" ? "info" : "muted"} />
                          {selected() === server.id ? <Badge label={tr("当前使用", "Active")} tone="info" /> : null}
                          <Badge
                            label={server.profile_fetched ? tr("已就绪", "Ready") : tr("待配置", "Needs setup")}
                            tone={server.profile_fetched ? "success" : "muted"}
                          />
                        </View>
                      </View>
                      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                        {server.domain
                          ? compactMiddle(server.domain, 40)
                          : compactMiddle(`${server.user}@${server.host}:${server.port}`)}
                      </Text>
                      {server.domain ? (
                        <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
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

              {current() ? (
                <View testID="server-detail-group" style={{ gap: 12 }}>
                  <Section
                    prominent
                    icon={serversIcon}
                    title={tr(`服务器 ${compactMiddle(current()!.id, 24)}`, `Server ${compactMiddle(current()!.id, 24)}`)}
                    accessory={
                      <View style={{ flexDirection: "row", gap: 4, flexShrink: 0, flexWrap: "wrap", justifyContent: "flex-end" }}>
                        <Badge label={providerLabel(current()!.provider)} tone={(current()!.provider ?? "manual") === "vultr" ? "info" : "muted"} />
                        <Badge
                          label={current()!.profile_fetched ? tr("已就绪", "Ready") : tr("待配置", "Needs setup")}
                          tone={current()!.profile_fetched ? "success" : "muted"}
                        />
                      </View>
                    }
                  >
                    {current()!.domain ? <Row label={tr("访问域名", "Access domain")} value={current()!.domain ?? ""} /> : null}
                    <Row label={tr("地址", "Address")} value={`${current()!.user}@${current()!.host}:${current()!.port}`} />
                    <Row label={tr("客户端配置", "Profile")} value={current()!.profile_fetched ? tr("已获取", "Fetched") : tr("未获取", "Not fetched")} />
                    <View style={{ gap: 8 }}>
                      {current()!.profile_fetched ? (
                        <PrimaryButton
                          testID="server-quick-connect"
                          label={
                            connected()
                              ? tr("断开 VPN", "Disconnect VPN")
                              : vpnConnecting()
                                ? tr("正在连接…", "Connecting…")
                                : tr("连接 VPN", "Connect VPN")
                          }
                          tone={connected() ? "danger" : "primary"}
                          onPress={toggleVpn}
                          disabled={currentBusy() || vpnTransitioning()}
                    busy={vpnConnecting() || isBusyAction("connect") || isBusyAction("disconnect")}
                  />
                      ) : (
                        <PrimaryButton
                          testID="server-start-setup"
                          label={tr("开始配置", "Start setup")}
                          tone="primary"
                          onPress={() => diagnosticsOpen.set(true)}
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
                        <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>{tr("解析账户", "DNS account")}</Text>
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
                          itemStyle={{ fontSize: 15, lineHeight: 20 }}
                          trigger={
                            <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                              <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flexShrink: 1 }}>{accountOptionTitle(selectedDnsAccountLabel(), dnsProvider())}</Text>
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
                    <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>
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
                      searchStyle={{ fontSize: 15, paddingLeft: 12, paddingRight: 12, minHeight: 44 }}
                      popupClass="rounded-2xl border border-border bg-card p-2"
                      popupStyle={{ boxShadow: "0 12px 36px rgba(0,0,0,0.24)" }}
                      backdropClass="bg-black/45"
                      listClass="p-2"
                      listStyle={{ gap: 4 }}
                      itemClass="flex min-h-12 items-center rounded-xl px-4 text-foreground active:bg-muted selected:bg-muted selected:font-semibold"
                      itemStyle={{ fontSize: 15, lineHeight: 20 }}
                      trigger={
                        <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                          <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flexShrink: 1 }}>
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
                      <Text class="text-muted-foreground" style={{ fontSize: 14, lineHeight: 19 }}>{tr("当前生效域名", "Active domain")}</Text>
                    </View>
                    <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "flex-end", gap: 6, flexWrap: "wrap", flex: 1, flexShrink: 1 }}>
                      {dnsTargetServer()?.domain ? (
                        <Badge testID="dns-active-domain-badge" label={tr("当前生效", "Active")} tone="success" dot />
                      ) : null}
                      <Text testID="dns-active-domain-value" class="text-foreground" style={{ fontSize: 14, fontWeight: "500", lineHeight: 19, textAlign: "right", flexShrink: 1 }}>
                        {compactMiddle(dnsTargetServer()?.domain || tr("尚未部署", "Not deployed"))}
                      </Text>
                    </View>
                  </View>
                  <View style={{ gap: 6 }}>
                    <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>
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
                      itemStyle={{ fontSize: 15, lineHeight: 20 }}
                      trigger={
                        <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                          <View style={{ flex: 1, gap: 3, minWidth: 0 }}>
                            <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flexShrink: 1 }}>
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
                  <Text testID="dns-missing-ip" class="text-warning" style={{ fontSize: 12, lineHeight: 17 }}>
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
                    <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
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
                        <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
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
                        <View class="animate-spin rounded-full border-2 border-primary/30 border-t-primary" style={{ width: 14, height: 14 }} />
                        <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{tr("正在获取订阅链接…", "Loading subscription links…")}</Text>
                      </View>
                    ) : null}
                    {subscriptionLinks().map((link) => (
                      <View
                        testID={`subscription-link-${link.format}`}
                        class="rounded-xl border border-border bg-muted"
                        style={{ padding: 12, gap: 8 }}
                      >
                        <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                          <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "600", flexShrink: 1 }}>
                            {subscriptionFormatLabel(link.format)}
                          </Text>
                          <Badge label={tr("含访问凭据", "Contains credentials")} tone="muted" />
                        </View>
                        <Text class="text-muted-foreground" style={{ fontSize: 11, lineHeight: 16 }}>
                          {subscriptionFormatHint(link.format)}
                        </Text>
                        <Text testID={`subscription-link-hidden-${link.format}`} class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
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
                    <Text class="text-muted-foreground" style={{ fontSize: 11, lineHeight: 16 }}>
                      {tr(
                        "订阅链接包含访问凭据，请勿公开分享；如链接泄露，请在服务器上轮换订阅路径。",
                        "Subscription links contain access credentials. Keep them private and rotate the subscription path on the server if leaked.",
                      )}
                    </Text>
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
                    <Text testID="deploy-missing-domain" class="text-warning" style={{ fontSize: 12, lineHeight: 17 }}>
                      {tr("请先在连接页或设置 → 域名解析中配置并部署域名，再进行重新部署。", "Configure and deploy a domain from Connect or Settings → DNS before redeploying.")}
                    </Text>
                  ) : (
                    <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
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
                      <PrimaryButton testID="status-server" label={tr("服务状态", "Status")} onPress={() => statusServer(current()!.id)} busy={isBusyAction("status")} disabled={currentBusy()} />
                    </View>
                    {diagnosticsNotice() ? (
                      <View
                        testID="diagnostics-feedback"
                        class={diagnosticsNoticeError() ? "rounded-xl border border-destructive/40 bg-destructive/5" : "rounded-xl border border-border bg-muted"}
                        style={{ padding: 10 }}
                      >
                        <Text class={diagnosticsNoticeError() ? "text-destructive" : "text-foreground"} style={{ fontSize: 13, lineHeight: 19 }}>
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
                          <Text class="text-destructive" style={{ fontSize: 13 }}>{probeValue()!.trust_detail}</Text>
                        ) : null}
                      </View>
                    ) : null}
                    {findings().length > 0 ? (
                      <View class="rounded-xl border border-border" style={{ padding: 12, gap: 4 }}>
                        {findings().map((finding) => (
                          <Text class="text-foreground" style={{ fontSize: 13 }}>
                            {finding.status.toUpperCase()} · {finding.name} · {finding.detail}
                          </Text>
                        ))}
                      </View>
                    ) : null}
                  </DisclosureSection>

              <DisclosureSection
                icon={terminalIcon}
                title={tr("日志", "Logs")}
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
                  <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>
                    {tr("日志类型", "Log source")}
                  </Text>
                  <Select
                    testID="log-service-select"
                    items={LOG_SERVICE_OPTIONS.map(([value, label]) => ({ value, title: label }))}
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
                    itemStyle={{ fontSize: 15, lineHeight: 20 }}
                    trigger={
                      <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                        <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flexShrink: 1 }}>
                          {logServiceLabel(logService())}
                        </Text>
                        <SelectChevron />
                      </View>
                    }
                  />
                  {busy() === "logs" ? (
                    <View testID="logs-loading" style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
                      <View class="animate-spin rounded-full border-2 border-primary/30 border-t-primary" style={{ width: 14, height: 14 }} />
                      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{tr("正在加载日志…", "Loading logs…")}</Text>
                    </View>
                  ) : null}
                </View>
                <InlineNotice testID="logs-feedback" text={logsNotice()} error={logsNoticeError()} />
                {busy() === "logs" ? null : log() ? (
                  <LogOutput text={log()} />
                ) : (
                  <View class="rounded-xl border border-border bg-muted" style={{ padding: 12 }}>
                    <Text class="text-muted-foreground" style={{ fontSize: 13 }}>
                      {tr("暂无日志输出。", "No output yet.")}
                    </Text>
                  </View>
                )}
              </DisclosureSection>

              <DisclosureSection
                icon={archiveIcon}
                title={tr("备份 / 恢复", "Backup / Restore")}
                subtitle={tr(`服务器 ${current()!.id} · 创建、查看与恢复备份。`, `Server ${current()!.id} · create, view and restore backups.`)}
                open={backupsOpen()}
                onToggle={() => {
                  const next = !backupsOpen();
                  backupsOpen.set(next);
                  if (next && current()) void refreshBackups(current()!.id);
                }}
                testID="backups-toggle"
              >
                <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
                  {tr(
                    `自动使用当前服务器 ${selected() || "—"} 与最新备份；无需选择来源或归档。`,
                    `Automatically uses the current server ${selected() || "—"} and its latest backup.`,
                  )}
                </Text>
                <View style={{ gap: 8 }}>
                  <PrimaryButton testID="backup-create" label={tr("创建备份", "Create backup")} tone="primary" onPress={createBackup} disabled={currentBusy() || !selected()}  busy={isBusyAction("backup-create")} />
                  <PrimaryButton testID="backup-load" label={tr("加载备份", "Load backups")} onPress={loadBackups} disabled={currentBusy()}  busy={isBusyAction("backup-list")} />
                </View>
                <InlineNotice testID="backup-feedback" text={backupNotice()} error={backupNoticeError()} />
                {backups().length === 0 ? (
                  <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
                    {tr("还没有备份。点击“创建备份”即可自动生成。", "No backups yet. Tap Create backup to make one.")}
                  </Text>
                ) : (backupsExpanded() ? backups() : backups().slice(0, 4)).map((item) => (
                  <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
                    {compactMiddle(item.archive, 36)} · {item.size} bytes · sha {item.sha256.slice(0, 12)} · {item.created_unix}
                  </Text>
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
                  <InlineNotice testID="backup-restore-feedback" text={backupRestoreNotice()} error={backupRestoreNoticeError()} />
                  {backupPending() ? (
                    <ConfirmPanel
                      testID="backup-restore"
                      cancelTestID="backup-restore-cancel"
                      title={tr("确认恢复备份？", "Restore backup?")}
                      message={tr("将用最新备份覆盖当前服务器的远端状态并重新部署，请确认重要数据已备份。", "This overwrites the current server state with the latest backup and redeploys it; make sure important data is backed up.")}
                      confirmLabel={tr("确认恢复（覆盖远端状态）", "Confirm restore (overwrites server)")}
                      onConfirm={() => void restoreBackup()}
                      onCancel={() => {
                        backupPending.set(false);
                        backupRestoreNotice.set("");
                        backupRestoreNoticeError.set(false);
                      }}
                      disabled={currentBusy() || !current()}
                      busy={isBusyAction("backup-restore")}
                    />
                  ) : (
                    <PrimaryButton
                      testID="backup-restore"
                      label={tr("恢复到当前服务器最新备份", "Restore latest backup to current server")}
                      tone="danger"
                      onPress={restoreBackup}
                      disabled={currentBusy() || !current()}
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
              ) : null}
            </View>
          ) : null}
          {tab() === "settings" ? (
            <View style={{ gap: 12 }}>
          <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600", paddingLeft: 4 }}>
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
                <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>{tr("当前云账户", "Current cloud account")}</Text>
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
                  itemStyle={{ fontSize: 15, lineHeight: 20 }}
                  trigger={
                    <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                      <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flexShrink: 1 }}>{accountOptionTitle(selectedCloudAccountLabel(), cloudProvider())}</Text>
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
                    onPress={() => run("cloud-managed", async () => { await refreshCloud(); cloudManagedNoticeError.set(false); cloudManagedNotice.set(tr("受管实例已刷新", "Managed instances refreshed")); })}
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
                  <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>
                    {tr("受管实例", "Managed instances")}
                  </Text>
                  {cloudManaged().length === 0 ? (
                    <View class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 4 }}>
                      <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "600" }}>
                        {tr("还没有受管实例", "No managed instances yet")}
                      </Text>
                      <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
                        {tr("使用连接页向导创建服务器后，会在这里显示实例、地区、配置与 IP。", "Instances created from the Connect wizard appear here with region, plan and IP.")}
                      </Text>
                    </View>
                  ) : (managedExpanded() ? cloudManaged() : cloudManaged().slice(0, 3)).map((item) => (
                    <View class="rounded-xl border border-border bg-muted" style={{ padding: 14, gap: 10 }}>
                      <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "flex-start", gap: 10 }}>
                        <View style={{ gap: 3, flexShrink: 1 }}>
                          <Text class="text-foreground" style={{ fontSize: 15, fontWeight: "700" }}>
                            {compactMiddle(item.label || item.server, 28)}
                          </Text>
                          <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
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
                            busy={isBusyAction("cloud-destroy")}
                          />
                        ) : (
                          <PrimaryButton
                            testID={`cloud-destroy-${item.server}`}
                            label={tr("销毁实例", "Destroy instance")}
                            tone="danger"
                            onPress={() => destroyCloud(item.server)}
                            disabled={currentBusy()}
                            busy={isBusyAction("cloud-destroy")}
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
                      <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
                        {tr("加载 Vultr 当前可用套餐；无需输入套餐 ID、地区或系统。", "Load available Vultr plans; no need to type plan IDs, regions or OS names.")}
                      </Text>
                      <PrimaryButton testID="cloud-plans-load" label={tr("加载套餐", "Load plans")} onPress={loadCloudPlans} disabled={currentBusy()}  busy={isBusyAction("cloud-plans")} />
                    </View>
                  ) : (
                    <>
                      <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                        <Text class="text-muted-foreground" style={{ fontSize: 13 }}>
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
                                <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "600" }}>
                                  {`${plan.vcpu_count} vCPU · ${plan.ram_mb} MB`}
                                </Text>
                                {index === 0 ? <Badge label={tr("推荐", "Recommended")} tone="info" /> : null}
                              </View>
                              <Text class="text-foreground" style={{ fontSize: 15, fontWeight: "700", flexShrink: 0 }}>
                                {`$${plan.monthly_usd.toFixed(2)}${tr("/月", "/mo")}`}
                              </Text>
                            </View>
                            <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
                              {tr("硬盘", "Disk")} {plan.disk_gb} GB · {tr("流量", "Transfer")} {plan.bandwidth_gb} GB · ${plan.hourly_usd.toFixed(3)}{tr("/小时", "/hour")}
                            </Text>
                            <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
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
                            label={english ? `Create for $${cloudPending()!.monthly_usd.toFixed(2)}/month` : `确认创建 $${cloudPending()!.monthly_usd.toFixed(2)}/月`}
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
                      <Text class={cloudNoticeError() ? "text-destructive" : "text-foreground"} style={{ fontSize: 13, lineHeight: 19 }}>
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
            {dnsAccountsEnabled() && dnsAccounts().length > 0 ? (
              <View style={{ gap: 6 }}>
                <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>{tr("当前解析账户", "Current DNS account")}</Text>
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
                  itemStyle={{ fontSize: 15, lineHeight: 20 }}
                  trigger={
                    <View class="rounded-xl border border-input bg-background active:bg-muted" style={{ minHeight: 46, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                      <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "500", flexShrink: 1 }}>{accountOptionTitle(selectedDnsAccountLabel(), dnsProvider())}</Text>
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
                    <Text class="text-muted-foreground" style={{ fontSize: 12, fontWeight: "600" }}>{tr("已授权区域", "Authorized zones")}</Text>
                    <Text class="text-foreground" style={{ fontSize: 13, lineHeight: 19 }}>{dnsZones().map((zone) => zone.domain).join("、")}</Text>
                  </View>
                ) : null}
                <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 18 }}>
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
                    <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "600" }}>
                      {tr(`添加 ${providerLabel(dnsProvider())} 账户`, `Add ${providerLabel(dnsProvider())} account`)}
                    </Text>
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
                <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
                  {tr("连接 Cloudflare 免费 DNS 后自动读取域名，无需输入根域名或 Zone ID。", "Connect Cloudflare free DNS to load zones automatically; no root domain or zone ID needed.")}
                </Text>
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
                    <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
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
                    <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                      {tr("Token 需要 Zone:Read 与 DNS:Edit 权限；保存后会自动列出可用域名。", "Token needs Zone:Read and DNS:Edit; zones load automatically after saving.")}
                    </Text>
                  </View>
                ) : null}
              </View>
            )}
            <InlineNotice testID="dns-account-feedback" text={dnsAccountNotice()} error={dnsAccountNoticeError()} />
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
                <Text class="text-muted-foreground" style={{ fontSize: 13, lineHeight: 19 }}>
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
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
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
                  <Text testID="billing-error" class="text-destructive" style={{ fontSize: 13, lineHeight: 19 }}>{billingError()}</Text>
                ) : null}
                {billingLoading() && !billing() ? (
                  <Text class="text-muted-foreground" style={{ fontSize: 13 }}>{tr("正在同步 Vultr 账单…", "Syncing Vultr billing…")}</Text>
                ) : null}
                {billing()?.account ? (
                  <>
                    <View style={{ flexDirection: compactForm() ? "column" : "row", gap: 10 }}>
                      <View testID="billing-metric-pending" class="rounded-xl border border-border bg-muted" style={{ flex: compactForm() ? undefined : 1, width: compactForm() ? "100%" : undefined, padding: 12, gap: 4 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{tr("本期待结算", "Unbilled")}</Text>
                        <Text class="text-foreground" style={{ fontSize: 20, fontWeight: "700", lineHeight: 26 }}>
                          {formatUsd(billing()!.account!.pending_charges)}
                        </Text>
                        <Text class="text-muted-foreground" style={{ fontSize: 11, lineHeight: 15 }}>
                          {tr("尚未出账的当前用量", "Current usage not yet invoiced")}
                        </Text>
                      </View>
                      <View testID="billing-metric-balance" class="rounded-xl border border-border bg-muted" style={{ flex: compactForm() ? undefined : 1, width: compactForm() ? "100%" : undefined, padding: 12, gap: 4 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{tr("账户余额", "Balance")}</Text>
                        <Text class="text-foreground" style={{ fontSize: 20, fontWeight: "700", lineHeight: 26 }}>
                          {formatUsd(billing()!.account!.balance)}
                        </Text>
                        <Text class="text-muted-foreground" style={{ fontSize: 11, lineHeight: 15 }}>
                          {tr("Vultr 账户可用余额", "Available Vultr balance")}
                        </Text>
                      </View>
                    </View>

                    <View class="rounded-xl border border-border" style={{ padding: 12, gap: 3 }}>
                      <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{tr("上次付款", "Last payment")}</Text>
                        <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "700" }}>
                          {billing()!.account!.last_payment_date ? formatUsd(billing()!.account!.last_payment_amount) : "—"}
                        </Text>
                      </View>
                      <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                        {billing()!.account!.last_payment_date
                          ? `${tr("付款日期", "Paid on")}：${billing()!.account!.last_payment_date}`
                          : tr("暂无付款记录", "No payment records yet")}
                      </Text>
                    </View>

                    <Text class="text-muted-foreground" style={{ fontSize: 11, lineHeight: 16 }}>
                      {tr("金额单位为 USD；数据实时来自 Vultr 账户，最终以 Vultr 发票为准。", "Amounts in USD; live from your Vultr account. Final charges follow Vultr invoices.")}
                    </Text>

                    <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                      <Text class="text-foreground" style={{ fontSize: 15, fontWeight: "700" }}>
                        {tr("本期用量明细", "Current usage")}
                      </Text>
                      <Badge label={`${(billing()!.pending ?? []).length}`} tone="muted" />
                    </View>
                    {(billing()!.pending ?? []).length === 0 ? (
                      <View class="rounded-xl border border-border bg-muted" style={{ padding: 12, gap: 4 }}>
                        <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "600" }}>
                          {tr("本期暂无待结算用量", "No usage to bill yet")}
                        </Text>
                        <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
                          {tr("新建实例的用量可能需要几分钟才会出现在这里。", "New instances may take a few minutes to appear here.")}
                        </Text>
                      </View>
                    ) : (pendingExpanded() ? (billing()!.pending ?? []) : (billing()!.pending ?? []).slice(0, 4)).map((item) => (
                      <View class="rounded-xl border border-border" style={{ padding: 12, gap: 5 }}>
                        <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "flex-start", gap: 8 }}>
                          <Text class="text-foreground" style={{ flex: 1, flexShrink: 1, fontSize: 14, fontWeight: "600", lineHeight: 19 }}>
                            {item.description || item.product || tr("用量项", "Usage")}
                          </Text>
                          <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "700", flexShrink: 0 }}>
                            {formatUsd(item.total)}
                          </Text>
                        </View>
                        <Text testID="billing-pending-detail" class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 18 }}>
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
                      <Text class="text-foreground" style={{ fontSize: 15, fontWeight: "700" }}>
                        {tr("历史账单与付款", "Billing history")}
                      </Text>
                      <Badge label={`${(billing()!.history ?? []).length}`} tone="muted" />
                    </View>
                    {(billing()!.history ?? []).length === 0 ? (
                      <View class="rounded-xl border border-border bg-muted" style={{ padding: 12 }}>
                        <Text class="text-muted-foreground" style={{ fontSize: 13 }}>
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
                              <Text class="text-foreground" style={{ flex: 1, flexShrink: 1, fontSize: 13, fontWeight: "600", lineHeight: 18 }}>
                                {entry.description || billingTypeLabel(entry.type)}
                              </Text>
                              <Text
                                class={entry.amount.trim().startsWith("-") ? "text-success" : "text-foreground"}
                                style={{ fontSize: 13, fontWeight: "700", flexShrink: 0 }}
                              >
                                {formatUsd(entry.amount)}
                              </Text>
                            </View>
                            <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                              <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                                {entry.date} · {billingTypeLabel(entry.type)}
                              </Text>
                              <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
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
              <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{localizeMessage(sshDetail())}</Text>
            ) : null}
            <InlineNotice testID="ssh-feedback" text={sshNotice()} error={sshNoticeError()} />
            {!sshConfigured() ? (
              <>
                <Text class="text-muted-foreground" style={{ fontSize: 12, lineHeight: 17 }}>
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
                <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                  {tr("公钥（添加到 VPS 的 authorized_keys 后即可连接）", "Public key (add to the VPS authorized_keys to connect)")}
                </Text>
                <Text class="text-foreground" style={{ fontSize: 11, fontFamily: "Menlo", userSelect: "text" }}>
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
              <Section icon={infoIcon} title={tr("关于 EasyNet", "About EasyNet")}>
                <Row label={tr("模式", "Mode")} value={tr("本地优先 · 无 EasyNet 账号", "Local-first · no EasyNet account")} />
                <Row label={tr("隐私", "Privacy")} value={tr("密钥与配置只保存在本机", "Keys and configs stay on this device")} />
                <Row label={tr("版本", "Version")} value="0.9.0" />
              </Section>
            </View>
          ) : null}

            </View>
          </View>
        </Scroll>
        {floatingTabs() ? <FloatingTabBar /> : null}
    </View>
  );
}

mount(App);
host.post("bridge.ready", { host: hostName() });
refresh();
