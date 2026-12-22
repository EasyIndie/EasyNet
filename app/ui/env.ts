import { computed, host, platform, signal, Storage } from "nsh";
import { adaptiveLayout, formLayoutRow } from "./layout";
import type { BillingItem, CloudAccount, DnsAccount, ServersResult } from "./types";

export const params = host.params as Record<string, unknown>;
export const localeTag = String(params.locale ?? "zh-Hans").toLowerCase();
export type Language = "zh" | "en";
const LANGUAGE_STORAGE_KEY = "easynet.language";
const initialLanguage: Language = localeTag.startsWith("en") ? "en" : "zh";
export const language = signal<Language>(initialLanguage);
export const english = computed(() => language() === "en");
export const tr = (zh: string, en: string) => (english() ? en : zh);
let languageChosen = false;
export function setLanguage(next: Language) {
  languageChosen = true;
  language.set(next);
  try {
    void Storage.setItem(LANGUAGE_STORAGE_KEY, next).catch(() => {});
  } catch {
    // Storage is best-effort; the language still applies for this session.
  }
}
try {
  void Storage.getItem(LANGUAGE_STORAGE_KEY)
    .then((stored) => {
      if (!languageChosen && (stored === "zh" || stored === "en")) language.set(stored);
    })
    .catch(() => {});
} catch {
  // Ignore unavailable storage.
}
export const isAndroid = platform.os === "android";
export const isAppleMobile = platform.os === "ios" && !platform.desktop;
// Geometry tokens are shared across hosts; Android keeps elevation as its platform skin.
export const cardRadius = 16;
export const controlRadius = 12;
export const androidCard = { elevation: 1 };

export function compactForm(): boolean {
  return adaptiveLayout().compactForm;
}

export function wideShell(): boolean {
  const shell = adaptiveLayout().shell;
  return shell === "sidebar" || shell === "tv-tabs";
}

export function wideLayout(): boolean {
  return adaptiveLayout().split;
}

export function contentMaxWidth(): number {
  return adaptiveLayout().contentMaxWidth;
}

export function formRowStyle() {
  return formLayoutRow();
}
export function formatUsd(amount: string): string {
  const text = amount.trim();
  return text.startsWith("-") ? `-$${text.slice(1)}` : `$${text}`;
}

