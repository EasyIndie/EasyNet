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

async function refresh() {
  try {
    const result = await host.call<ServersResult>("servers.list", null, { timeout: 15000 });
    applyServers(result);
    message.set("");
    await refreshSsh();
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
        {message() ? (
          <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{message()}</Text>
        ) : null}
      </View>

      <Scroll class="flex-1" contentClass="p-5">
        <View style={{ gap: 12 }}>
          <Section title="Servers">
            {servers().length === 0 ? (
              <Text class="text-muted-foreground" style={{ fontSize: 13 }}>
                No servers yet. Add your VPS below.
              </Text>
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
        </View>
      </Scroll>
    </View>
  );
}

mount(App);
host.post("bridge.ready", { host: hostName() });
refresh();
