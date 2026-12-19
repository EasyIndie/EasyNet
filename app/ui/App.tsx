import { computed, host, mount, Scroll, signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";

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
};

type ServersResult = {
  servers?: ServerInfo[];
  vpn?: VPN;
  mode?: string;
  state_dir?: string;
  message?: string;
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
type CostEntry = { id: number; date: string; server: string; amount: string; currency: string; note: string };
type CostListResult = { entries?: CostEntry[]; totals?: { currency: string; total: string }[] };
type BackupItem = { archive: string; created_unix: number; size: number; sha256: string; env_keys: string[] };
type BackupListResult = { id?: string; backups?: BackupItem[] };
type DnsStatus = { configured?: boolean; provider?: string; oauth?: boolean; zones?: { domain: string; zone_id: string }[]; message?: string };
type DnsResult = { message?: string; host?: string; ip?: string; action?: string; removed_aaaa?: number };

const params = host.params as Record<string, unknown>;
const hostName = signal(String(params.host ?? "unknown"));
const hostMode = signal(String(params.mode ?? "tun"));
const servers = signal<ServerInfo[]>([]);
const selected = signal("");
const vpn = signal<VPN>({ status: "disconnected" });
const busy = signal("");
const message = signal("");
const error = signal("");
const log = signal("");
const probe = signal<ProbeResult | null>(null);
const findings = signal<Finding[]>([]);
const envPath = signal("");
const sourcePath = signal(String(params.source_dir ?? ""));
const profile = signal("compat");
const newName = signal("");
const newHost = signal("");
const newPort = signal("22");
const newUser = signal("root");
const logService = signal("");
const sshConfigured = signal(false);
const sshDetail = signal("");
const sshKey = signal("");
const cloudConfigured = signal(false);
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
const dnsConfigured = signal(false);
const dnsZones = signal<{ domain: string; zone_id: string }[]>([]);
const dnsDomain = signal("");
const dnsToken = signal("");
const dnsZoneId = signal("");
const dnsHost = signal("");
const dnsIp = signal("");
const dnsPending = signal(false);
const costs = signal<CostEntry[]>([]);
const costTotals = signal<{ currency: string; total: string }[]>([]);
const costServer = signal("");
const costAmount = signal("");
const costCurrency = signal("");
const costDate = signal("");
const costNote = signal("");
const backups = signal<BackupItem[]>([]);
const backupSource = signal("");
const backupArchive = signal("latest");
const backupPending = signal(false);
const tab = signal<"connect" | "servers" | "settings">("connect");
const wizardAdd = signal(false);
const wizardStep = signal<"idle" | "created" | "deployed" | "done">("idle");
const wizardPlan = signal<CloudPlan | null>(null);
const wizardRegion = signal("");
const wizardServerId = signal("");
const wizardHost = signal("");
const wizardDomain = signal("");
const wizardZone = signal("");
const wizardDnsToken = signal("");
const wizardOwnDomain = signal(false);
const wizardRebuildConfirm = signal(false);
const wizardTokenFallback = signal(false);
const oauthAvailable = signal(String(params.cloudflare_oauth ?? "") === "1");
const progressStart = signal(0);
const progressNow = signal(0);

function errorText(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

function friendlyError(error: unknown): string {
  const raw = errorText(error);
  if (/SSH authentication failed|Username\/PublicKey combination invalid|publickey/i.test(raw)) {
    return "服务器拒绝了应用的 SSH 密钥（常见于旧版本创建的实例使用了同名旧密钥）。请点击下方“服务器连接异常？销毁并重新创建”，或到高级设置销毁后重新创建；新版本已修复该问题。";
  }
  if (/Cloudflare 登录页加载超时|Cloudflare 登录超时|无法打开 Cloudflare 登录页|dash\.cloudflare\.com/i.test(raw)) {
    return "当前网络无法打开 Cloudflare 登录页（常见于中国大陆网络）。已切换到 API Token 方式；请在有代理/海外网络创建 Token 后粘贴，或改用手动解析 / 免费临时域名。";
  }
  if (/已取消 Cloudflare 登录|canceledLogin|Cloudflare 登录已在进行中/i.test(raw)) {
    return "已取消或正在进行 Cloudflare 登录，请重试；也可以改用 API Token。";
  }
  if (/Cloudflare 登录失败|Cloudflare 未返回授权码|Cloudflare 登录校验失败/i.test(raw)) {
    return `${raw} 可重试，或改用 API Token。`;
  }
  if (/cloudflare|zone.*not found|dns.*record/i.test(raw) && /\b(401|403|404)\b|unauthorized|forbidden|invalid|not found|OAuth/i.test(raw)) {
    return "Cloudflare 授权或域名配置失败：请确认已登录并授权免费 DNS 权限（Zone:Read / DNS:Read / DNS:Write），域名已托管在 Cloudflare 免费版。";
  }
  if (/\b(401|403)\b|unauthorized|forbidden|invalid api|invalid key|api key.*invalid/i.test(raw)) {
    return "Vultr API Key 无效或权限不足，请检查 Key 后重试。";
  }
  if (/timed out waiting for instance|is not active|not ready/i.test(raw)) {
    return "服务器仍在启动或暂时无法连接，请等待 1–2 分钟后重试；如果已创建成功，可在“高级”中查看实例。";
  }
  if (/created, but SSH trust failed/i.test(raw)) {
    return "服务器已创建，但 SSH 连接尚未就绪。请稍后重试，不要重复创建实例。";
  }
  if (/preflight failed/i.test(raw)) {
    return "服务器预检未通过，尚未修改服务器。请确认系统版本和资源符合要求后重试。";
  }
  if (/deploy\.sh exited/i.test(raw)) {
    return "服务器部署失败。请确认域名已解析到上面的服务器 IP、服务器网络正常，然后重试。";
  }
  if (/does not contain server\/deploy\.sh|source.*not found/i.test(raw)) {
    return "应用内缺少部署源码，请使用最新版本，或到“高级”设置源码目录。";
  }
  if (/HOST KEY CHANGED|fingerprint|untrusted/i.test(raw)) {
    return "服务器主机指纹尚未信任或发生变化，请到“高级”中检查主机指纹后重试。";
  }
  if (/public_key|OpenSSH public key/i.test(raw)) {
    return "SSH 密钥生成失败，请重试，或到“高级”中导入 SSH 私钥。";
  }
  if (/unknown plan|unknown region|not available in/i.test(raw)) {
    return "所选套餐在目标地区不可用，请重新查询推荐套餐。";
  }
  if (/already exists|already in inventory/i.test(raw)) {
    return "已有同名服务器或实例，请不要重复创建；可在“高级”中查看和管理已有实例。";
  }
  if (/Dns Failed|failed to lookup|nodename nor servname|HTTP transport error|Network is unreachable|No route to host|Connection refused|TLS handshake|SSL handshake/i.test(raw)) {
    return "网络连接失败。请确认手机已允许 EasyNet 使用无线数据/蜂窝网络，并检查网络后重试。";
  }
  return raw;
}

function busyText(key: string): string {
  const labels: Record<string, string> = {
    "wizard-price": "查询推荐套餐",
    "wizard-create": "创建 Vultr 服务器",
    "wizard-deploy": "部署并连接",
    "wizard-dns": "配置 DNS 并部署",
    "wizard-oauth": "登录 Cloudflare",
    "wizard-rebuild": "销毁并重建服务器",
    "cloud-price": "查询套餐价格",
    "cloud-create": "创建 Vultr 服务器",
    "cloud-key": "保存 Vultr API Key",
    "deploy": "部署服务器",
    "fetch": "获取客户端配置",
    "connect": "连接",
    "disconnect": "断开连接",
    "ssh": "保存 SSH 密钥",
    "backup-create": "创建备份",
    "backup-restore": "恢复备份",
    "cost-add": "添加成本记录",
  };
  return labels[key] ?? key;
}

const LONG_BUSY_KEYS = new Set([
  "wizard-create",
  "cloud-create",
  "wizard-deploy",
  "deploy",
  "wizard-dns",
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

function appendLog(text: string) {
  if (!text) return;
  log.update((current) => current + text);
}

host.on<VPN>("vpn.status", (payload) => {
  vpn.set(payload);
});

host.on<DeployLog>("deploy.log", (payload) => {
  if (payload.text) appendLog(payload.text);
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

async function refreshCloud() {
  try {
    const status = await host.call<CloudStatus>("cloud.status", { provider: "vultr" }, { timeout: 15000 });
    cloudConfigured.set(Boolean(status.configured));
    if (status.configured) {
      const managed = await host.call<CloudManagedResult>("cloud.managed", null, { timeout: 15000 });
      cloudManaged.set(managed.instances ?? []);
    } else {
      cloudManaged.set([]);
    }
  } catch {
    cloudConfigured.set(false);
    cloudManaged.set([]);
  }
}

async function refreshDns() {
  try {
    const status = await host.call<DnsStatus>("dns.status", null, { timeout: 15000 });
    dnsConfigured.set(Boolean(status.configured));
    const zones = status.zones ?? [];
    dnsZones.set(zones);
    if (status.configured && zones.length > 0) {
      if (!wizardZone().trim()) wizardZone.set(zones[0].domain);
      if (!wizardDomain().trim()) wizardDomain.set(`vpn.${zones[0].domain}`);
    }
  } catch {
    dnsConfigured.set(false);
    dnsZones.set([]);
  }
}

async function refreshCosts() {
  try {
    const result = await host.call<CostListResult>("cost.list", null, { timeout: 15000 });
    costs.set(result.entries ?? []);
    costTotals.set(result.totals ?? []);
  } catch {
    costs.set([]);
    costTotals.set([]);
  }
}

async function refreshBackups(serverId = "") {
  const id = backupSource().trim() || serverId || selected();
  if (!id) {
    backups.set([]);
    return;
  }
  if (!backupSource()) backupSource.set(id);
  try {
    const result = await host.call<BackupListResult>("backup.list", { id }, { timeout: 15000 });
    backups.set(result.backups ?? []);
  } catch {
    backups.set([]);
  }
}

async function refresh() {
  error.set("");
  try {
    const result = await host.call<ServersResult>("servers.list", null, { timeout: 15000 });
    applyServers(result);
    message.set("");
    await Promise.all([refreshSsh(), refreshCloud(), refreshDns(), refreshCosts()]);
  } catch (err) {
    error.set(friendlyError(err));
  }
}

async function run(label: string, action: () => Promise<void>) {
  busy.set(label);
  message.set("");
  error.set("");
  if (LONG_BUSY_KEYS.has(label)) startProgressTimer();
  try {
    await action();
  } catch (err) {
    error.set(friendlyError(err));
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

function Row(props: { label: string; value: string }) {
  return (
    <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8, width: "100%", maxWidth: "100%" }}>
      <Text class="text-muted-foreground" style={{ fontSize: 13, flexShrink: 0 }}>{props.label}</Text>
      <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "500", flexShrink: 1, textAlign: "right" }}>{props.value}</Text>
    </View>
  );
}

function Section(props: { title: string; children?: any }) {
  return (
    <View
      class="rounded-xl border border-border bg-card"
      style={{ padding: 14, gap: 10, width: "100%", maxWidth: "100%" }}
    >
      <Text class="text-foreground" style={{ fontSize: 15, fontWeight: "600" }}>{props.title}</Text>
      {props.children}
    </View>
  );
}

function PrimaryButton(props: { label: string; onPress: () => void; disabled?: boolean; tone?: "primary" | "secondary" | "danger"; testID?: string }) {
  const tone = props.tone ?? "secondary";
  const bg = tone === "primary" ? "bg-primary" : tone === "danger" ? "bg-destructive" : "border border-border bg-background";
  const fg = tone === "primary" ? "text-primary-foreground" : tone === "danger" ? "text-primary-foreground" : "text-foreground";
  return (
    <Button
      testID={props.testID}
      disabled={props.disabled}
      onPress={props.onPress}
      class={`rounded-md ${bg}`}
      style={{ paddingLeft: 12, paddingRight: 12, paddingTop: 7, paddingBottom: 7, opacity: props.disabled ? 0.5 : 1, maxWidth: "100%", flexShrink: 1 }}
    >
      <Text class={fg} style={{ fontSize: 13, fontWeight: "500", flexShrink: 1 }}>{props.label}</Text>
    </Button>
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
  onSubmit?: () => void;
}) {
  return (
    <View style={{ flex: props.grow ? 1 : undefined, gap: 4, minWidth: props.grow ? 120 : 0, maxWidth: "100%", flexShrink: 1 }}>
      <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{props.label}</Text>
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
        class="rounded-md border border-input bg-background text-foreground"
        style={{ height: 32, paddingLeft: 8, paddingRight: 8, fontSize: 13, minWidth: 0, maxWidth: "100%" }}
      />
    </View>
  );
}

const current = computed(() => selectedServer());
const probeValue = computed(() => probe());
const connected = computed(() => vpn().status === "connected");
const currentBusy = computed(() => busy() !== "");
const waitElapsed = computed(() => {
  const start = progressStart();
  if (!start) return 0;
  return Math.max(0, Math.floor((progressNow() - start) / 1000));
});
const waitPhase = computed(() => {
  const key = busy();
  const elapsed = waitElapsed();
  if (key === "wizard-create" || key === "cloud-create") {
    if (elapsed < 5) return "正在向 Vultr 提交创建请求…";
    if (elapsed < 18) return "Vultr 正在分配服务器并启动系统…";
    return "正在等待系统启动并完成 SSH 主机信任（通常 1–3 分钟）…";
  }
  if (key === "wizard-deploy" || key === "deploy") {
    if (elapsed < 5) return "正在检查服务器连接并准备部署…";
    if (elapsed < 25) return "正在上传部署脚本并安装服务…";
    return "正在启动服务并拉取客户端配置（通常 1–3 分钟）…";
  }
  if (key === "wizard-dns") {
    if (elapsed < 2) return "正在保存 Cloudflare 配置并添加 A 记录…";
    if (elapsed < 5) return "DNS 已提交，等待解析生效…";
    if (elapsed < 25) return "正在上传部署脚本并安装服务…";
    return "正在启动服务、拉取客户端配置并连接…";
  }
  return "";
});
const vpnStatusText = computed(() => {
  const status = vpn().status;
  if (status === "connected") return "已连接";
  if (status === "connecting") return "正在连接";
  if (status === "disconnected") return "未连接";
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
const wizardDnsReady = computed(() => {
  if (dnsConfigured()) return true;
  if (oauthAvailable() && !wizardTokenFallback()) return false;
  return wizardDnsToken().trim() !== "";
});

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
      message.set("server added");
    });

  const removeServer = (id: string) =>
    run("remove", async () => {
      const result = await host.call<ServersResult>("server.remove", { id }, { timeout: 15000 });
      applyServers(result);
      probe.set(null);
      findings.set([]);
      message.set("server removed from inventory");
    });

  const probeServer = (id: string) =>
    run("probe", async () => {
      const result = await host.call<ProbeResult>("server.probe", { id }, { timeout: 0 });
      probe.set(result);
      message.set(result.trust === "trusted" ? "host key is already trusted" : "host key fetched");
    });

  const trustServer = (id: string) => {
    const currentProbe = probe();
    if (!currentProbe || currentProbe.id !== id) {
      message.set("probe the host key first");
      return;
    }
    return run("trust", async () => {
      const result = await host.call<ServersResult>(
        "server.trust",
        { id, fingerprint: currentProbe.fingerprint },
        { timeout: 0 },
      );
      applyServers(result);
      const refreshed = await host.call<ProbeResult>("server.probe", { id }, { timeout: 0 });
      probe.set(refreshed);
      message.set(result.message ?? "trusted");
    });
  };

  const checkServer = (id: string) =>
    run("check", async () => {
      const result = await host.call<CheckResult>("server.check", { id }, { timeout: 0 });
      findings.set(result.findings);
      message.set(result.blocking ? "preflight has blocking failures" : "server is ready for deployment");
    });

  const fetchProfile = (id: string) =>
    run("fetch", async () => {
      const result = await host.call<ServersResult>("profile.fetch", { id }, { timeout: 0 });
      applyServers(result);
      appendLog(result.message ? `${result.message}\n` : "");
      message.set(result.message ?? "profile fetched");
    });

  const deployServer = (id: string) =>
    run("deploy", async () => {
      if (!envPath().trim()) throw new Error("enter the path to a mode-600 .env file");
      log.set("");
      const result = await host.call<ServersResult>(
        "deploy.start",
        { id, env_path: envPath(), profile: profile(), source: sourcePath() },
        { timeout: 0 },
      );
      applyServers(result);
      message.set(result.message ?? "deployed");
    });

  const statusServer = (id: string) =>
    run("status", async () => {
      const result = await host.call<TextResult>("server.status", { id }, { timeout: 0 });
      log.set(result.text);
      message.set("status loaded");
    });

  const logsServer = (id: string) =>
    run("logs", async () => {
      const result = await host.call<TextResult>(
        "server.logs",
        { id, service: logService() },
        { timeout: 0 },
      );
      log.set(result.text);
      message.set("logs loaded");
    });

  const connect = (id: string) =>
    run("connect", async () => {
      const payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
      vpn.set(payload);
      message.set(
        payload.status === "connected"
          ? `已连接到 ${payload.server ?? id}（${payload.mode ?? hostMode()}）`
          : payload.detail ?? `VPN status: ${payload.status}`,
      );
    });

  const disconnect = () =>
    run("disconnect", async () => {
      const payload = await host.call<VPN>("vpn.disconnect", null, { timeout: 15000 });
      vpn.set(payload);
      message.set("已断开连接");
    });

  const toggleVpn = () => {
    if (connected()) {
      void disconnect();
      return;
    }
    const server = current();
    if (server) void connect(server.id);
  };

  const importSshKey = () =>
    run("ssh", async () => {
      const key = sshKey();
      if (!key.trim()) throw new Error("请粘贴未加密的 SSH 私钥");
      const result = await host.call<SshResult>("ssh.import_key", { key }, { timeout: 15000 });
      sshKey.set("");
      await refreshSsh();
      message.set(result.message ?? "SSH 私钥已保存");
    });

  const removeSshKey = () =>
    run("ssh", async () => {
      const result = await host.call<SshResult>("ssh.remove_key", null, { timeout: 15000 });
      await refreshSsh();
      message.set(result.message ?? "SSH 私钥已删除");
    });

  const saveCloudKey = () =>
    run("cloud-key", async () => {
      if (!cloudKey().trim()) throw new Error("请输入 Vultr API Key");
      const result = await host.call<SshResult>("cloud.auth", { provider: "vultr", key: cloudKey() }, { timeout: 15000 });
      cloudKey.set("");
      await refreshCloud();
      message.set(result.message ?? "Vultr API Key 已保存");
    });

  const loadCloudPlans = () =>
    run("cloud-plans", async () => {
      const result = await host.call<CloudPlansResult>(
        "cloud.plans",
        { provider: "vultr", ipv4: true, region: cloudRegion().trim() || undefined, limit: 20 },
        { timeout: 30000 },
      );
      cloudPlans.set(result.plans ?? []);
      message.set(`已加载 ${result.plans?.length ?? 0} 个可用套餐`);
    });

  const prepareCloudCreate = async () => {
    let list = cloudPlans();
    if (list.length === 0) {
      const result = await host.call<CloudPlansResult>(
        "cloud.plans",
        { provider: "vultr", ipv4: true, region: cloudRegion().trim() || undefined, limit: 50 },
        { timeout: 30000 },
      );
      list = result.plans ?? [];
      cloudPlans.set(list);
    }
    const plan = list.find((item) => item.id === cloudPlan().trim());
    if (!plan) throw new Error("未找到套餐，请先点击“加载套餐”并确认 plan/region");
    cloudPending.set(plan);
    message.set(`请确认：${plan.id} 在 ${cloudRegion()} 约 $${plan.monthly_usd.toFixed(2)}/月`);
  };

  const prepareCloud = () =>
    run("cloud-price", async () => {
      await prepareCloudCreate();
    });

  const createCloud = () =>
    run("cloud-create", async () => {
      const plan = cloudPending();
      if (!plan) throw new Error("请先查询并确认价格");
      if (!cloudName().trim()) throw new Error("请输入服务器名");
      const result = await host.call<CloudResult>(
        "cloud.create",
        {
          id: cloudName().trim(),
          provider: "vultr",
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
      message.set(result.message ?? "BYOC 实例已创建");
      await refreshCloud();
    });

  const destroyCloud = (name: string) =>
    run("cloud-destroy", async () => {
      if (cloudDestroyConfirm() !== name) {
        cloudDestroyConfirm.set(name);
        message.set(`再次点击确认销毁 ${name}`);
        return;
      }
      cloudDestroyConfirm.set("");
      const result = await host.call<SshResult>("cloud.destroy", { id: name, confirmed: true }, { timeout: 60000 });
      await Promise.all([refreshCloud(), refresh()]);
      message.set(result.message ?? "实例销毁请求已提交");
    });

  const saveDnsConfig = () =>
    run("dns-auth", async () => {
      if (!dnsDomain().trim() || !dnsToken().trim()) throw new Error("请输入 Cloudflare zone 域名和 API Token");
      const result = await host.call<SshResult>(
        "dns.auth",
        {
          provider: "cloudflare",
          domain: dnsDomain().trim(),
          token: dnsToken().trim(),
          zone_id: dnsZoneId().trim() || undefined,
        },
        { timeout: 30000 },
      );
      dnsToken.set("");
      await refreshDns();
      message.set(result.message ?? "Cloudflare DNS 已配置");
    });

  const prepareDns = () =>
    run("dns-prepare", async () => {
      if (!dnsHost().trim() || !dnsIp().trim()) throw new Error("请输入主机名和 IPv4");
      dnsPending.set(true);
      message.set(`请确认将 ${dnsHost().trim()} 的 A 记录设为 ${dnsIp().trim()}（DNS-only，删除该主机 AAAA）`);
    });

  const applyDns = () =>
    run("dns-set", async () => {
      const result = await host.call<DnsResult>(
        "dns.set",
        { host: dnsHost().trim(), ip: dnsIp().trim(), confirmed: true },
        { timeout: 30000 },
      );
      dnsPending.set(false);
      message.set(result.message ?? "DNS 已更新");
    });

  const addCost = () =>
    run("cost-add", async () => {
      const serverName = costServer().trim() || selected();
      if (!serverName) throw new Error("请输入服务器名或选择服务器");
      if (!costAmount().trim()) throw new Error("请输入金额");
      const result = await host.call<SshResult>(
        "cost.add",
        {
          server: serverName,
          amount: costAmount().trim(),
          currency: costCurrency().trim() || "USD",
          date: costDate().trim() || undefined,
          note: costNote().trim(),
        },
        { timeout: 15000 },
      );
      costAmount.set("");
      costNote.set("");
      await refreshCosts();
      message.set(result.message ?? "成本记录已添加");
    });

  const removeCost = (id: number) =>
    run("cost-remove", async () => {
      const result = await host.call<SshResult>("cost.remove", { id }, { timeout: 15000 });
      await refreshCosts();
      message.set(result.message ?? "成本记录已删除");
    });

  const loadBackups = () =>
    run("backup-list", async () => {
      await refreshBackups();
      message.set(`已加载 ${backups().length} 个备份`);
    });

  const createBackup = () =>
    run("backup-create", async () => {
      const id = backupSource().trim() || selected();
      if (!id) throw new Error("请选择服务器");
      const result = await host.call<SshResult>("backup.create", { id }, { timeout: 0 });
      await refreshBackups(id);
      message.set(result.message ?? "备份完成");
    });

  const restoreBackup = () =>
    run("backup-restore", async () => {
      const id = selected();
      if (!id) throw new Error("请选择目标服务器");
      const sourceServer = backupSource().trim() || id;
      const archive = backupArchive().trim() || "latest";
      if (!backupPending()) {
        backupPending.set(true);
        message.set(`再次点击确认：用 ${sourceServer} 的 ${archive} 恢复 ${id}（会覆盖远端状态并重新部署）`);
        return;
      }
      backupPending.set(false);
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
      message.set(result.message ?? "恢复完成");
    });

  const prepareWizard = () =>
    run("wizard-price", async () => {
      if (!cloudConfigured()) {
        if (!cloudKey().trim()) throw new Error("请输入 Vultr API Key");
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
          { provider: "vultr", ipv4: true, limit: 100 },
          { timeout: 30000 },
        );
        list = result.plans ?? [];
        cloudPlans.set(list);
      }
      const plan = list.find((item) => item.id === "vc2-1c-0.5gb") ?? list[0];
      if (!plan) throw new Error("Vultr 暂无可用的 IPv4 套餐，请检查 API Key 或账户");
      const region =
        ["sgp", "nrt", "lax", "ewr"].find((item) => plan.locations.includes(item)) ??
        plan.locations[0];
      if (!region) throw new Error("该套餐没有可用地区");
      wizardPlan.set(plan);
      wizardRegion.set(region);
      message.set(`推荐套餐 ${plan.id} · ${region} · $${plan.monthly_usd.toFixed(2)}/月，确认后才会创建`);
    });

  const createWizard = () =>
    run("wizard-create", async () => {
      const plan = wizardPlan();
      if (!plan) throw new Error("请先查询推荐套餐与价格");
      if (!cloudConfigured()) {
        if (!cloudKey().trim()) throw new Error("请输入 Vultr API Key");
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
            provider: "vultr",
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
            `服务器已创建${wizardHost() ? `（${wizardHost()}）` : ""}，但初始化尚未完成或暂时无法连接。请等待 1–2 分钟后重试，不要重复创建。`,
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
      message.set(result.message ?? "服务器已创建，请配置域名解析");
      await refreshCloud();
    });

  const deployWizardAction = async (id: string, domain: string) => {
    const server = servers().find((item) => item.id === id);
    if (!server) throw new Error("找不到新服务器，请在高级设置中检查后重试");
    if (!wizardHost()) wizardHost.set(server.host);
    if (!server.profile_fetched) {
      message.set("正在确认服务器连接…");
      const probe = await host.call<ProbeResult>("server.probe", { id }, { timeout: 30000 });
      if (probe.trust !== "trusted") {
        await host.call<SshResult>(
          "server.trust",
          { id, fingerprint: probe.fingerprint, replace: probe.trust === "changed" },
          { timeout: 15000 },
        );
      }
      message.set("正在部署服务器，请保持应用在前台和网络连接…");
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
    message.set("服务器已部署，正在连接…");
    const payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
    vpn.set(payload);
    if (payload.status === "connected") {
      wizardStep.set("done");
      message.set("已连接，网络已就绪");
    } else {
      wizardStep.set("deployed");
      message.set(payload.detail ?? "服务器已部署，请点击“连接 VPN”");
    }
  };

  const deployWizard = () =>
    run("wizard-deploy", async () => {
      const id = wizardServerId() || simpleResumable()?.id || "";
      if (!id) throw new Error("缺少服务器信息，请打开高级设置继续");
      wizardServerId.set(id);
      const domain = wizardDomain().trim();
      if (!domain) throw new Error("请输入已解析到服务器的域名");
      await deployWizardAction(id, domain);
    });

  const useTempDomainAndDeploy = () =>
    run("wizard-deploy", async () => {
      const id = wizardServerId() || simpleResumable()?.id || "";
      if (!id) throw new Error("缺少服务器信息，请打开高级设置继续");
      wizardServerId.set(id);
      const server = servers().find((item) => item.id === id);
      const host = wizardHost().trim() || server?.host?.trim() || "";
      if (!host) throw new Error("缺少服务器 IP，请刷新后重试");
      const domain = `${host.replace(/\./g, "-")}.sslip.io`;
      wizardDomain.set(domain);
      message.set(`正在使用免费临时域名 ${domain}…`);
      await deployWizardAction(id, domain);
    });

  const loginCloudflare = () =>
    run("wizard-oauth", async () => {
      try {
        const status = await host.call<DnsStatus>("dns.oauth_login", null, { timeout: 0 });
        await refreshDns();
        const zones = status.zones && status.zones.length > 0 ? status.zones : dnsZones();
        if (!wizardZone().trim() && zones.length > 0) {
          handleWizardZone(zones[0].domain);
        } else if (zones.length === 1 && wizardZone().trim() === zones[0].domain && !wizardDomain().trim()) {
          wizardDomain.set(`vpn.${zones[0].domain}`);
        }
        message.set(status.message ?? "已通过 Cloudflare 登录，仅使用免费 DNS 权限");
      } catch (err) {
        wizardOwnDomain.set(true);
        wizardTokenFallback.set(true);
        throw err;
      }
    });

  const handleWizardZone = (value: string) => {
    const previousZone = wizardZone().trim().toLowerCase().replace(/^\.+|\.+$/g, "");
    const previousAuto = previousZone ? `vpn.${previousZone}` : "";
    wizardZone.set(value);
    const clean = value.trim().toLowerCase().replace(/^\.+|\.+$/g, "");
    const currentDomain = wizardDomain().trim().toLowerCase();
    if (clean && (!currentDomain || currentDomain === previousAuto)) {
      wizardDomain.set(`vpn.${clean}`);
    }
  };

  const autoDnsAndDeploy = () =>
    run("wizard-dns", async () => {
      const id = wizardServerId() || simpleResumable()?.id || "";
      if (!id) throw new Error("缺少服务器信息，请打开高级设置继续");
      wizardServerId.set(id);
      const server = servers().find((item) => item.id === id);
      if (!server) throw new Error("找不到新服务器，请打开高级设置检查");
      const zone = wizardZone().trim().toLowerCase().replace(/^\.+|\.+$/g, "");
      if (!zone || !zone.includes(".") || zone.startsWith(".") || zone.endsWith(".")) {
        throw new Error("请输入有效的根域名（例如 example.com）");
      }
      let fqdn = wizardDomain().trim().toLowerCase().replace(/^\.+|\.+$/g, "");
      if (!fqdn) {
        fqdn = `vpn.${zone}`;
        wizardDomain.set(fqdn);
      }
      if (fqdn !== zone && !fqdn.endsWith(`.${zone}`)) {
        throw new Error(`服务器域名需要属于根域名 ${zone}（例如 vpn.${zone}）`);
      }
      if (!dnsConfigured()) {
        if (oauthAvailable() && !wizardTokenFallback()) {
          throw new Error("请先点击“通过 Cloudflare 登录”授权免费 DNS 权限");
        }
        const token = wizardDnsToken().trim();
        if (!token) throw new Error("请输入 Cloudflare API Token，或通过 Cloudflare 登录");
        await host.call<SshResult>(
          "dns.auth",
          { provider: "cloudflare", domain: zone, token },
          { timeout: 30000 },
        );
        wizardDnsToken.set("");
        await refreshDns();
      } else if (dnsZones().length > 0 && !dnsZones().some((item) => item.domain.toLowerCase() === zone)) {
        throw new Error(`已配置的 Cloudflare 域名为 ${dnsZones().map((item) => item.domain).join("、")}；请使用该域名，或到高级设置更新 DNS 配置`);
      }
      const ip = wizardHost() || server.host;
      if (!ip) throw new Error("缺少服务器 IP，请刷新后重试");
      message.set("正在通过 Cloudflare 添加域名 A 记录…");
      const applied = await host.call<DnsResult>(
        "dns.set",
        { host: fqdn, ip, confirmed: true },
        { timeout: 30000 },
      );
      message.set(applied.message ? `${applied.message}；等待解析生效后自动部署…` : "DNS 已更新，等待解析生效后自动部署…");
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
    wizardRebuildConfirm.set(false);
    tab.set("connect");
  };

  const rebuildWizardServer = () =>
    run("wizard-rebuild", async () => {
      const id = wizardManagedName();
      if (!id) throw new Error("当前服务器不是应用管理的 Vultr 实例，无法自动销毁；请到高级设置手动处理");
      if (!wizardRebuildConfirm()) {
        wizardRebuildConfirm.set(true);
        message.set("再次点击确认：销毁当前服务器实例并回到第 1 步重新创建（新实例会重新计费）");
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
      wizardStep.set("idle");
      message.set("旧服务器已销毁；请重新查询套餐并创建（API Key 已保存）");
    });

  const connectWizard = () =>
    run("connect", async () => {
      const id = wizardServerId() || simpleReadyServer()?.id || "";
      if (!id) throw new Error("缺少服务器信息，请打开高级设置");
      wizardServerId.set(id);
      const payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
      vpn.set(payload);
      if (payload.status === "connected") {
        wizardStep.set("done");
        message.set("已连接，网络已就绪");
      } else {
        message.set(payload.detail ?? "请点击“连接 VPN”重试");
      }
    });

  return (
    <View
      class="flex-1 bg-background"
      style={{
        flex: 1,
        width: "100%",
        maxWidth: "100%",
        paddingTop: "env(safe-area-inset-top)",
        paddingBottom: "env(safe-area-inset-bottom)",
        paddingLeft: "env(safe-area-inset-left)",
        paddingRight: "env(safe-area-inset-right)",
      }}
    >
      <View
        class="border-b border-border"
        style={{ paddingLeft: 20, paddingRight: 20, paddingTop: 14, paddingBottom: 12, gap: 8 }}
      >
        <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
          <View style={{ gap: 2 }}>
            <Text class="text-foreground" style={{ fontSize: 22, fontWeight: "700" }}>EasyNet</Text>
            <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
              {tab() === "connect" ? `本机 · ${vpnStatusText()}` : `${hostName()} · ${hostMode()}`}
            </Text>
          </View>
          <PrimaryButton testID="refresh" label="刷新" disabled={currentBusy()} onPress={() => refresh()} />
        </View>
        {vpn().status === "error" && vpn().detail ? (
          <Text class="text-destructive" style={{ fontSize: 11 }}>{vpn().detail}</Text>
        ) : null}
        {busy() ? (
          <View style={{ gap: 2 }}>
            <Text class="text-foreground" style={{ fontSize: 12, fontWeight: "500" }}>
              正在执行：{busyText(busy())}…{waitElapsed() > 0 ? ` 已等待 ${waitElapsed()} 秒` : ""}
            </Text>
            {waitPhase() ? (
              <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{waitPhase()}</Text>
            ) : null}
          </View>
        ) : null}
        {message() ? (
          <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{message()}</Text>
        ) : null}
        {error() ? (
          <Text testID="error-banner" class="text-destructive" style={{ fontSize: 12 }}>{error()}</Text>
        ) : null}
      </View>

      <Scroll class="flex-1" style={{ flex: 1, width: "100%", maxWidth: "100%" }} contentStyle={{ width: "100%", maxWidth: "100%" }} contentClass="p-5">
        <View style={{ gap: 12, width: "100%", maxWidth: "100%" }}>
          {busy() && waitPhase() ? (
            <Section title={busyText(busy())}>
              <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "500" }}>{waitPhase()}</Text>
              <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                已等待 {waitElapsed()} 秒。通常需要 1–3 分钟，请保持应用在前台和网络连接，不要重复点击或退出。
              </Text>
            </Section>
          ) : null}
          {tab() === "connect" ? (
            <View style={{ gap: 12 }}>
              {servers().length > 1 ? (
                <Section title="当前服务器">
                  <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
                    {servers().map((server) => (
                      <PrimaryButton
                        testID={`switch-server-${server.id}`}
                        label={`${server.id} · ${server.profile_fetched ? "已就绪" : "待配置"}`}
                        tone={selected() === server.id ? "primary" : "secondary"}
                        onPress={() => {
                          selected.set(server.id);
                          probe.set(null);
                          findings.set([]);
                        }}
                        disabled={currentBusy()}
                      />
                    ))}
                  </View>
                </Section>
              ) : null}
              {wizardStep() === "idle" && (wizardAdd() || (servers().length === 0 && !simpleResumable())) ? (
                <Section title="开始使用">
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                    用自己的 VPS 连上网。不需要学习 SSH，按步骤完成即可；所有密钥、配置和备份只保存在本机。
                  </Text>
                  <Row
                    label="1. 创建服务器"
                    value={
                      cloudConfigured()
                        ? wizardPlan()
                          ? "价格已确认，待创建"
                          : "API Key 已保存"
                        : cloudKey().trim()
                          ? "Key 已填写，待查询"
                          : "待完成"
                    }
                  />
                  <Row label="2. 域名解析" value="待完成" />
                  <Row label="3. 部署并连接" value="待完成" />
                  {!cloudConfigured() ? (
                    <View style={{ gap: 4 }}>
                      <Field
                        testID="cloud-key"
                        label="VULTR API KEY（粘贴后点键盘完成或下方按钮）"
                        value={cloudKey()}
                        onChange={cloudKey.set}
                        placeholder="仅保存在本机 mode 600"
                        masked
                        onSubmit={() => {
                          if (!currentBusy() && cloudKey().trim()) void prepareWizard();
                        }}
                      />
                      <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                        在 Vultr 控制台创建 API Key 后粘贴到这里；只保存在本机，不会上传到 EasyNet。
                      </Text>
                    </View>
                  ) : (
                    <Row label="Vultr API Key" value="已保存" />
                  )}
                  <PrimaryButton
                    testID="wizard-price"
                    label={cloudConfigured() ? "查询推荐套餐与价格" : "保存 Key 并查询套餐"}
                    tone="primary"
                    onPress={prepareWizard}
                    disabled={currentBusy() || (!cloudConfigured() && !cloudKey().trim())}
                  />
                  {!cloudConfigured() && cloudKey().trim() ? (
                    <Text testID="cloud-key-hint" class="text-foreground" style={{ fontSize: 12 }}>
                      已填写 API Key。若键盘挡住了按钮，请点键盘“完成”或收起键盘后点击“保存 Key 并查询套餐”。
                    </Text>
                  ) : null}
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                    推荐套餐约 $3.50/月，默认关闭 Vultr 自动备份；查询价格并确认后才会创建。
                    首次联网若出现“允许 EasyNet 使用无线数据”，请选择“无线局域网与蜂窝网络”。
                  </Text>
                  {wizardPlan() ? (
                    <View style={{ gap: 6 }}>
                      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                        套餐 {wizardPlan()!.id} · 地区 {wizardRegion()} · ${wizardPlan()!.monthly_usd.toFixed(2)}/月（${wizardPlan()!.hourly_usd.toFixed(3)}/小时）· backups disabled
                      </Text>
                      <PrimaryButton
                        testID="wizard-create"
                        label={`确认创建 $${wizardPlan()!.monthly_usd.toFixed(2)}/月`}
                        tone="primary"
                        onPress={createWizard}
                        disabled={currentBusy()}
                      />
                    </View>
                  ) : null}
                  <PrimaryButton testID="open-advanced-existing" label="我已有 VPS，手动添加" onPress={() => { wizardAdd.set(false); tab.set("servers"); }} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "created" || (wizardStep() === "idle" && simpleResumable()) ? (
                <Section title="配置域名并连接">
                  <Row label="服务器 IP" value={wizardHost() || simpleResumable()?.host || ""} />
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                    没有域名也能继续：使用免费临时域名（基于服务器 IP 自动解析），无需注册或配置 DNS。
                  </Text>
                  <Row label="免费临时域名（无需注册）" value={tempDomainPreview() || "等待服务器 IP"} />
                  <PrimaryButton
                    testID="wizard-temp-domain"
                    label="使用免费临时域名并连接"
                    tone="primary"
                    onPress={useTempDomainAndDeploy}
                    disabled={currentBusy() || !tempDomainPreview()}
                  />
                  <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                    临时域名由 sslip.io 免费提供，会自动指向服务器 IP 并签发 HTTPS 证书；长期使用建议绑定自己的域名。
                  </Text>
                  <PrimaryButton
                    testID="wizard-own-domain-toggle"
                    label={wizardOwnDomain() ? "收起自己的域名设置" : "我已有域名（Cloudflare 自动解析 / 手动解析）"}
                    onPress={() => wizardOwnDomain.set(!wizardOwnDomain())}
                    disabled={currentBusy()}
                  />
                  {wizardOwnDomain() ? (
                    <View style={{ gap: 10 }}>
                      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                        推荐用 Cloudflare 免费 DNS 自动完成；如果域名不在 Cloudflare，也可以手动添加 A 记录。
                      </Text>
                      <Field
                        testID="wizard-zone"
                        label="根域名（Cloudflare 托管，例如 example.com）"
                        value={wizardZone()}
                        onChange={handleWizardZone}
                        placeholder="example.com"
                      />
                      {dnsConfigured() && dnsZones().length > 1 ? (
                        <View style={{ flexDirection: "row", gap: 6, flexWrap: "wrap" }}>
                          {dnsZones().map((zone) => (
                            <PrimaryButton
                              testID={`wizard-zone-${zone.domain}`}
                              label={zone.domain}
                              tone={wizardZone().trim().toLowerCase() === zone.domain.toLowerCase() ? "primary" : "secondary"}
                              onPress={() => handleWizardZone(zone.domain)}
                              disabled={currentBusy()}
                            />
                          ))}
                        </View>
                      ) : null}
                      {oauthAvailable() && !dnsConfigured() ? (
                        <View style={{ gap: 8 }}>
                          <PrimaryButton
                            testID="wizard-cloudflare-login"
                            label="通过 Cloudflare 登录（免费 DNS）"
                            tone="primary"
                            onPress={loginCloudflare}
                            disabled={currentBusy()}
                          />
                          <PrimaryButton
                            testID="wizard-token-toggle"
                            label={wizardTokenFallback() ? "收起 API Token" : "改用 API Token"}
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
                          placeholder="只保存在本机，不会上传"
                          masked
                        />
                      ) : null}
                      {dnsConfigured() ? (
                        <Row
                          label="Cloudflare DNS"
                          value={dnsZones().map((item) => item.domain).join(", ") || "已配置"}
                        />
                      ) : null}
                      <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                        {oauthAvailable()
                          ? "Cloudflare 登录只申请免费 DNS 权限（Zone:Read / DNS:Read / DNS:Write），不开启任何付费功能。登录过程不会自动超时；若登录页无法加载，请确认网络可访问 dash.cloudflare.com（可先连接 VPN），或关闭页面后改用 API Token / 手动解析。"
                          : "自动解析只使用 Cloudflare 免费 DNS 功能，不会开启付费服务。Token 可在 Cloudflare 控制台 → My Profile → API Tokens 创建，只保存在本机。"}
                      </Text>
                      <Field
                        testID="wizard-domain"
                        label="服务器域名（自动生成，可修改）"
                        value={wizardDomain()}
                        onChange={wizardDomain.set}
                        placeholder="vpn.example.com"
                      />
                      <PrimaryButton
                        testID="wizard-auto-dns"
                        label="自动配置域名并部署"
                        tone="primary"
                        onPress={autoDnsAndDeploy}
                        disabled={
                          currentBusy() ||
                          !wizardZone().trim() ||
                          !wizardDnsReady() ||
                          !wizardDomain().trim()
                        }
                      />
                      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                        首次连接时系统会请求 VPN 权限；中国区首次联网会请求无线数据权限，请选择允许。若域名不在 Cloudflare：请在域名服务商手动添加 A 记录，把域名指向上面的服务器 IP，然后点下方手动部署。
                      </Text>
                      <PrimaryButton
                        testID="wizard-deploy"
                        label="我已手动配置解析，部署并连接"
                        onPress={deployWizard}
                        disabled={currentBusy() || !wizardDomain().trim()}
                      />
                    </View>
                  ) : null}
                  {wizardManagedName() ? (
                    <PrimaryButton
                      testID="wizard-rebuild"
                      label={wizardRebuildConfirm() ? "再次点击确认销毁并重新创建" : "服务器连接异常？销毁并重新创建"}
                      tone="danger"
                      onPress={rebuildWizardServer}
                      disabled={currentBusy()}
                    />
                  ) : null}
                  <PrimaryButton testID="open-advanced-created" label="稍后在“服务器”中继续" onPress={() => tab.set("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "deployed" ? (
                <Section title="服务器已部署">
                  <Row label="服务器" value={wizardServerId()} />
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                    部署完成，但 VPN 尚未连接。点击下方按钮重试连接；首次连接需要在系统弹窗中允许 VPN 配置。
                  </Text>
                  <PrimaryButton
                    testID="wizard-connect"
                    label="连接 VPN"
                    tone="primary"
                    onPress={connectWizard}
                    disabled={currentBusy()}
                  />
                  <PrimaryButton testID="open-advanced-deployed" label="打开服务器" onPress={() => tab.set("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "idle" && simpleReadyServer() ? (
                <Section title={connected() ? "已连接" : "服务器已就绪"}>
                  <Row label="服务器" value={simpleReadyServer()!.host} />
                  <Row label="VPN" value={connected() ? "已连接" : "未连接"} />
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                    {connected()
                      ? "网络已就绪，可以正常使用；更多管理功能在“高级”。"
                      : "服务器已部署并获取配置，点击下方按钮连接 VPN。"}
                  </Text>
                  <PrimaryButton
                    testID="wizard-connect"
                    label={connected() ? "断开 VPN" : "连接 VPN"}
                    tone={connected() ? "danger" : "primary"}
                    onPress={toggleVpn}
                    disabled={currentBusy()}
                  />
                  <PrimaryButton testID="open-advanced-manage" label="管理服务器" onPress={() => tab.set("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "done" ? (
                <Section title={connected() ? "连接已就绪" : "服务器已就绪"}>
                  <Text class="text-foreground" style={{ fontSize: 13 }}>
                    {connected()
                      ? "服务器已部署并连接，网络已就绪。"
                      : "服务器已部署；点击下方按钮重新连接。"}
                  </Text>
                  {wizardDomain() ? <Row label="访问域名" value={wizardDomain()} /> : null}
                  {wizardDomain().endsWith(".sslip.io") ? (
                    <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                      当前使用免费临时域名；长期使用可在“高级”设置中绑定自己的域名并重新部署。
                    </Text>
                  ) : null}
                  <PrimaryButton
                    testID="wizard-connect"
                    label={connected() ? "断开 VPN" : "连接 VPN"}
                    tone={connected() ? "danger" : "primary"}
                    onPress={toggleVpn}
                    disabled={currentBusy()}
                  />
                  <PrimaryButton testID="open-advanced-done" label="管理服务器" onPress={() => tab.set("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
              {wizardStep() === "idle" && servers().length > 0 && !simpleResumable() && !simpleReadyServer() ? (
                <Section title="我的服务器">
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                    已添加 {servers().length} 台服务器；点击顶部“连接”即可。部署、备份、DNS、成本等管理在高级设置。
                  </Text>
                  {servers().map((server) => (
                    <Row
                      label={`${server.id} · ${server.profile_fetched ? "已获取配置" : "未获取配置"}`}
                      value={`${server.user}@${server.host}:${server.port}`}
                    />
                  ))}
                  <PrimaryButton testID="open-advanced-manage" label="打开服务器" onPress={() => tab.set("servers")} disabled={currentBusy()} />
                </Section>
              ) : null}
            </View>
          ) : null}
          {tab() === "servers" ? (
            <View style={{ gap: 12 }}>
          <Section title="服务器">
            <PrimaryButton testID="add-vultr-server" label="使用 Vultr 创建新服务器" tone="primary" onPress={startAddWizard} disabled={currentBusy()} />
            {servers().length === 0 ? (
              <View style={{ gap: 4 }}>
                <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "500" }}>
                  还没有服务器
                </Text>
                <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                  请先在下方“SSH 凭据”保存私钥，然后填写 VPS 名称、地址和 SSH 用户。
                </Text>
                {!sshConfigured() ? (
                  <Text class="text-destructive" style={{ fontSize: 11 }}>
                    当前尚未配置 SSH 私钥；保存后即可探测主机指纹并部署。
                  </Text>
                ) : null}
              </View>
            ) : (
              servers().map((server) => (
                <View
                  testID={`server-${server.id}`}
                  role="button"
                  onPress={() => {
                    selected.set(server.id);
                    probe.set(null);
                    findings.set([]);
                  }}
                  class={selected() === server.id ? "rounded-lg border border-primary bg-muted" : "rounded-lg border border-border"}
                  style={{ padding: 10, gap: 4 }}
                >
                  <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
                    <Text class="text-foreground" style={{ fontSize: 14, fontWeight: "600" }}>{server.id}</Text>
                    <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                      {server.profile_fetched ? "profile fetched" : "no profile"}
                    </Text>
                  </View>
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                    {server.user}@{server.host}:{server.port}
                  </Text>
                </View>
              ))
            )}
            <View style={{ flexDirection: "row", gap: 8, alignItems: "flex-end", flexWrap: "wrap" }}>
              <Field testID="input-name" label="NAME" value={newName()} onChange={newName.set} placeholder="test" grow />
              <Field testID="input-host" label="HOST" value={newHost()} onChange={newHost.set} placeholder="vps.example.com" grow />
              <View style={{ width: 64 }}>
                <Field testID="input-port" label="PORT" value={newPort()} onChange={newPort.set} placeholder="22" />
              </View>
              <View style={{ width: 90 }}>
                <Field testID="input-user" label="USER" value={newUser()} onChange={newUser.set} placeholder="root" />
              </View>
              <PrimaryButton testID="add-server" label="Add" onPress={addServer} disabled={currentBusy()} tone="primary" />
            </View>
          </Section>
          {current() ? (
            <Section title={`Server ${current()!.id}`}>
              <Row label="Address" value={`${current()!.user}@${current()!.host}:${current()!.port}`} />
              <Row label="Profile" value={current()!.profile_fetched ? "fetched" : "not fetched"} />
              <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
                <PrimaryButton testID="probe-key" label="Probe host key" onPress={() => probeServer(current()!.id)} disabled={currentBusy()} />
                <PrimaryButton
                  testID="trust-key"
                  label="Trust key"
                  onPress={() => trustServer(current()!.id)}
                  disabled={currentBusy() || !probeValue() || probeValue()!.id !== current()!.id || probeValue()!.trust === "trusted" || probeValue()!.trust === "changed"}
                />
                <PrimaryButton testID="check-server" label="Check" onPress={() => checkServer(current()!.id)} disabled={currentBusy()} />
                <PrimaryButton testID="fetch-profile" label="Fetch profile" onPress={() => fetchProfile(current()!.id)} disabled={currentBusy()} />
                <PrimaryButton testID="status-server" label="Status" onPress={() => statusServer(current()!.id)} disabled={currentBusy()} />
                <PrimaryButton testID="remove-server" label="Remove" tone="danger" onPress={() => removeServer(current()!.id)} disabled={currentBusy()} />
              </View>

              {probeValue() && probeValue()!.id === current()!.id ? (
                <View class="rounded-lg border border-border" style={{ padding: 10, gap: 4 }}>
                  <Row label="Fingerprint" value={probeValue()!.fingerprint} />
                  <Row label="Key" value={probeValue()!.algorithm} />
                  <Row label="Trust" value={probeValue()!.trust} />
                  <Row label="~/.ssh/known_hosts" value={probeValue()!.user_known_hosts} />
                  {probeValue()!.trust_detail ? (
                    <Text class="text-destructive" style={{ fontSize: 12 }}>{probeValue()!.trust_detail}</Text>
                  ) : null}
                </View>
              ) : null}

              {findings().length > 0 ? (
                <View class="rounded-lg border border-border" style={{ padding: 10, gap: 4 }}>
                  {findings().map((finding) => (
                    <Text class="text-foreground" style={{ fontSize: 12 }}>
                      {finding.status.toUpperCase()} · {finding.name} · {finding.detail}
                    </Text>
                  ))}
                </View>
              ) : null}

              <View style={{ gap: 6 }}>
                <Text class="text-muted-foreground" style={{ fontSize: 12 }}>Profile for deploy</Text>
                <View style={{ flexDirection: "row", gap: 6 }}>
                  {["compat", "balanced", "strict"].map((name) => (
                    <PrimaryButton
                      testID={`profile-${name}`}
                      label={name}
                      onPress={() => profile.set(name)}
                      disabled={currentBusy()}
                      tone={profile() === name ? "primary" : "secondary"}
                    />
                  ))}
                </View>
                <View style={{ flexDirection: "row", gap: 8, alignItems: "flex-end", flexWrap: "wrap" }}>
                  <Field testID="env-path" label=".env FILE (chmod 600)" value={envPath()} onChange={envPath.set} placeholder="~/easynet/.env" grow />
                  <Field testID="source-path" label="SOURCE DIR" value={sourcePath()} onChange={sourcePath.set} placeholder="EasyNet checkout" grow />
                  <PrimaryButton testID="deploy-server" label="Deploy" tone="primary" onPress={() => deployServer(current()!.id)} disabled={currentBusy()} />
                </View>
              </View>
            </Section>
          ) : null}
          <Section title="Logs / Output">
            <View style={{ flexDirection: "row", gap: 8, alignItems: "flex-end" }}>
              <Field
                testID="log-service"
                label="SERVICE (empty = deploy log)"
                value={logService()}
                onChange={logService.set}
                placeholder="deploy / nginx / xray / hysteria2"
                grow
              />
              <PrimaryButton
                testID="load-logs"
                label="Load logs"
                onPress={() => current() && logsServer(current()!.id)}
                disabled={currentBusy() || !current()}
              />
            </View>
            <Scroll
              class="rounded-lg border border-border bg-muted"
              style={{ height: 220, width: "100%", maxWidth: "100%" }}
              contentStyle={{ width: "100%", maxWidth: "100%" }}
              contentClass="p-3"
            >
              <Text class="text-foreground" style={{ fontSize: 11, fontFamily: "Menlo", flexShrink: 1 }}>
                {log() || "No output yet."}
              </Text>
            </Scroll>
          </Section>
          <Section title="备份 / 恢复">
            <View style={{ flexDirection: "row", gap: 8, alignItems: "flex-end", flexWrap: "wrap" }}>
              <Field testID="backup-source" label="备份所属服务器" value={backupSource()} onChange={backupSource.set} placeholder={selected() || "test"} grow />
              <Field testID="backup-archive" label="ARCHIVE" value={backupArchive()} onChange={backupArchive.set} placeholder="latest" grow />
              <PrimaryButton testID="backup-load" label="加载备份" onPress={loadBackups} disabled={currentBusy()} />
              <PrimaryButton testID="backup-create" label="创建备份" tone="primary" onPress={createBackup} disabled={currentBusy() || !(backupSource().trim() || selected())} />
            </View>
            {backups().map((item) => (
              <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                {item.archive} · {item.size} bytes · sha {item.sha256.slice(0, 12)} · {item.created_unix}
              </Text>
            ))}
            <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
              <PrimaryButton
                testID="backup-restore"
                label={backupPending() ? "确认恢复（覆盖远端状态）" : "恢复到当前服务器最新备份"}
                tone="danger"
                onPress={restoreBackup}
                disabled={currentBusy() || !current()}
              />
            </View>
          </Section>
            </View>
          ) : null}
          {tab() === "settings" ? (
            <View style={{ gap: 12 }}>
              <Section title="关于 EasyNet">
                <Row label="模式" value="本地优先 · 无 EasyNet 账号" />
                <Row label="隐私" value="密钥与配置只保存在本机" />
                <Row label="版本" value="0.9 Beta" />
              </Section>
          <Section title="SSH 凭据">
            <Row label="状态" value={sshConfigured() ? "已配置" : "未配置"} />
            {sshDetail() ? (
              <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{sshDetail()}</Text>
            ) : null}
            <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
              粘贴未加密的 OpenSSH/PEM 私钥；私钥只保存在本机应用状态目录（mode 600），不会上传或写入日志。
            </Text>
            <Input
              testID="ssh-key"
              multiline
              value={sshKey()}
              onChange={(event) => sshKey.set(event.value)}
              placeholder="-----BEGIN OPENSSH PRIVATE KEY----- ..."
              class="rounded-md border border-input bg-background text-foreground"
              style={{ height: 110, paddingLeft: 8, paddingRight: 8, paddingTop: 6, paddingBottom: 6, fontSize: 11 }}
            />
            <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
              <PrimaryButton testID="ssh-import" label="保存 SSH 私钥" tone="primary" onPress={importSshKey} disabled={currentBusy() || !sshKey().trim()} />
              <PrimaryButton testID="ssh-remove" label="删除应用私钥" tone="danger" onPress={removeSshKey} disabled={currentBusy() || !sshConfigured()} />
            </View>
          </Section>
          <Section title="云厂商 / BYOC（Vultr）">
            <Row label="Vultr API Key" value={cloudConfigured() ? "已配置" : "未配置"} />
            {!cloudConfigured() ? (
              <View style={{ flexDirection: "row", gap: 8, alignItems: "flex-end", flexWrap: "wrap" }}>
                <Field testID="cloud-key" label="VULTR API KEY" value={cloudKey()} onChange={cloudKey.set} placeholder="仅保存在本机 mode 600" grow />
                <PrimaryButton testID="cloud-key-save" label="保存 API Key" tone="primary" onPress={saveCloudKey} disabled={currentBusy() || !cloudKey().trim()} />
              </View>
            ) : (
              <View style={{ gap: 8 }}>
                <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
                  <PrimaryButton testID="cloud-plans-load" label="加载套餐" onPress={loadCloudPlans} disabled={currentBusy()} />
                  <PrimaryButton testID="cloud-managed-refresh" label="刷新受管实例" onPress={() => run("cloud-managed", async () => { await refreshCloud(); message.set("受管实例已刷新"); })} disabled={currentBusy()} />
                </View>
                {cloudManaged().map((item) => (
                  <View class="rounded-lg border border-border" style={{ padding: 10, gap: 4 }}>
                    <Row label={`${item.server} / ${item.label}`} value={`${item.region} · ${item.plan} · $${item.monthly_usd.toFixed(2)}/mo`} />
                    <Row label="IP" value={item.host} />
                    <PrimaryButton
                      testID={`cloud-destroy-${item.server}`}
                      label={cloudDestroyConfirm() === item.server ? "确认销毁（不可恢复）" : "销毁实例"}
                      tone="danger"
                      onPress={() => destroyCloud(item.server)}
                      disabled={currentBusy()}
                    />
                  </View>
                ))}
                {cloudPlans().length > 0 ? (
                  <View class="rounded-lg border border-border" style={{ padding: 10, gap: 3 }}>
                    {cloudPlans().slice(0, 8).map((plan) => (
                      <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                        {plan.id} · {plan.ram_mb}MB/{plan.disk_gb}GB · ${plan.monthly_usd.toFixed(2)}/mo · {plan.locations.join(",")}
                      </Text>
                    ))}
                  </View>
                ) : null}
                <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
                  <Field testID="cloud-name" label="NAME" value={cloudName()} onChange={cloudName.set} placeholder="byoc" grow />
                  <Field testID="cloud-plan" label="PLAN" value={cloudPlan()} onChange={cloudPlan.set} placeholder="vc2-1c-0.5gb" grow />
                  <Field testID="cloud-region" label="REGION" value={cloudRegion()} onChange={cloudRegion.set} placeholder="ewr" grow />
                </View>
                <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
                  <Field testID="cloud-os" label="OS" value={cloudOs()} onChange={cloudOs.set} placeholder="Debian 13 x64 (trixie)" grow />
                  <Field testID="cloud-label" label="LABEL" value={cloudLabel()} onChange={cloudLabel.set} placeholder="EasyNet-BYOC" grow />
                </View>
                <Field testID="cloud-public-key" label="SSH 公钥（留空用 ~/.ssh/id_ed25519.pub）" value={cloudPublicKey()} onChange={cloudPublicKey.set} placeholder="ssh-ed25519 AAAA..." />
                <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
                  <PrimaryButton testID="cloud-price" label="查询并确认价格" onPress={prepareCloud} disabled={currentBusy() || !cloudPlan().trim() || !cloudRegion().trim()} />
                  {cloudPending() ? (
                    <PrimaryButton
                      testID="cloud-create"
                      label={`确认创建 $${cloudPending()!.monthly_usd.toFixed(2)}/月`}
                      tone="primary"
                      onPress={createCloud}
                      disabled={currentBusy() || !cloudName().trim()}
                    />
                  ) : null}
                </View>
                {cloudPending() ? (
                  <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                    套餐 {cloudPending()!.id} · {cloudPending()!.vcpu_count} vCPU / {cloudPending()!.ram_mb}MB / {cloudPending()!.disk_gb}GB · ${cloudPending()!.monthly_usd.toFixed(2)}/月（${cloudPending()!.hourly_usd.toFixed(3)}/小时）· backups disabled
                  </Text>
                ) : null}
              </View>
            )}
          </Section>
          <Section title="DNS 自动化（Cloudflare）">
            <Row label="状态" value={dnsConfigured() ? `已配置（${dnsZones().map((z) => z.domain).join(", ")}）` : "未配置"} />
            {dnsConfigured() ? (
              <View style={{ gap: 8 }}>
                <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
                  <Field testID="dns-host" label="HOST" value={dnsHost()} onChange={dnsHost.set} placeholder="test.example.com" grow />
                  <Field testID="dns-ip" label="IPv4" value={dnsIp()} onChange={dnsIp.set} placeholder="203.0.113.10" grow />
                </View>
                <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
                  <PrimaryButton testID="dns-prepare" label="检查并准备更新" onPress={prepareDns} disabled={currentBusy() || !dnsHost().trim() || !dnsIp().trim()} />
                  {dnsPending() ? (
                    <PrimaryButton testID="dns-apply" label="确认更新 DNS" tone="primary" onPress={applyDns} disabled={currentBusy()} />
                  ) : null}
                </View>
              </View>
            ) : null}
            <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
              <Field testID="dns-domain" label="CLOUDFLARE ZONE" value={dnsDomain()} onChange={dnsDomain.set} placeholder="example.com" grow />
              <Field testID="dns-zone-id" label="ZONE ID（可选）" value={dnsZoneId()} onChange={dnsZoneId.set} placeholder="留空自动查询" grow />
            </View>
            {oauthAvailable() ? (
              <View style={{ gap: 6 }}>
                <PrimaryButton
                  testID="dns-oauth-login"
                  label={dnsConfigured() ? "重新登录 Cloudflare" : "通过 Cloudflare 登录（免费 DNS）"}
                  tone="primary"
                  onPress={loginCloudflare}
                  disabled={currentBusy()}
                />
                <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                  登录过程不会自动超时；若 Cloudflare 登录页无法加载，请确认网络可访问 dash.cloudflare.com（可先连接 VPN），或直接使用下方 API Token。
                </Text>
              </View>
            ) : null}
            <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
              <Field testID="dns-token" label="API TOKEN（备用）" value={dnsToken()} onChange={dnsToken.set} placeholder="仅保存在本机 mode 600" grow />
              <PrimaryButton testID="dns-auth-save" label="保存 DNS 配置" tone="primary" onPress={saveDnsConfig} disabled={currentBusy() || !dnsDomain().trim() || !dnsToken().trim()} />
            </View>
          </Section>
          <Section title="成本记录">
            {costs().length === 0 ? (
              <Text class="text-muted-foreground" style={{ fontSize: 12 }}>暂无成本记录</Text>
            ) : (
              costs().map((entry) => (
                <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                  <Text class="text-foreground" style={{ fontSize: 12 }}>
                    #{entry.id} · {entry.date} · {entry.server} · {entry.amount} {entry.currency} {entry.note ? `· ${entry.note}` : ""}
                  </Text>
                  <PrimaryButton testID={`cost-remove-${entry.id}`} label="删除" tone="danger" onPress={() => removeCost(entry.id)} disabled={currentBusy()} />
                </View>
              ))
            )}
            {costTotals().length > 0 ? (
              <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                {costTotals().map((total) => `${total.total} ${total.currency}`).join(" · ")}
              </Text>
            ) : null}
            <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap" }}>
              <Field testID="cost-server" label="SERVER" value={costServer()} onChange={costServer.set} placeholder={selected() || "byoc"} grow />
              <View style={{ width: 80 }}><Field testID="cost-amount" label="AMOUNT" value={costAmount()} onChange={costAmount.set} placeholder="3.50" /></View>
              <View style={{ width: 60 }}><Field testID="cost-currency" label="CUR" value={costCurrency()} onChange={costCurrency.set} placeholder="USD" /></View>
              <Field testID="cost-date" label="DATE（可空）" value={costDate()} onChange={costDate.set} placeholder="2026-12-18" grow />
            </View>
            <View style={{ flexDirection: "row", gap: 8, alignItems: "flex-end", flexWrap: "wrap" }}>
              <Field testID="cost-note" label="NOTE" value={costNote()} onChange={costNote.set} placeholder="VPS note" grow />
              <PrimaryButton testID="cost-add" label="添加成本" tone="primary" onPress={addCost} disabled={currentBusy() || !costAmount().trim()} />
            </View>
          </Section>
            </View>
          ) : null}

        </View>
      </Scroll>
      <View class="border-t border-border bg-background" style={{ flexDirection: "row", gap: 4, paddingTop: 8, paddingBottom: 8, paddingLeft: 12, paddingRight: 12 }}>
        {([
          ["connect", "连接"],
          ["servers", "服务器"],
          ["settings", "设置"],
        ] as const).map(([id, label]) => (
          <View
            testID={`tab-${id}`}
            role="tab"
            accessibilityState={{ selected: tab() === id }}
            onPress={() => tab.set(id)}
            style={{ flex: 1, alignItems: "center", justifyContent: "center", paddingTop: 8, paddingBottom: 8 }}
          >
            <Text class={tab() === id ? "text-primary" : "text-muted-foreground"} style={{ fontSize: 12, fontWeight: tab() === id ? "700" : "500" }}>
              {label}
            </Text>
          </View>
        ))}
      </View>
    </View>
  );
}

mount(App);
host.post("bridge.ready", { host: hostName() });
refresh();
