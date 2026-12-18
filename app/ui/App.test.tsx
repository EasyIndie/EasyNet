import { expect, open, test } from "nsh/test";

type Server = { id: string; host: string; port: number; user: string; profile_fetched: boolean };

const initialServer: Server = {
  id: "alpha",
  host: "vps.example.com",
  port: 22,
  user: "root",
  profile_fetched: false,
};

function handlers(state: { servers: Server[]; deployed: boolean; sshKey: string; calls: { name: string; data: unknown }[] }) {
  return {
    "servers.list": () => ({
      servers: state.servers,
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "server.add": (data: unknown) => {
      state.calls.push({ name: "server.add", data });
      const input = data as { id: string; host: string; port: number; user: string };
      state.servers = [
        ...state.servers,
        {
          id: input.id,
          host: input.host,
          port: input.port,
          user: input.user,
          profile_fetched: false,
        },
      ];
      return { servers: state.servers, vpn: { status: "disconnected", mode: "tun" } };
    },
    "server.probe": () => ({
      id: "alpha",
      address: "vps.example.com:22",
      algorithm: "ssh-ed25519",
      fingerprint: "SHA256:testfingerprint",
      trust: "untrusted",
      user_known_hosts: "missing",
    }),
    "server.trust": (data: unknown) => {
      state.calls.push({ name: "server.trust", data });
      return { message: "trusted alpha", servers: state.servers };
    },
    "server.check": () => ({
      id: "alpha",
      findings: [{ name: "os", status: "pass", detail: "ubuntu 24.04" }],
      blocking: false,
    }),
    "profile.fetch": () => {
      state.servers = state.servers.map((s) =>
        s.id === "alpha" ? { ...s, profile_fetched: true } : s,
      );
      return {
        servers: state.servers,
        message: "fetched singbox, clash, sub",
        vpn: { status: "disconnected", mode: "tun" },
      };
    },
    "deploy.start": (data: unknown) => {
      state.calls.push({ name: "deploy.start", data });
      state.deployed = true;
      return {
        servers: state.servers.map((s) => (s.id === "alpha" ? { ...s, profile_fetched: true } : s)),
        message: "deployed",
      };
    },
    "server.status": () => ({ id: "alpha", text: "xray active" }),
    "server.logs": () => ({ id: "alpha", text: "deploy log line" }),
    "vpn.connect": (data: unknown) => {
      state.calls.push({ name: "vpn.connect", data });
      return { status: "connected", mode: "tun", server: "alpha", detail: "pid=1 mode=tun root=true" };
    },
    "vpn.disconnect": () => {
      state.calls.push({ name: "vpn.disconnect", data: null });
      return { status: "disconnected", mode: "tun", server: null, detail: "" };
    },
    "ssh.status": () => ({
      configured: state.sshKey !== "",
      detail: state.sshKey !== "" ? "应用私钥：id_ed25519" : "未配置 SSH 私钥",
    }),
    "ssh.import_key": (data: unknown) => {
      state.calls.push({ name: "ssh.import_key", data });
      state.sshKey = String((data as { key?: string })?.key ?? "");
      return { message: "SSH 私钥已保存" };
    },
    "ssh.remove_key": () => {
      state.calls.push({ name: "ssh.remove_key", data: null });
      state.sshKey = "";
      return { message: "已删除 1 个应用 SSH 私钥文件" };
    },
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "cost.list": () => ({ entries: [], totals: [] }),
    "bridge.ready": null,
  };
}

test("server, trust, deploy and VPN flow through the host bridge", async () => {
  const state = { servers: [initialServer], deployed: false, sshKey: "", calls: [] as { name: string; data: unknown }[] };
  const app = await open("./App.tsx", {
    host: {
      params: {
        host: "macos-rust",
        mode: "tun",
        source_dir: "/repo",
      },
      handlers: handlers(state),
    },
  });
  expect(app.texts()).toContain("EasyNet");
  expect(app.texts()).toContain("alpha");
  expect(app.texts()).toContain("root@vps.example.com:22");
  expect(app.host.posts().some((post) => post.name === "bridge.ready")).toBe(true);

  // Add a server through the form.
  await app.type("id:input-name", "beta");
  await app.type("id:input-host", "vps2.example.com");
  await app.press("id:add-server");
  expect(app.texts()).toContain("beta");
  const addCall = state.calls.find((call) => call.name === "server.add");
  expect(addCall?.data).toMatchObject({ id: "beta", host: "vps2.example.com", port: 22, user: "root" });

  // Select alpha and run probe/trust/check/fetch.
  await app.press("id:server-alpha");
  await app.waitFor("Server alpha");
  await app.press("id:probe-key");
  await app.waitFor("SHA256:testfingerprint");
  await app.press("id:trust-key");
  expect(app.texts()).toContain("trusted alpha");
  await app.press("id:check-server");
  await app.waitFor("PASS · os · ubuntu 24.04");
  await app.press("id:fetch-profile");
  await app.waitFor("profile fetched");

  // Deploy streams log events and uses the selected profile/paths.
  await app.type("id:env-path", "/tmp/test.env");
  await app.press("id:profile-balanced");
  await app.press("id:deploy-server");
  await app.waitFor("deployed");
  await app.host.send("deploy.log", { server: "alpha", text: "deploy stream chunk" });
  await app.waitFor("deploy stream chunk");
  const deployCall = state.calls.find((call) => call.name === "deploy.start");
  expect(deployCall?.data).toMatchObject({
    id: "alpha",
    env_path: "/tmp/test.env",
    profile: "balanced",
    source: "/repo",
  });

  // VPN connect/disconnect toggles through the top button.
  await app.press("id:vpn-toggle");
  await app.waitFor("connected via tun for alpha");
  expect(app.texts()).toContain("Disconnect");
  expect(state.calls.find((call) => call.name === "vpn.connect")?.data).toEqual({ id: "alpha" });
  await app.press("id:vpn-toggle");
  await app.waitFor("disconnected");
  expect(app.texts()).toContain("Connect");
  expect(state.calls.some((call) => call.name === "vpn.disconnect")).toBe(true);

  // SSH key management through the bridge.
  await app.waitFor("SSH 凭据");
  expect(app.texts()).toContain("未配置");
  await app.type("id:ssh-key", "-----BEGIN PRIVATE KEY-----FAKE");
  await app.press("id:ssh-import");
  await app.waitFor("SSH 私钥已保存");
  expect(state.sshKey).toContain("BEGIN PRIVATE KEY");
  expect(app.texts()).toContain("已配置");
  expect(state.calls.find((call) => call.name === "ssh.import_key")?.data).toMatchObject({
    key: "-----BEGIN PRIVATE KEY-----FAKE",
  });
  await app.press("id:ssh-remove");
  await app.waitFor("已删除 1 个应用 SSH 私钥文件");
  expect(state.sshKey).toBe("");
  expect(app.texts()).toContain("未配置");

  // Load logs and status.
  await app.press("id:load-logs");
  await app.waitFor("deploy log line");
  await app.press("id:status-server");
  await app.waitFor("xray active");
});


test("cloud key, cost and backup actions flow through the new ops bridge", async () => {
  let cloudConfigured = false;
  let costEntries: { id: number; date: string; server: string; amount: string; currency: string; note: string }[] = [];
  const calls: { name: string; data: unknown }[] = [];
  const handlers = {
    "servers.list": () => ({
      servers: [initialServer],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: false, detail: "未配置" }),
    "cloud.status": () => ({ provider: "vultr", configured: cloudConfigured }),
    "cloud.auth": (data: unknown) => {
      calls.push({ name: "cloud.auth", data });
      cloudConfigured = true;
      return { configured: true, message: "API key saved" };
    },
    "cloud.managed": () => ({ instances: [] }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "cost.list": () => ({ entries: costEntries, totals: [] }),
    "cost.add": (data: unknown) => {
      calls.push({ name: "cost.add", data });
      const input = data as { server: string; amount: string; currency: string; date: string; note: string };
      costEntries = [{ id: 1, ...input }];
      return { message: "cost #1 added" };
    },
    "backup.list": (data: unknown) => {
      calls.push({ name: "backup.list", data });
      return {
        backups: [{ archive: "1.tar.gz", created_unix: 1, size: 10, sha256: "abcdef0123456789", env_keys: ["EASYNET_DOMAIN"] }],
      };
    },
    "backup.create": (data: unknown) => {
      calls.push({ name: "backup.create", data });
      return { message: "backup created" };
    },
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "macos-rust", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("云厂商 / BYOC（Vultr）");
  await app.type("id:cloud-key", "test-key");
  await app.press("id:cloud-key-save");
  await app.waitFor("已配置");
  expect(calls.find((call) => call.name === "cloud.auth")?.data).toMatchObject({ provider: "vultr", key: "test-key" });

  await app.type("id:cost-server", "alpha");
  await app.type("id:cost-amount", "3.50");
  await app.type("id:cost-currency", "USD");
  await app.type("id:cost-date", "2026-12-18");
  await app.type("id:cost-note", "monthly");
  await app.press("id:cost-add");
  await app.waitFor("cost #1 added");
  expect(calls.find((call) => call.name === "cost.add")?.data).toMatchObject({ server: "alpha", amount: "3.50", currency: "USD" });

  await app.type("id:backup-source", "alpha");
  await app.press("id:backup-load");
  await app.waitFor("已加载 1 个备份");
  await app.press("id:backup-create");
  expect(calls.some((call) => call.name === "backup.create")).toBe(true);
});


test("empty state shows quick start onboarding and requires SSH key guidance", async () => {
  const calls: { name: string; data: unknown }[] = [];
  const app = await open("./App.tsx", {
    host: {
      params: { host: "ios-swift", mode: "tun", source_dir: "/repo" },
      handlers: {
        "servers.list": () => ({ servers: [], vpn: { status: "disconnected", mode: "tun", server: null } }),
        "ssh.status": () => ({ configured: false, detail: "未配置 SSH 私钥" }),
        "cloud.status": () => ({ provider: "vultr", configured: false }),
        "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
        "cost.list": () => ({ entries: [], totals: [] }),
        "bridge.ready": null,
      },
    },
  });
  expect(app.texts()).toContain("快速开始");
  expect(app.texts()).toContain("还没有服务器");
  expect(app.texts().some((text) => text.includes("当前尚未配置 SSH 私钥"))).toBe(true);
  await app.press("id:onboarding-dismiss");
  await app.waitFor("还没有服务器");
  expect(app.texts().includes("快速开始")).toBe(false);
});