export function formatSyncedTime(unixSeconds: number): string {
  if (!unixSeconds) return "—";
  const date = new Date(unixSeconds * 1000);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

export function formatBillingUnit(unit: string): string {
  const value = unit.trim().toLowerCase();
  if (value === "hours" || value === "hour" || value === "hr") return tr("小时", "hour");
  if (value === "gb" || value === "gb_month") return "GB";
  if (value === "months" || value === "month") return tr("月", "month");
  return unit.trim() || tr("单位", "unit");
}

export function formatBillingNumber(value: number): string {
  if (!Number.isFinite(value)) return "0";
  return Number.isInteger(value) ? String(value) : String(Math.round(value * 100) / 100);
}

export function billingTypeLabel(kind: string): string {
  const value = kind.trim().toLowerCase();
  if (value === "invoice") return tr("账单", "Invoice");
  if (value === "payment") return tr("付款", "Payment");
  if (value === "credit") return tr("退款/抵扣", "Credit");
  if (value === "charge" || value === "debit") return tr("扣费", "Charge");
  return kind || tr("记录", "Entry");
}

export function billingItemDetail(item: BillingItem): string {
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
export function localizeMessage(raw: string): string {
  if (!english() || !raw) return raw;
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
export function errorText(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

const COUNTRY_NAMES_ZH: Record<string, string> = {
  AE: "阿联酋", AR: "阿根廷", AT: "奥地利", AU: "澳大利亚", BE: "比利时", BG: "保加利亚",
  BR: "巴西", CA: "加拿大", CH: "瑞士", CL: "智利", CN: "中国", CO: "哥伦比亚", CZ: "捷克",
  DE: "德国", DK: "丹麦", EE: "爱沙尼亚", EG: "埃及", ES: "西班牙", FI: "芬兰", FR: "法国",
  GB: "英国", GR: "希腊", HK: "中国香港", HR: "克罗地亚", HU: "匈牙利", ID: "印度尼西亚",
  IE: "爱尔兰", IL: "以色列", IN: "印度", IT: "意大利", JP: "日本", KE: "肯尼亚", KR: "韩国",
  KZ: "哈萨克斯坦", LT: "立陶宛", LU: "卢森堡", LV: "拉脱维亚", MO: "中国澳门", MX: "墨西哥",
  MY: "马来西亚", NG: "尼日利亚", NL: "荷兰", NO: "挪威", NZ: "新西兰", PE: "秘鲁",
  PH: "菲律宾", PK: "巴基斯坦", PL: "波兰", PT: "葡萄牙", RO: "罗马尼亚", RS: "塞尔维亚",
  SA: "沙特阿拉伯", SE: "瑞典", SG: "新加坡", SI: "斯洛文尼亚", SK: "斯洛伐克", TH: "泰国",
  TR: "土耳其", TW: "中国台湾", UA: "乌克兰", US: "美国", VN: "越南", ZA: "南非",
};

export function countryFlag(code?: string | null): string {
  const upper = (code ?? "").trim().toUpperCase();
  if (!/^[A-Z]{2}$/.test(upper)) return "";
  return String.fromCodePoint(0x1f1e6 + upper.charCodeAt(0) - 65, 0x1f1e6 + upper.charCodeAt(1) - 65);
}

export function countryLabel(code?: string | null, fallback?: string | null): string {
  const upper = (code ?? "").trim().toUpperCase();
  const fallbackName = (fallback ?? "").trim();
  if (!/^[A-Z]{2}$/.test(upper)) return fallbackName;
  const name = english() ? (fallbackName || upper) : (COUNTRY_NAMES_ZH[upper] || fallbackName || upper);
  const flag = countryFlag(upper);
  return flag ? `${flag} ${name}` : name;
}

export function hasFlagEmoji(text: string): boolean {
  for (let index = 0; index < text.length; index += 1) {
    const first = text.codePointAt(index) ?? 0;
    if (first >= 0x1f1e6 && first <= 0x1f1ff) {
      const nextIndex = first > 0xffff ? index + 2 : index + 1;
      const second = text.codePointAt(nextIndex) ?? 0;
      if (second >= 0x1f1e6 && second <= 0x1f1ff) return true;
      index = nextIndex - 1;
    }
  }
  return false;
}

export function withCountryFlag(name: string, code?: string | null): string {
  const trimmed = name.trim();
  if (!code || hasFlagEmoji(trimmed)) return trimmed;
  const flag = countryFlag(code);
  return flag ? `${flag} ${trimmed}` : trimmed;
}

export function compactWithFlag(id: string, code?: string | null, max = 22): string {
  const flag = countryFlag(code);
  return flag ? `${flag} ${compactMiddle(id, Math.max(8, max - 4))}` : compactMiddle(id, max);
}

export function friendlyError(error: unknown): string {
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
  if (/未向应用开放摄像头|没有可用摄像头|未开放摄像头/i.test(raw)) {
    return tr("当前设备系统未向应用开放摄像头（如 PICO 4），请改用订阅链接导入，或选择包含订阅二维码的图片。", "This device does not expose its camera to third-party apps (for example PICO 4). Import a subscription URL instead, or choose an image containing the subscription QR code.");
  }
  if (/图片中未识别到订阅二维码/i.test(raw)) {
    return tr("图片中未识别到订阅二维码。请换一张清晰图片，或改用订阅链接导入。", "No subscription QR code was found in the image. Choose a clearer image, or import a subscription URL instead.");
  }
  if (/已取消选择二维码图片/i.test(raw)) {
    return tr("已取消选择二维码图片；也可以改用订阅链接导入。", "QR image selection was cancelled. You can also import a subscription URL instead.");
  }
  if (/已取消 Cloudflare 登录|canceledLogin/i.test(raw)) {
    return tr("已取消 Cloudflare 登录，请重试；也可以改用 API Token。", "Cloudflare sign-in was cancelled. Try again, or use an API Token instead.");
  }
  if (/login\.error\.captcha|turnstile|captcha|Complete the Turnstile|verify you are human|challenge/i.test(raw)) {
    return tr(
      "Cloudflare 登录未能完成：当前设备或网络无法通过 Cloudflare 的人机验证（Turnstile）。已切换到 API Token 方式；请在 My Profile → API Tokens 创建 Token 后粘贴（需要 Zone:Read 与 DNS:Edit 权限）。",
      "Cloudflare sign-in could not complete: this device or network could not pass Cloudflare's human verification (Turnstile). Switched to the API Token option; create a token under My Profile → API Tokens and paste it here (Zone:Read and DNS:Edit).",
    );
  }
  if (/未返回授权页面/i.test(raw)) {
    return tr(
      "Cloudflare 登录未返回授权结果（可能卡在登录验证或页面跳转）。已切换到 API Token 方式；请改用 Cloudflare API Token 配置 DNS。",
      "Cloudflare sign-in did not return an authorization result (it may be stuck on verification or navigation). Switched to the API Token option; use a Cloudflare API Token for DNS instead.",
    );
  }
  if (/Cloudflare 登录已在进行中/i.test(raw)) {
    return tr("Cloudflare 登录已在进行中，请稍后重试。", "A Cloudflare sign-in is already in progress. Try again shortly.");
  }
  if (/没有进行中的 Cloudflare 登录|Cloudflare 登录超时/i.test(raw)) {
    return tr("Cloudflare 登录已失效或超时，请重试；也可以改用 API Token。", "Cloudflare sign-in expired or timed out. Try again, or use an API Token instead.");
  }
  if (/Cloudflare 登录失败|Cloudflare 未返回授权码|Cloudflare 登录校验失败/i.test(raw)) {
    return english() ? `${raw} Try again, or use an API Token instead.` : `${raw} 可重试，或改用 API Token。`;
  }
  if (/Cloudflare API|no Cloudflare zones|Cloudflare zone .*not found|Cloudflare.*(?:token|zone|DNS)/i.test(raw)) {
    if (/9109|Invalid access token/i.test(raw)) {
      return tr(
        "Cloudflare 拒绝了 API Token（错误 9109：Token 无效或缺少权限）。请在 Cloudflare 创建 Token 时同时添加 Zone:Read 与 DNS:Edit 权限（免费 DNS 权限即可，作用域选全部区域或目标域名），并完整粘贴后重试。",
        "Cloudflare rejected the API Token (error 9109: invalid token or missing permissions). Create a token with both Zone:Read and DNS:Edit permissions (free DNS permissions are enough; scope it to all zones or the target domain), paste it completely, and try again.",
      );
    }
    return tr(
      "Cloudflare API Token 无效或权限不足：请确认 Token 有效且同时拥有 Zone:Read 与 DNS:Edit 权限（免费 DNS 权限即可），并完整粘贴后重试。",
      "The Cloudflare API Token is invalid or lacks permissions. Make sure it is valid and has both Zone:Read and DNS:Edit (free DNS permissions are sufficient), then paste it completely and try again.",
    );
  }
  if (/cloudflare|zone.*not found|dns.*record/i.test(raw) && /\b(401|403|404)\b|unauthorized|forbidden|invalid|not found|OAuth/i.test(raw)) {
    return tr("Cloudflare 授权或域名配置失败：请确认已登录并授权免费 DNS 权限（Zone:Read / DNS:Read / DNS:Write），域名已托管在 Cloudflare 免费版。", "Cloudflare authorization or DNS setup failed. Make sure you signed in and granted free DNS permissions (Zone:Read / DNS:Read / DNS:Write), and that the domain is on Cloudflare’s free plan.");
  }
  if (!/cloudflare/i.test(raw) && /\b(401|403)\b|unauthorized|forbidden|invalid api|invalid key|api key.*invalid/i.test(raw)) {
    return tr("Vultr API Key 无效或权限不足（区分大小写，请完整粘贴；创建 Key 时请选择 All APIs 读写权限），请检查或到设置页更新 Key 后重试。", "The Vultr API key is invalid or lacks permissions (case-sensitive — paste it exactly; choose All APIs when creating the key). Check it or update it in Settings and try again.");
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
  if (/当前无法连接（实例可能已销毁|instance may have been destroyed|主机密钥已变化|主机密钥尚未信任/i.test(raw)) {
    return tr("服务器当前不可达，实例可能已销毁、网络不可用或 SSH 端口被阻止。请确认服务器实例仍在运行；如果实例已销毁，请在服务器页移除该条目。", "The server is unreachable: the instance may have been destroyed, the network is unavailable, or SSH is blocked. Check that the instance is running; if it was destroyed, remove the server entry in Servers.");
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
    if (!english()) return raw;
    if (/5 MB/.test(raw)) return "Subscription is larger than the 5 MB limit.";
    if (/必须使用 HTTPS/.test(raw)) return "Subscription URLs must use HTTPS.";
    if (/私有或本地网络/.test(raw)) return "The subscription host resolves to a private or local network and was blocked.";
    if (/订阅请求失败/.test(raw)) return "Could not fetch the subscription. Check the URL and network.";
    return "Invalid or unsupported subscription URL/content.";
  }
  if (/服务器尚未完成部署|服务器脚本版本过旧/.test(raw)) {
    if (!english()) return raw;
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
export function busyText(key: string): string {
  const labels: Record<string, string> = {
    "add": tr("添加服务器", "Add server"),
    "remove": tr("移除服务器", "Remove server"),
    "probe": tr("探测主机密钥", "Probe host key"),
    "trust": tr("信任主机密钥", "Trust host key"),
    "check": tr("预检查服务器", "Check server"),
    "fetch": tr("获取客户端配置", "Fetch profile"),
    "routing-set": tr("保存分流模式", "Save routing mode"),
    "routing-status": tr("检测分流规则集", "Check rule set"),
    "routing-enable": tr("构建分流规则集", "Build rule set"),
    "deploy": tr("重新部署服务器", "Redeploy server"),
    "status": tr("加载服务状态", "Load status"),
    "logs": tr("加载日志", "Load logs"),
    "subscription-links": tr("获取订阅链接", "Load subscription links"),
    "clipboard-write": tr("复制订阅链接", "Copy subscription link"),
    "profile-import": tr("导入订阅", "Import subscription"),
    "profile-scan": tr("扫描订阅二维码", "Scan subscription QR"),
    "profile-refresh": tr("刷新订阅", "Refresh subscription"),
    "profile-select": tr("切换节点", "Select node"),
    "profile-connect": tr("连接 VPN", "Connect VPN"),
    "profile-disconnect": tr("断开 VPN", "Disconnect VPN"),
    "profile-copy": tr("复制订阅链接", "Copy subscription link"),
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
export const LONG_BUSY_KEYS = new Set([
  "wizard-create",
  "cloud-create",
  "wizard-deploy",
  "wizard-temp",
  "deploy",
  "wizard-dns",
  "dns-set",
  "dns-fallback-temp",
  "routing-enable",
]);
export function compactMiddle(value: string, max = 44): string {
  const text = value.trim();
  if (text.length <= max) return text;
  const head = Math.ceil(max / 2) - 1;
  const tail = Math.floor(max / 2) - 1;
  return `${text.slice(0, head)}…${text.slice(-tail)}`;
}
export function vpnBadgeLabel(status: string): string {
  if (status === "connected") return tr("已连接", "Connected");
  if (status === "authorizing") return tr("等待授权", "Authorize VPN");
  if (status === "connecting" || status === "disconnecting") return tr("连接中", "Connecting");
  if (status === "error") return tr("连接失败", "Connection failed");
  return tr("未连接", "Not connected");
}
export function accountOptionTitle(label: string, provider: string): string {
  const providerName = providerLabel(provider);
  const clean = (label ?? "").trim();
  if (!clean) return providerName;
  const lower = clean.toLowerCase();
  const providerLower = providerName.toLowerCase();
  if (lower === providerLower) return `${providerName} · ${tr("默认", "Default")}`;
  if (lower.startsWith(providerLower)) return clean;
  return `${clean} · ${providerName}`;
}

export function nextAccountLabel(providerName: string, existing: { label: string }[]): string {
  const base = providerName === "vultr" ? "Vultr" : providerName === "cloudflare" ? "Cloudflare" : providerName;
  const used = new Set(existing.map((account) => account.label.trim().toLowerCase()));
  let n = 2;
  while (used.has(`${base} ${n}`.toLowerCase())) n += 1;
  return `${base} ${n}`;
}

export function providerLabel(provider?: string | null): string {
  const value = (provider ?? "").trim().toLowerCase();
  if (value === "vultr") return "Vultr";
  if (value === "cloudflare") return "Cloudflare";
  return tr("手动 VPS", "Manual VPS");
}

export function dnsCleanupSuffix(cleanup: ServersResult["dns_cleanup"]): string {
  if (!cleanup?.host) return "";
  if (cleanup.error) {
    return english()
      ? ` Old DNS record cleanup failed for ${cleanup.host}: ${cleanup.error}`
      : `；旧域名 ${cleanup.host} 的 Cloudflare 记录清理失败：${cleanup.error}`;
  }
  return english()
    ? ` Removed ${cleanup.removed ?? 0} old DNS record(s) for ${cleanup.host}.`
    : `；已清理旧域名 ${cleanup.host} 的 ${cleanup.removed ?? 0} 条 Cloudflare DNS 记录。`;
}

export function delay(ms: number): Promise<void> {
  return new Promise((resolve) => {
    if (typeof setTimeout !== "function") {
      resolve();
      return;
    }
    setTimeout(() => resolve(), ms);
  });
}
