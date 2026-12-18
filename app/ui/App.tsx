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
type DnsStatus = { configured?: boolean; provider?: string; zones?: { domain: string; zone_id: string }[] };
type DnsResult = { message?: string; host?: string; ip?: string; action?: string; removed_aaaa?: number };

const params = host.params as Record<string, unknown>;
const hostName = signal(String(params.host ?? "unknown"));
const hostMode = signal(String(params.mode ?? "tun"));
const servers = signal<ServerInfo[]>([]);
const selected = signal("");
const vpn = signal<VPN>({ status: "disconnected" });
const busy = signal("");
const message = signal("");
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
const onboardingDismissed = signal(false);

function errorText(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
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
    dnsZones.set(status.zones ?? []);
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
  try {
    const result = await host.call<ServersResult>("servers.list", null, { timeout: 15000 });
    applyServers(result);
    message.set("");
    await Promise.all([refreshSsh(), refreshCloud(), refreshDns(), refreshCosts()]);
  } catch (error) {
    message.set(errorText(error));
  }
}

async function run(label: string, action: () => Promise<void>) {
  busy.set(label);
  message.set("");
  try {
    await action();
  } catch (error) {
    message.set(errorText(error));
  } finally {
    busy.set("");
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
    <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
      <Text class="text-muted-foreground" style={{ fontSize: 13 }}>{props.label}</Text>
      <Text class="text-foreground" style={{ fontSize: 13, fontWeight: "500" }}>{props.value}</Text>
    </View>
  );
}

function Section(props: { title: string; children?: any }) {
  return (
    <View
      class="rounded-xl border border-border bg-card"
      style={{ padding: 14, gap: 10 }}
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
      class="rounded-md"
      style={{ paddingLeft: 12, paddingRight: 12, paddingTop: 7, paddingBottom: 7, opacity: props.disabled ? 0.5 : 1 }}
    >
      <Text class={fg} style={{ fontSize: 13, fontWeight: "500" }}>{props.label}</Text>
    </Button>
  );
}

function Field(props: { label: string; value: string; onChange: (value: string) => void; placeholder?: string; grow?: boolean; testID?: string }) {
  return (
    <View style={{ flex: props.grow ? 1 : undefined, gap: 4, minWidth: props.grow ? 120 : undefined }}>
      <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{props.label}</Text>
      <Input
        testID={props.testID}
        value={props.value}
        placeholder={props.placeholder ?? ""}
        onChange={(event) => props.onChange(event.value)}
        class="rounded-md border border-input bg-background text-foreground"
        style={{ height: 32, paddingLeft: 8, paddingRight: 8, fontSize: 13 }}
      />
    </View>
  );
}

const current = computed(() => selectedServer());
const probeValue = computed(() => probe());
const connected = computed(() => vpn().status === "connected");
const currentBusy = computed(() => busy() !== "");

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
          ? `connected via ${payload.mode ?? hostMode()} for ${payload.server ?? id}`
          : payload.detail ?? `VPN status: ${payload.status}`,
      );
    });

  const disconnect = () =>
    run("disconnect", async () => {
      const payload = await host.call<VPN>("vpn.disconnect", null, { timeout: 15000 });
      vpn.set(payload);
      message.set("disconnected");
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

  return (
    <View
      class="flex-1 bg-background"
      style={{
        flex: 1,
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
              {hostName()} · {hostMode()} · {vpn().status}
            </Text>
          </View>
          <View style={{ flexDirection: "row", gap: 8, alignItems: "center" }}>
            <PrimaryButton
              testID="vpn-toggle"
              label={currentBusy() ? "Working..." : connected() ? "Disconnect" : "Connect"}
              tone={connected() ? "danger" : "primary"}
              disabled={currentBusy() || (!connected() && !current())}
              onPress={toggleVpn}
            />
            <PrimaryButton testID="refresh" label="Refresh" disabled={currentBusy()} onPress={() => refresh()} />
          </View>
        </View>
        {vpn().detail ? (
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{vpn().detail}</Text>
        ) : null}
        {busy() ? (
          <Text class="text-muted-foreground" style={{ fontSize: 12 }}>正在执行：{busy()}…</Text>
        ) : null}
        {message() ? (
          <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{message()}</Text>
        ) : null}
      </View>

      <Scroll class="flex-1" contentClass="p-5">
        <View style={{ gap: 12 }}>
          {servers().length === 0 && !onboardingDismissed() ? (
            <Section title="快速开始">
              <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
                EasyNet 使用你自己的 VPS，不需要 EasyNet 账号；SSH 私钥、配置和备份只保存在本机。
                准备一台 Ubuntu/Debian VPS 和 SSH 访问权限，按下面步骤开始。
              </Text>
              <Row label="1. 导入 SSH 私钥" value={sshConfigured() ? "已完成" : "待完成（下方 SSH 凭据）"} />
              <Row label="2. 添加服务器" value={servers().length > 0 ? "已完成" : "待完成"} />
              <Row label="3. 探测并信任主机指纹" value={servers().some((server) => server.profile_fetched) ? "已完成" : "在 Server 区域操作"} />
              <Row label="4. 获取客户端配置" value={servers().some((server) => server.profile_fetched) ? "已完成" : "待完成"} />
              <Row label="5. 连接 VPN" value={connected() ? "已连接" : "待连接"} />
              <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
                如果使用 EasyNet 的 BYOC/DNS 功能，可在完成 SSH 配置后继续填写 Vultr/Cloudflare 凭据；
                这些步骤都是可选的，不影响连接自己的已有服务器。
              </Text>
              <PrimaryButton testID="onboarding-dismiss" label="知道了，开始添加" tone="primary" onPress={() => onboardingDismissed.set(true)} />
            </Section>
          ) : null}
          <Section title="Servers">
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
              style={{ height: 220 }}
              contentClass="p-3"
            >
              <Text class="text-foreground" style={{ fontSize: 11, fontFamily: "Menlo" }}>
                {log() || "No output yet."}
              </Text>
            </Scroll>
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
            <View style={{ flexDirection: "row", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
              <Field testID="dns-token" label="API TOKEN" value={dnsToken()} onChange={dnsToken.set} placeholder="仅保存在本机 mode 600" grow />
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
      </Scroll>
    </View>
  );
}

mount(App);
host.post("bridge.ready", { host: hostName() });
refresh();
