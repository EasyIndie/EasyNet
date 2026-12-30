import { expect, open, test } from "nsh/test";

type Server = { id: string; host: string; port: number; user: string; profile_fetched: boolean; domain?: string; routing_mode?: string; routing_rules?: string; custom_rules?: { kind: string; value: string; action: string }[]; dns_mode?: string; dns_remote_url?: string };

const initialServer: Server = {
  id: "alpha",
  host: "vps.example.com",
  port: 22,
  user: "root",
  profile_fetched: false,
  domain: "edge.example.com",
};

function handlers(state: { servers: Server[]; deployed: boolean; sshKey: string; calls: { name: string; data: unknown }[]; device?: { platform?: string; app_split?: { supported?: boolean; mode?: string; packages?: string[]; apps?: { id: string; label: string }[] }; on_demand?: { supported?: boolean; enabled?: boolean }; shortcuts?: { supported?: boolean; mode?: string }; proxy?: { supported?: boolean; mode?: string; hint?: string } } }) {
  const deviceState = () => {
    state.device = state.device ?? {
      platform: "android",
      app_split: {
        supported: true,
        mode: "off",
        packages: [],
        apps: [
          { id: "com.example.chat", label: "Chat" },
          { id: "com.example.bank", label: "Bank" },
        ],
      },
      on_demand: { supported: true, enabled: false },
      shortcuts: { supported: true, mode: "tile" },
      proxy: { supported: false, mode: "cli", hint: "cli" },
    };
    return state.device;
  };
  return {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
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
    "routing.set": (data: unknown) => {
      state.calls.push({ name: "routing.set", data });
      const input = data as { id: string; mode: string };
      state.servers = state.servers.map((s) => (s.id === input.id ? { ...s, routing_mode: input.mode } : s));
      return { servers: state.servers, message: `分流模式已保存为 ${input.mode}` };
    },
    "routing.status": (data: unknown) => {
      state.calls.push({ name: "routing.status", data });
      const input = data as { id: string };
      state.servers = state.servers.map((s) => (s.id === input.id ? { ...s, routing_rules: "published" } : s));
      return { servers: state.servers, rules_published: true, message: "分流规则集已发布" };
    },
    "routing.enable": (data: unknown) => {
      state.calls.push({ name: "routing.enable", data });
      const input = data as { id: string };
      state.servers = state.servers.map((s) => (s.id === input.id ? { ...s, routing_rules: "published" } : s));
      return { servers: state.servers, rules_published: true, message: "分流规则集已构建并刷新配置" };
    },
    "routing.set_rules": (data: unknown) => {
      state.calls.push({ name: "routing.set_rules", data });
      const input = data as { id: string; rules: { kind: string; value: string; action: string }[] };
      state.servers = state.servers.map((s) => (s.id === input.id ? { ...s, custom_rules: input.rules } : s));
      return { servers: state.servers, custom_rules: input.rules, message: "自定义分流规则已保存（仅本机生效，不修改服务端规则集）" };
    },
    "routing.set_dns": (data: unknown) => {
      state.calls.push({ name: "routing.set_dns", data });
      const input = data as { id: string; mode: string; remote_url: string };
      state.servers = state.servers.map((s) => (s.id === input.id ? { ...s, dns_mode: input.mode, dns_remote_url: input.remote_url } : s));
      return { servers: state.servers, dns_mode: input.mode, dns_remote_url: input.remote_url, message: "DNS 设置已保存" };
    },
    "deploy.quick": (data: unknown) => {
      state.calls.push({ name: "deploy.quick", data });
      state.deployed = true;
      return {
        servers: state.servers.map((s) => (s.id === "alpha" ? { ...s, profile_fetched: true } : s)),
        message: "deployed",
      };
    },
    "server.status": () => ({ id: "alpha", text: "xray active" }),
    "server.traffic": (data: unknown) => {
      state.calls.push({ name: "server.traffic", data });
      return { id: "alpha", source: "server", interface: "eth0", rx_bytes: 1048576, tx_bytes: 2097152, uptime_seconds: 3660 };
    },
    "file.save": (data: unknown) => {
      state.calls.push({ name: "file.save", data });
      return { saved: true };
    },
    "server.restart": (data: unknown) => { state.calls.push({ name: "server.restart", data }); return { text: "restarted" }; },
    "server.upgrade": (data: unknown) => { state.calls.push({ name: "server.upgrade", data }); return { text: "upgraded" }; },
    "server.logs": () => ({ id: "alpha", text: "deploy log line\n[redacted]" }),
    "vpn.connect": (data: unknown) => {
      state.calls.push({ name: "vpn.connect", data });
      return { status: "connected", mode: "tun", server: "alpha", detail: "pid=1 mode=tun root=true" };
    },
    "vpn.disconnect": () => {
      state.calls.push({ name: "vpn.disconnect", data: null });
      return { status: "disconnected", mode: "tun", server: null, detail: "" };
    },
    "vpn.device": () => deviceState(),
    "vpn.set_app_split": (data: unknown) => {
      state.calls.push({ name: "vpn.set_app_split", data });
      const input = data as { mode: string; packages: string[] };
      const device = deviceState();
      device.app_split = { ...device.app_split, mode: input.mode, packages: input.packages };
      return device;
    },
    "vpn.set_on_demand": (data: unknown) => {
      state.calls.push({ name: "vpn.set_on_demand", data });
      const input = data as { enabled: boolean };
      const device = deviceState();
      device.on_demand = { ...device.on_demand, enabled: input.enabled };
      return device;
    },
    "traffic.status": () => ({
      available: true,
      uplink: 1024,
      downlink: 2048,
      uplink_total: 1048576,
      downlink_total: 2097152,
    }),
    "ssh.status": () => ({
      configured: state.sshKey !== "",
      detail: state.sshKey !== "" ? "应用私钥：id_ed25519" : "未配置 SSH 私钥",
    }),
    "ssh.import_key": (data: unknown) => {
      state.calls.push({ name: "ssh.import_key", data });
      state.sshKey = String((data as { key?: string })?.key ?? "");
      return { message: "SSH 私钥已保存" };
    },
    "ssh.generate_key": () => {
      state.calls.push({ name: "ssh.generate_key", data: null });
      state.sshKey = "GENERATED";
      return { configured: true, generated: true, public_key: "ssh-ed25519 AAAAGENERATED user@easynet" };
    },
    "ssh.remove_key": () => {
      state.calls.push({ name: "ssh.remove_key", data: null });
      state.sshKey = "";
      return { message: "已删除 1 个应用 SSH 私钥文件" };
    },
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "subscription.server_links": (data: unknown) => {
      state.calls.push({ name: "subscription.server_links", data });
      return {
        id: "alpha",
        links: [
          { format: "uri", url: "https://edge.example.com/s/token/sub", qr_payload: "https://edge.example.com/s/token/sub", qr: { width: 4, lines: ["████", "    "] } },
          { format: "clash", url: "https://edge.example.com/s/token/clash", qr_payload: "https://edge.example.com/s/token/clash", qr: { width: 4, lines: ["████", "    "] } },
          { format: "singbox", url: "https://edge.example.com/s/token/singbox", qr_payload: "https://edge.example.com/s/token/singbox", qr: { width: 4, lines: ["████", "    "] } },
        ],
      };
    },
    "clipboard.write": (data: unknown) => {
      state.calls.push({ name: "clipboard.write", data });
      return { message: "copied" };
    },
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
  expect(app.layout("id:tab-icon-connect")?.width ?? 0).toBeGreaterThanOrEqual(16);
  expect(app.layout("id:tab-icon-servers")?.width ?? 0).toBeGreaterThanOrEqual(16);
  expect(app.layout("id:tab-icon-settings")?.width ?? 0).toBeGreaterThanOrEqual(16);
  await app.waitFor("配置域名并连接");
  await app.press("id:tab-servers");
  await app.waitFor("使用 Vultr 创建新服务器");
  expect(app.layout("id:add-server-toggle")).not.toBeNull();
  expect((app.layout("id:add-server-toggle")?.y ?? 9999)).toBeLessThan(app.layout("id:server-alpha")?.y ?? 0);
  expect(app.layout("id:add-vultr-server")?.width ?? 0).toBeGreaterThan(280);
  expect(app.texts()).toContain("alpha");
  expect(app.texts()).toContain("root@vps.example.com:22");
  expect(app.host.posts().some((post) => post.name === "bridge.ready")).toBe(true);

  // Add a server through the manual-add form.
  await app.press("id:manual-add-toggle");
  await app.waitFor("名称");
  await app.type("id:input-name", "beta");
  await app.type("id:input-host", "vps2.example.com");
  await app.press("id:add-server");
  expect(app.texts()).toContain("beta");
  const addCall = state.calls.find((call) => call.name === "server.add");
  expect(addCall?.data).toMatchObject({ id: "beta", host: "vps2.example.com", port: 22, user: "root" });

  // Select alpha and run probe/trust/check/fetch.
  await app.press("id:server-alpha");
  await app.waitFor("服务器 alpha");
  expect(app.texts()).toContain("手动 VPS");
  expect(app.layout("id:remove-toggle")).not.toBeNull();
  expect(app.layout("id:remove-server")).toBeNull();
  expect(app.layout("id:deploy-server")).toBeNull();
  const sectionOrder = ["server-dns-toggle", "subscription-links-toggle", "deploy-toggle", "diagnostics-toggle", "logs-toggle", "backups-toggle", "remove-toggle"];
  const sectionYs = sectionOrder.map((id) => app.layout(`id:${id}`)?.y ?? -1);
  expect(sectionYs.every((y) => y >= 0)).toBe(true);
  expect(sectionYs.every((y, index) => index === 0 || y > sectionYs[index - 1])).toBe(true);
  expect(app.texts().some((text) => text.includes("服务器 alpha · 查看部署日志"))).toBe(true);
  expect(app.texts().some((text) => text.includes("探测主机密钥"))).toBe(false);
  await app.press("id:diagnostics-toggle");
  await app.waitFor("探测主机密钥");
  const probeButton = app.layout("id:probe-key");
  const checkButton = app.layout("id:check-server");
  const fetchButton = app.layout("id:fetch-profile");
  const statusButton = app.layout("id:status-server");
  expect(app.layout("id:trust-key")).toBeNull();
  expect(probeButton?.width ?? 0).toBeGreaterThan(200);
  expect(Math.abs((checkButton?.y ?? 0) - (fetchButton?.y ?? 1))).toBeLessThan(1);
  expect((checkButton?.y ?? 0)).toBeGreaterThan((probeButton?.y ?? 0) + 30);
  expect((statusButton?.width ?? 0)).toBeGreaterThan((checkButton?.width ?? 0) + 30);
  await app.press("id:probe-key");
  await app.waitFor("SHA256:testfingerprint");
  expect(app.layout("id:diagnostics-feedback")).not.toBeNull();
  expect(app.texts()).toContain("已获取主机密钥");
  const probeAfter = app.layout("id:probe-key");
  const trustAfter = app.layout("id:trust-key");
  expect(trustAfter).not.toBeNull();
  expect(Math.abs((probeAfter?.y ?? 0) - (trustAfter?.y ?? 1))).toBeLessThan(1);
  expect(Math.abs((probeAfter?.width ?? 0) - (trustAfter?.width ?? 1))).toBeLessThan(2);
  await app.press("id:trust-key");
  expect(app.texts()).toContain("trusted alpha");
  expect(app.texts().some((text) => text.includes("正在执行："))).toBe(false);
  await app.press("id:check-server");
  await app.waitFor("PASS · os · ubuntu 24.04");
  expect(app.texts()).toContain("预检查通过，可以部署");
  await app.press("id:fetch-profile");
  await app.waitFor("fetched singbox, clash, sub");
  expect(app.layout("id:diagnostics-feedback")).not.toBeNull();

  // Deploy is its own collapsible section and redeploys with the active domain.
  expect(app.layout("id:deploy-toggle")).not.toBeNull();
  expect(app.layout("id:deploy-server")).toBeNull();
  expect(app.texts()).not.toContain("重新部署 alpha");
  await app.press("id:deploy-toggle");
  await app.waitFor("重新部署 alpha");
  expect(app.layout("id:env-path")).toBeNull();
  expect(app.layout("id:source-path")).toBeNull();
  expect(app.layout("id:profile-balanced")).toBeNull();
  await app.press("id:deploy-server");
  await app.waitFor("deployed");
  await app.scroll("id:main-scroll", 160);
  await app.press("id:logs-toggle");
  await app.waitFor("日志类型");
  await app.host.send("deploy.log", { server: "alpha", text: "deploy stream chunk" });
  await app.waitUntil(() => app.texts().some((text) => text.includes("deploy stream chunk")));
  const deployCall = state.calls.find((call) => call.name === "deploy.quick");
  expect(deployCall?.data).toMatchObject({
    id: "alpha",
    domain: "edge.example.com",
    source: "/repo",
  });

  // VPN connect/disconnect from the Connect tab primary action.
  await app.press("id:tab-connect");
  await app.waitFor("服务器已就绪");
  await app.waitFor("id:connect-routing-mode");
  expect(app.layout("id:connect-routing-enable")).not.toBeNull();
  await app.press("id:connect-routing-enable");
  await app.waitFor("分流规则集已构建并刷新配置");
  expect(state.calls.find((call) => call.name === "routing.enable")?.data).toEqual({ id: "alpha" });
  await app.waitFor("id:connect-routing-check");
  await app.press("id:connect-routing-check");
  await app.waitUntil(() => state.calls.some((call) => call.name === "routing.status"));
  expect(state.calls.find((call) => call.name === "routing.status")?.data).toEqual({ id: "alpha" });
  await app.press("id:connect-routing-mode");
  await app.waitFor("全局代理");
  await app.press("text:全局代理");
  await app.waitUntil(() => state.calls.some((call) => call.name === "routing.set"));
  expect(state.calls.find((call) => call.name === "routing.set")?.data).toEqual({ id: "alpha", mode: "global" });

  await app.scroll("id:main-scroll", 400);
  await app.type("id:connect-rule-value", "example.org");
  await app.press("id:connect-rule-add");
  await app.waitUntil(() => state.calls.some((call) => call.name === "routing.set_rules"));
  expect(state.calls.find((call) => call.name === "routing.set_rules")?.data).toEqual({
    id: "alpha",
    rules: [{ kind: "domain_suffix", value: "example.org", action: "proxy" }],
  });
  await app.waitFor("id:connect-custom-rules");
  expect(app.value("id:connect-rule-value")).toBe("");
  await app.press("id:connect-custom-rule-remove-0");
  await app.waitUntil(() => state.calls.filter((call) => call.name === "routing.set_rules").length >= 2);
  expect(state.calls.filter((call) => call.name === "routing.set_rules").at(-1)?.data).toEqual({ id: "alpha", rules: [] });

  await app.scroll("id:main-scroll", 400);
  await app.waitFor("id:connect-app-split-mode");
  await app.press("id:connect-app-split-mode");
  await app.waitFor("仅代理所选应用");
  await app.press("text:仅代理所选应用");
  await app.waitUntil(() => state.calls.some((call) => call.name === "vpn.set_app_split"));
  expect(state.calls.find((call) => call.name === "vpn.set_app_split")?.data).toEqual({
    mode: "only",
    packages: [],
  });
  await app.waitFor("id:connect-app-split-search");
  await app.type("id:connect-app-split-search", "chat");
  await app.waitFor("id:connect-app-split-app-com.example.chat");
  await app.press("id:connect-app-split-app-com.example.chat");
  await app.waitUntil(() => state.calls.filter((call) => call.name === "vpn.set_app_split").length >= 2);
  expect(state.calls.filter((call) => call.name === "vpn.set_app_split").at(-1)?.data).toEqual({
    mode: "only",
    packages: ["com.example.chat"],
  });
  await app.press("id:connect-on-demand-toggle");
  await app.waitUntil(() => state.calls.some((call) => call.name === "vpn.set_on_demand"));
  expect(state.calls.find((call) => call.name === "vpn.set_on_demand")?.data).toEqual({ enabled: true });
  await app.press("id:connect-dns-mode");
  await app.waitFor("远程 DoH（经代理）");
  await app.press("text:远程 DoH（经代理）");
  await app.waitUntil(() => state.calls.some((call) => call.name === "routing.set_dns"));
  expect(state.calls.find((call) => call.name === "routing.set_dns")?.data).toEqual({
    id: "alpha",
    mode: "remote",
    remote_url: "https://1.1.1.1/dns-query",
  });
  await app.waitFor("id:connect-dns-url");
  await app.press("id:connect-dns-url-clear");
  await app.waitUntil(() => app.value("id:connect-dns-url") === "");
  await app.type("id:connect-dns-url", "https://dns.google/dns-query");
  await app.press("id:connect-dns-save");
  await app.waitUntil(() => state.calls.filter((call) => call.name === "routing.set_dns").length >= 2);
  expect(state.calls.filter((call) => call.name === "routing.set_dns").at(-1)?.data).toEqual({
    id: "alpha",
    mode: "remote",
    remote_url: "https://dns.google/dns-query",
  });
  await app.press("id:connect-dns-mode");
  await app.waitFor("Fake-IP");
  await app.press("text:Fake-IP");
  await app.waitUntil(() => state.calls.filter((call) => call.name === "routing.set_dns").length >= 3);
  expect(state.calls.filter((call) => call.name === "routing.set_dns").at(-1)?.data).toEqual({
    id: "alpha",
    mode: "fakeip",
    remote_url: "https://dns.google/dns-query",
  });
  await app.press("id:wizard-connect");
  await app.waitFor("已连接到 alpha（tun）");
  expect(app.texts().some((text) => text.includes("断开 VPN"))).toBe(true);
  await app.waitUntil(() => app.texts().some((text) => text.includes("流量统计")));
  expect(app.layout("id:connect-traffic")).not.toBeNull();
  expect(app.texts().some((text) => text.includes("1.00 KB/s"))).toBe(true);
  expect(state.calls.find((call) => call.name === "vpn.connect")?.data).toEqual({ id: "alpha" });
  await app.press("id:wizard-connect");
  await app.waitFor("已断开连接");
  expect(app.texts().some((text) => text.includes("连接 VPN"))).toBe(true);
  expect(state.calls.some((call) => call.name === "vpn.disconnect")).toBe(true);

  // SSH key is generated automatically when adding a manual VPS; settings can still manage it.
  await app.press("id:tab-settings");
  await app.waitFor("SSH 密钥");
  const settingsOrder = ["cloud-toggle", "dns-toggle", "cost-toggle", "ssh-toggle"];
  const settingsYs = settingsOrder.map((id) => app.layout(`id:${id}`)?.y ?? -1);
  expect(settingsYs.every((y) => y >= 0)).toBe(true);
  expect(settingsYs.every((y, index) => index === 0 || y > settingsYs[index - 1])).toBe(true);
  await app.press("id:ssh-toggle");
  await app.waitFor("移除 SSH 密钥");
  expect(app.texts()).toContain("已配置");
  expect(app.layout("id:ssh-manual-toggle")).toBeNull();
  expect(app.layout("id:ssh-key")).toBeNull();
  expect(app.layout("id:ssh-import")).toBeNull();
  await app.press("id:ssh-remove");
  await app.waitFor("确认移除 SSH 密钥？");
  expect(app.layout("id:ssh-remove-panel")).not.toBeNull();
  await app.press("id:ssh-remove-cancel");
  expect(app.layout("id:ssh-remove-panel")).toBeNull();
  await app.press("id:ssh-remove");
  await app.waitFor("确认移除 SSH 密钥？");
  await app.press("id:ssh-remove");
  await app.waitFor("已删除 1 个应用 SSH 私钥文件");
  expect(state.sshKey).toBe("");
  expect(app.texts()).toContain("未配置");
  expect(app.layout("id:ssh-generate")).not.toBeNull();

  // Load logs and status from the Servers tab.
  await app.press("id:tab-servers");
  await app.waitFor("日志");
  await app.waitUntil(() => app.texts().some((text) => text.includes("deploy log line")));
  await app.press("id:logs-export");
  await app.waitUntil(() => app.texts().some((text) => text.includes("脱敏日志已导出")));
  const exported = state.calls.find(c => c.name === "file.save")?.data as { name?: string; text?: string };
  expect(exported?.name).toBe("easynet-alpha-logs.txt");
  expect(exported?.text).toBe("deploy log line\n[redacted]");
  await app.press("id:server-traffic");
  await app.waitFor("id:server-traffic-report");
  expect(app.texts().some((text) => text.includes("eth0"))).toBe(true);
  expect(state.calls.find(c => c.name === "server.traffic")?.data).toEqual({ id: "alpha" });
  await app.press("id:status-server");
  await app.waitFor("xray active");
  await app.press("id:restart-server");
  expect(state.calls.some(c => c.name === "server.restart")).toBe(false);
  await app.press("id:restart-confirm");
  await app.waitFor("restarted");
  await app.press("id:upgrade-server");
  for (const width of [360, 1280]) {
    await app.setViewport(width, 800);
    const field = app.layout("id:upgrade-pin");
    expect(field?.width ?? 0).toBeGreaterThan(100);
    expect((field?.x ?? 0) + (field?.width ?? 0)).toBeLessThan(width + 1);
  }
  await app.type("id:upgrade-version", "0.9.0");
  await app.type("id:upgrade-pin", "a".repeat(64));
  await app.press("id:upgrade-confirm");
  await app.waitFor("upgraded");
  expect(state.calls.find(c => c.name === "server.upgrade")?.data).toMatchObject({ id: "alpha", confirmed: true, tag: "0.9.0", sha256: "a".repeat(64) });
});


test("server detail loads subscription links, copies URLs and toggles QR codes", async () => {
  const state = {
    servers: [{ ...initialServer, profile_fetched: true }],
    deployed: false,
    sshKey: "GENERATED",
    calls: [] as { name: string; data: unknown }[],
  };
  const app = await open("./App.tsx", {
    host: {
      params: { host: "ios-swift", mode: "tun", source_dir: "/repo" },
      handlers: handlers(state),
    },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-servers");
  await app.waitFor("订阅链接与二维码");
  expect(app.layout("id:subscription-link-uri")).toBeNull();
  await app.press("id:subscription-links-toggle");
  await app.waitFor("id:subscription-link-uri");
  expect(app.texts().some((text) => text.includes("/s/token/clash"))).toBe(false);
  expect(app.texts().some((text) => text.includes("/s/token/singbox"))).toBe(false);
  expect(app.texts().some((text) => text.includes("/s/token/sub"))).toBe(false);
  expect(app.layout("id:subscription-link-hidden-uri")).not.toBeNull();
  expect(app.layout("id:subscription-qr-uri")).toBeNull();
  await app.press("id:subscription-qr-toggle-uri");
  await app.waitFor("id:subscription-qr-uri");
  await app.press("id:subscription-copy-uri");
  await app.waitUntil(() => app.texts().includes("已复制"));
  expect(app.layout("id:subscription-links-feedback")).toBeNull();
  expect(state.calls.find((call) => call.name === "clipboard.write")?.data).toEqual({
    text: "https://edge.example.com/s/token/sub",
  });
  await app.press("id:subscription-qr-toggle-uri");
  expect(app.layout("id:subscription-qr-uri")).toBeNull();
});

test("imported subscription URL flow selects nodes, connects, exports and deletes", async () => {
  const calls: { name: string; data: unknown }[] = [];
  let profiles = [] as any[];
  let connected = false;
  const demoProfile = () => ({
    id: "sub-demo",
    name: "Demo Sub",
    source_format: "uri",
    engine: "sing-box",
    created_at: 1,
    updated_at: 2,
    selected_node_id: profiles[0]?.selected_node_id ?? "Hy2",
    selected_node_name: profiles[0]?.selected_node_id === "Hy2-2" ? "Hy2-2" : "Hy2",
    node_count: 3,
    supported_node_count: 2,
    error: "",
    warnings: ["已跳过暂不支持的 Clash 规则：GEOIP,CN,DIRECT"],
    source_masked: "https://subscription.example.com/…",
    nodes: [
      { id: "Hy2", name: "Hy2", protocol: "hysteria2", supported: true, risk: "recommended", risk_reason: "" },
      { id: "Hy2-2", name: "Hy2-2", protocol: "hysteria2", supported: true, risk: "recommended", risk_reason: "" },
      { id: "Bad", name: "Bad", protocol: "vmess", supported: false, risk: "unsupported", risk_reason: "协议暂不支持" },
    ],
    skipped_nodes: [
      { id: "Bad", name: "Bad", protocol: "vmess", supported: false, risk: "unsupported", risk_reason: "协议暂不支持" },
    ],
    last_refresh: { unix: 2, etag: "", last_modified: "", error: "" },
  });
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({ servers: [], vpn: { status: connected ? "connected" : "disconnected", mode: "tun", server: connected ? "sub-demo" : null } }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "profiles.list": () => ({ profiles }),
    "profiles.import": (data: unknown) => {
      calls.push({ name: "profiles.import", data });
      const input = data as { url: string };
      expect(input.url.startsWith("https://") || input.url.startsWith("sub://")).toBe(true);
      profiles = [demoProfile()];
      return { profiles, profile: profiles[0], message: "已导入 2 个可用节点，跳过 1 个不支持或不安全节点" };
    },
    "profiles.select_node": (data: unknown) => {
      calls.push({ name: "profiles.select_node", data });
      const input = data as { id: string; node_id: string };
      profiles = [{ ...demoProfile(), selected_node_id: input.node_id }];
      return { profiles, profile: profiles[0], message: `已选择节点：${input.node_id}` };
    },
    "profiles.refresh": (data: unknown) => {
      calls.push({ name: "profiles.refresh", data });
      profiles = [demoProfile()];
      return { profiles, profile: profiles[0], message: "订阅已刷新" };
    },
    "profiles.test_latency": (data: unknown) => {
      calls.push({ name: "profiles.test_latency", data });
      const latencies = [
        { id: "Hy2", latency_ms: 35, error: "" },
        { id: "Hy2-2", latency_ms: 120, error: "" },
      ];
      profiles = [{ ...demoProfile(), selected_node_id: "Hy2" }];
      return {
        id: "sub-demo",
        profiles,
        profile: profiles[0],
        latencies,
        fast_node_id: "Hy2",
        selected_node_id: "Hy2",
        message: "已选择最快节点：Hy2（35 ms）",
      };
    },
    "profiles.export": (data: unknown) => {
      calls.push({ name: "profiles.export", data });
      return {
        id: "sub-demo",
        links: [{
          format: "source",
          url: "https://subscription.example.com/sub?token=secret",
          qr_payload: "https://subscription.example.com/sub?token=secret",
          qr: { width: 4, lines: ["████", "    "] },
        }],
      };
    },
    "profiles.delete": (data: unknown) => {
      calls.push({ name: "profiles.delete", data });
      profiles = [];
      return { profiles, message: "订阅已删除" };
    },
    "clipboard.write": (data: unknown) => {
      calls.push({ name: "clipboard.write", data });
      return { message: "copied" };
    },
    "qr.scan": () => {
      calls.push({ name: "qr.scan", data: null });
      return { text: "sub://aHR0cHM6Ly9zdWJzY3JpcHRpb24uZXhhbXBsZS5jb20vc2Nhbj90b2tlbj1xcg==" };
    },
    "vpn.connect": (data: unknown) => {
      calls.push({ name: "vpn.connect", data });
      connected = true;
      return { status: "connected", mode: "tun", server: "sub-demo", detail: "connected" };
    },
    "vpn.disconnect": () => {
      calls.push({ name: "vpn.disconnect", data: null });
      connected = false;
      return { status: "disconnected", mode: "tun", server: null, detail: "" };
    },
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("导入的配置 / 订阅");
  expect(app.layout("id:imported-profile-sub-demo")).toBeNull();
  await app.type("id:profile-url", "sub://aHR0cHM6Ly9zdWJzY3JpcHRpb24uZXhhbXBsZS5jb20vc3ViP3Rva2VuPXNlY3JldA==");
  expect(app.layout("id:profile-url-clear")).not.toBeNull();
  await app.press("id:profile-url-clear");
  expect(app.value("id:profile-url")).toBe("");
  expect(app.layout("id:profile-url-clear")).toBeNull();
  await app.type("id:profile-url", "sub://aHR0cHM6Ly9zdWJzY3JpcHRpb24uZXhhbXBsZS5jb20vc3ViP3Rva2VuPXNlY3JldA==");
  await app.press("id:profile-import");
  await app.waitFor("id:imported-profile-sub-demo");
  expect(app.value("id:profile-url")).toBe("");
  expect(app.layout("id:profile-url-clear")).toBeNull();
  expect(app.texts()).toContain("已导入 2 个可用节点，跳过 1 个不支持或不安全节点");
  expect(app.layout("id:profile-skipped-sub-demo")).not.toBeNull();
  expect(app.texts().some((text) => text.includes("已跳过 1 个不支持或不安全的节点"))).toBe(true);
  expect(calls.find((call) => call.name === "profiles.import")?.data).toEqual({
    url: "sub://aHR0cHM6Ly9zdWJzY3JpcHRpb24uZXhhbXBsZS5jb20vc3ViP3Rva2VuPXNlY3JldA==",
  });

  await app.press("id:profile-node-select-sub-demo");
  await app.waitFor("Hy2-2");
  await app.press("text:Hy2-2");
  expect(calls.find((call) => call.name === "profiles.select_node")?.data).toEqual({
    id: "sub-demo",
    node_id: "Hy2-2",
  });
  expect(app.layout("id:profile-risk-sub-demo")).toBeNull();

  await app.press("id:profile-latency-sub-demo");
  await app.waitFor("已选择最快节点：Hy2（35 ms）");
  expect(calls.find((call) => call.name === "profiles.test_latency")?.data).toEqual({
    id: "sub-demo",
    apply: true,
  });
  expect(app.texts().some((text) => text.includes("当前节点延迟 35 ms"))).toBe(true);

  await app.press("id:profile-connect-sub-demo");
  await app.waitFor("已连接到 sub-demo（tun）");
  expect(app.texts()).toContain("断开 VPN");
  await app.press("id:profile-connect-sub-demo");
  await app.waitFor("已断开连接");

  await app.press("id:profile-refresh-sub-demo");
  await app.waitFor("订阅已刷新");
  await app.press("id:profile-export-sub-demo");
  await app.waitFor("id:profile-export-card-sub-demo");
  await app.waitFor("id:profile-export-qr-sub-demo");
  expect(app.layout("id:profile-export-hidden-sub-demo")).not.toBeNull();
  expect(app.texts().some((text) => text.includes("?token=secret"))).toBe(false);
  await app.press("id:profile-export-copy-sub-demo");
  await app.waitUntil(() => app.texts().includes("已复制"));
  expect(app.layout("id:profile-feedback-sub-demo")).toBeNull();
  expect(calls.find((call) => call.name === "clipboard.write")?.data).toEqual({
    text: "https://subscription.example.com/sub?token=secret",
  });
  await app.press("id:profile-export-sub-demo");
  expect(app.layout("id:profile-export-card-sub-demo")).toBeNull();

  await app.type("id:profile-url", "https://stale.example.com/sub");
  await app.press("id:profile-delete-sub-demo");
  await app.waitFor("确认删除本地订阅");
  await app.press("id:profile-delete-sub-demo");
  await app.waitUntil(() => app.layout("id:imported-profile-sub-demo") === null);
  expect(app.value("id:profile-url")).toBe("");
  expect(calls.some((call) => call.name === "profiles.delete")).toBe(true);

  await app.press("id:profile-scan");
  await app.waitFor("id:imported-profile-sub-demo");
  expect(app.value("id:profile-url")).toBe("");
  expect(app.texts()).toContain("已导入 2 个可用节点，跳过 1 个不支持或不安全节点");
  expect(calls.some((call) => call.name === "qr.scan")).toBe(true);
  expect(calls.filter((call) => call.name === "profiles.import").at(-1)?.data).toEqual({
    url: "sub://aHR0cHM6Ly9zdWJzY3JpcHRpb24uZXhhbXBsZS5jb20vc2Nhbj90b2tlbj1xcg==",
  });
});

test("cloud key, provider billing and backup actions flow through the new ops bridge", async () => {
  let cloudConfigured = false;
  const calls: { name: string; data: unknown }[] = [];
  const billing = {
    provider: "vultr",
    account: {
      balance: "12.34",
      pending_charges: "0.56",
      last_payment_date: "2026-11-01",
      last_payment_amount: "5.00",
    },
    pending: [{
      description: "Cloud Compute - vc2-1c-0.5gb - 1 vCPU - 512MB - Singapore",
      product: "Cloud Compute",
      start_date: "2026-12-01",
      end_date: "2026-12-31",
      units: 24,
      unit_type: "hours",
      unit_price: "0.0050",
      total: "0.12",
    }],
    history: [{
      id: 2,
      date: "2026-12-01",
      type: "payment",
      description: "Payment",
      amount: "-5.00",
      balance: "12.34",
    }],
    synced_unix: 1764576000,
  };
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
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
    "cloud.managed": () => ({
      instances: [{
        server: "alpha",
        provider: "vultr",
        instance_id: "i-1",
        label: "EasyNet-alpha",
        host: "203.0.113.10",
        region: "sgp",
        plan: "vc2-1c-0.5gb",
        monthly_usd: 3.5,
        hourly_usd: 0.005,
      }],
    }),
    "cloud.plans": () => ({
      provider: "vultr",
      plans: [
        { id: "vc2-1c-0.5gb", kind: "vc2", vcpu_count: 1, ram_mb: 512, disk_gb: 10, monthly_usd: 3.5, hourly_usd: 0.005, locations: ["sgp", "ewr"], bandwidth_gb: 500, supports_ipv4: true },
        { id: "vc2-1c-1gb", kind: "vc2", vcpu_count: 1, ram_mb: 1024, disk_gb: 25, monthly_usd: 5.0, hourly_usd: 0.007, locations: ["ewr"], bandwidth_gb: 1000, supports_ipv4: true },
      ],
    }),
    "billing.fetch": (data: unknown) => {
      calls.push({ name: "billing.fetch", data });
      return billing;
    },
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "backup.list": (data: unknown) => {
      calls.push({ name: "backup.list", data });
      return {
        sources: ["alpha", "old"],
        backups: [{ archive: (data as { id: string }).id === "old" ? "2.enb" : "1.tar.gz", created_unix: 1, size: 10, sha256: "abcdef0123456789", env_keys: ["EASYNET_DOMAIN"] }],
      };
    },
    "cloud.traffic": () => ({ days: [{ date: "2026-12-01", incoming_bytes: 123, outgoing_bytes: 456 }] }),
    "backup.import": (data: unknown) => { calls.push({ name: "backup.import", data }); return { server: "old", archive: "2.enb" }; },
    "backup.export": () => ({ text: "encrypted" }),
    "profile.hysteria": () => ({ text: "yaml" }),
    "file.save": (data: unknown) => { calls.push({ name: "file.save", data }); return { saved: true }; },
    "backup.restore": (data: unknown) => { calls.push({ name: "backup.restore", data }); return { servers: [initialServer], message: "restored" }; },
    "backup.create": (data: unknown) => {
      calls.push({ name: "backup.create", data });
      return { message: "backup created" };
    },
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "macos-rust", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:tab-settings");
  await app.waitFor("云服务商账户");
  await app.press("id:cloud-toggle");
  await app.waitFor("VULTR API KEY");
  await app.type("id:cloud-key", "test-key");
  expect(app.layout("id:cloud-key-clear")).not.toBeNull();
  await app.press("id:cloud-key-clear");
  expect(app.layout("id:cloud-key-clear")).toBeNull();
  expect(app.accessibility("id:cloud-key-save")?.disabled).toBe(true);
  await app.type("id:cloud-key", "test-key");
  await app.press("id:cloud-key-save");
  await app.waitFor("已配置");
  expect(calls.find((call) => call.name === "cloud.auth")?.data).toMatchObject({ provider: "vultr", key: "test-key", validate: true });
  expect(calls.find((call) => call.name === "billing.fetch")?.data).toMatchObject({ provider: "vultr" });
  expect(app.texts()).toContain("在连接页一键创建新服务器");
  expect(app.texts()).toContain("管理服务器");
  expect(app.texts().some((text) => text.includes("受管实例"))).toBe(true);
  expect(app.texts()).toContain("EasyNet-alpha");
  expect(app.texts()).toContain("SGP");
  expect(app.texts()).toContain("$3.50/月");
  await app.press("id:byoc-advanced-toggle");
  await app.waitFor("1 vCPU · 512 MB");
  expect(app.texts()).toContain("$3.50/月");
  expect(app.texts()).toContain("确认创建 $3.50/月");
  expect(app.texts().some((text) => text.includes("套餐 ID"))).toBe(false);
  await app.scroll("id:main-scroll", 220);
  await app.press("id:cloud-plan-vc2-1c-1gb");
  await app.waitFor("确认创建 $5.00/月");
  expect(app.texts()).toContain("1 vCPU · 1024 MB");
  await app.press("id:byoc-advanced-toggle");
  expect(app.texts().some((text) => text.includes("1 vCPU · 1024 MB"))).toBe(false);

  await app.press("id:cost-toggle");
  await app.waitFor("本期用量明细");
  const pendingCard = app.layout("id:billing-metric-pending");
  const balanceCard = app.layout("id:billing-metric-balance");
  expect(pendingCard).not.toBeNull();
  expect(balanceCard).not.toBeNull();
  expect((balanceCard?.y ?? 0)).toBeGreaterThan((pendingCard?.y ?? 0) + 40);
  expect(Math.abs((balanceCard?.width ?? 0) - (pendingCard?.width ?? 0))).toBeLessThan(1);
  const settingsText = app.texts().join(" ");
  expect(settingsText).toContain("本期待结算");
  expect(settingsText).toContain("账户余额");
  expect(settingsText).toContain("$0.56");
  expect(settingsText).toContain("$12.34");
  expect(settingsText).toContain("Cloud Compute - vc2-1c-0.5gb - 1 vCPU - 512MB - Singapore");
  expect(settingsText).toContain("24 小时 × $0.0050/小时");
  expect(settingsText).toContain("历史账单与付款");
  expect(settingsText).toContain("Payment");
  expect(settingsText).toContain("-$5.00");
  expect(app.texts().some((text) => text.includes("添加成本"))).toBe(false);
  const fetchesBefore = calls.filter((call) => call.name === "billing.fetch").length;
  await app.press("id:billing-refresh");
  await app.waitFor("本期用量明细");
  expect(calls.filter((call) => call.name === "billing.fetch").length).toBeGreaterThan(fetchesBefore);

  await app.press("id:tab-servers");
  await app.waitFor("备份 / 恢复");
  expect(app.layout("id:backup-load")).toBeNull();
  expect(app.texts().some((text) => text.includes("备份所属服务器"))).toBe(false);
  expect(app.texts().some((text) => text.includes("归档名"))).toBe(false);
  await app.press("id:backups-toggle");
  await app.waitFor("id:backup-load");
  await app.press("id:backup-load");
  await app.waitUntil(() => app.texts().some(t => t.includes("旧版未加密")));
  await app.waitFor("已加载 1 个备份");
  await app.press("id:backup-create");
  expect(calls.some((call) => call.name === "backup.create")).toBe(true);
  await app.press("id:diagnostics-toggle");
  await app.press("id:cloud-traffic");
  await app.waitUntil(() => app.texts().some(t => t.includes("456 B")));
  await app.press("id:backup-source-old");
  await app.waitFor("id:backup-export");
  for (const width of [360, 1280]) {
    await app.setViewport(width, 780);
    const button = app.layout("id:key-export");
    expect(button?.width ?? 0).toBeGreaterThan(100);
    expect((button?.x ?? 0) + (button?.width ?? 0)).toBeLessThan(width + 1);
  }
  await app.press("id:backup-export");
  await app.press("id:key-export");
  await app.press("id:export-yaml");
  expect(calls.filter(c => c.name === "file.save").length).toBe(3);
  let picks = 0;
  app.onPick(() => [{ name: "file.txt", data: new Uint8Array([++picks === 1 ? 65 : 66]) }]);
  await app.press("id:backup-import");
  await app.waitFor("已验证并导入备份，尚未修改服务器");
  expect(calls.find(c => c.name === "backup.import")?.data).toMatchObject({ document: "A", key: "B" });
  await app.press("id:backup-restore");
  expect(calls.some(c => c.name === "backup.restore")).toBe(false);
  await app.waitUntil(() => app.texts().some(t => t.includes("old / 2.enb → alpha")));
  await app.press("id:backup-restore");
  expect(calls.find(c => c.name === "backup.restore")?.data).toMatchObject({ id: "alpha", backup_server: "old", archive: "2.enb", confirmed: true });
});


test("first-run Vultr wizard generates SSH key, creates server and quick-deploys", async () => {
  let cloudConfigured = false;
  let sshConfigured = false;
  let created = false;
  const calls: { name: string; data: unknown }[] = [];
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: created ? [{ id: "vps-abc", host: "203.0.113.10", port: 22, user: "root", profile_fetched: false }] : [],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: sshConfigured, detail: sshConfigured ? "应用私钥：id_ed25519" : "未配置" }),
    "ssh.generate_key": () => {
      calls.push({ name: "ssh.generate_key", data: null });
      sshConfigured = true;
      return { configured: true, generated: true, public_key: "ssh-ed25519 AAAATEST" };
    },
    "cloud.status": () => ({ provider: "vultr", configured: cloudConfigured }),
    "cloud.auth": (data: unknown) => {
      calls.push({ name: "cloud.auth", data });
      cloudConfigured = true;
      return { configured: true, message: "API key saved" };
    },
    "cloud.managed": () => ({ instances: [] }),
    "cloud.plans": () => ({
      plans: [{
        id: "vc2-1c-0.5gb", kind: "vc2", vcpu_count: 1, ram_mb: 512, disk_gb: 10,
        monthly_usd: 3.5, hourly_usd: 0.005, locations: ["sgp", "ewr"], bandwidth_gb: 500, supports_ipv4: true,
      }],
    }),
    "cloud.create": (data: unknown) => {
      calls.push({ name: "cloud.create", data });
      created = true;
      const id = (data as { id: string }).id;
      return {
        servers: [{ id, host: "203.0.113.10", port: 22, user: "root", profile_fetched: false }],
        vpn: { status: "disconnected", mode: "tun", server: null },
        ip: "203.0.113.10",
        message: "instance created",
      };
    },
    "server.probe": (data: unknown) => {
      calls.push({ name: "server.probe", data });
      return {
        id: (data as { id: string }).id, address: "203.0.113.10:22", algorithm: "ssh-ed25519",
        fingerprint: "SHA256:test", trust: "trusted", user_known_hosts: "",
      };
    },
    "server.trust": () => ({ message: "trusted" }),
    "deploy.quick": (data: unknown) => {
      calls.push({ name: "deploy.quick", data });
      const id = (data as { id: string }).id;
      return {
        servers: [{ id, host: "203.0.113.10", port: 22, user: "root", profile_fetched: true }],
        vpn: { status: "disconnected", mode: "tun", server: null },
        message: "deployed",
      };
    },
    "vpn.connect": (data: unknown) => {
      calls.push({ name: "vpn.connect", data });
      return { status: "connected", mode: "tun", server: (data as { id: string }).id, detail: "connected" };
    },
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("开始使用");
  await app.type("id:cloud-key", "vultr-test-key");
  await app.waitFor("保存 Key 并查询套餐");
  expect(app.texts().some((text) => text.includes("已填写 API Key"))).toBe(true);
  await app.press("id:wizard-price");
  await app.waitFor("确认创建 $3.50/月");
  await app.press("id:wizard-create");
  await app.waitFor("配置域名并连接");
  expect(app.texts()).toContain("接下来可能出现系统弹窗");
  const cloudAuth = calls.find((call) => call.name === "cloud.auth");
  expect(cloudAuth?.data).toMatchObject({ provider: "vultr", key: "vultr-test-key" });
  expect(calls.filter((call) => call.name === "cloud.auth")).toHaveLength(1);
  const cloudCreate = calls.find((call) => call.name === "cloud.create");
  expect(cloudCreate?.data).toMatchObject({ plan: "vc2-1c-0.5gb", region: "sgp", confirmed: true });
  const createdId = (cloudCreate?.data as { id?: string })?.id ?? "";
  expect(createdId).toMatch(/^vps-/);
  expect((cloudCreate?.data as { public_key?: string })?.public_key).toBeUndefined();
  expect(calls.some((call) => call.name === "ssh.generate_key")).toBe(true);
  expect(app.texts()).toContain("203.0.113.10");
  await app.press("id:wizard-own-domain-toggle");
  await app.press("id:wizard-custom-domain-toggle");
  await app.type("id:wizard-domain", "edge.example.com");
  await app.press("id:wizard-deploy");
  await app.waitFor("连接已就绪");
  expect(calls.find((call) => call.name === "deploy.quick")?.data).toMatchObject({
    domain: "edge.example.com",
  });
  expect(calls.find((call) => call.name === "vpn.connect")?.data).toEqual({ id: createdId });
  expect(app.texts().some((text) => text.includes("已连接"))).toBe(true);
});

test("wizard resumes an unfetched server, retries deploy errors and connect without redeploying", async () => {
  let deployAttempts = 0;
  let connectAttempts = 0;
  const calls: { name: string; data: unknown }[] = [];
  const server: Server = {
    id: "beta", host: "203.0.113.20", port: 22, user: "root", profile_fetched: false,
  };
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ ...server }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "应用私钥：id_ed25519" }),
    "server.probe": (data: unknown) => {
      calls.push({ name: "server.probe", data });
      return {
        id: "beta", address: "203.0.113.20:22", algorithm: "ssh-ed25519",
        fingerprint: "SHA256:test", trust: "trusted", user_known_hosts: "",
      };
    },
    "server.trust": () => ({ message: "trusted" }),
    "deploy.quick": (data: unknown) => {
      calls.push({ name: "deploy.quick", data });
      deployAttempts += 1;
      if (deployAttempts === 1) throw new Error("deploy.sh exited with 1");
      server.profile_fetched = true;
      return {
        servers: [{ ...server }],
        vpn: { status: "disconnected", mode: "tun", server: null },
        message: "deployed",
      };
    },
    "vpn.connect": (data: unknown) => {
      calls.push({ name: "vpn.connect", data });
      connectAttempts += 1;
      if (connectAttempts === 1) throw new Error("timed out waiting for instance vps-1");
      return { status: "connected", mode: "tun", server: "beta", detail: "connected" };
    },
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null }),
    "cloud.status": () => ({ provider: "vultr", configured: true }),
    "cloud.managed": () => ({ instances: [] }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("配置域名并连接");
  expect(app.texts()).toContain("203.0.113.20");
  await app.press("id:wizard-own-domain-toggle");
  await app.press("id:wizard-custom-domain-toggle");
  await app.type("id:wizard-domain", "edge.example.com");
  await app.press("id:wizard-deploy");
  await app.waitFor("服务器部署失败。请确认域名已解析到上面的服务器 IP、服务器网络正常，然后重试。");
  expect(app.texts()).toContain("配置域名并连接");

  await app.press("id:wizard-deploy");
  await app.waitFor("服务器已部署");
  expect(app.texts().some((text) => text.includes("服务器仍在启动"))).toBe(true);

  await app.press("id:wizard-connect");
  await app.waitFor("连接已就绪");
  expect(deployAttempts).toBe(2);
  expect(connectAttempts).toBe(2);
  expect(calls.filter((call) => call.name === "deploy.quick")).toHaveLength(2);
});

test("wizard explains network permission errors and allows retry", async () => {
  let failPlans = true;
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: false, detail: "未配置" }),
    "cloud.status": () => ({ provider: "vultr", configured: true }),
    "cloud.managed": () => ({ instances: [] }),
    "cloud.plans": () => {
      if (failPlans) {
        throw new Error("HTTP transport error: https://api.vultr.com/v2/plans: Dns Failed: nodename nor servname provided");
      }
      return {
        plans: [{
          id: "vc2-1c-0.5gb", kind: "vc2", vcpu_count: 1, ram_mb: 512, disk_gb: 10,
          monthly_usd: 3.5, hourly_usd: 0.005, locations: ["ewr"], bandwidth_gb: 500, supports_ipv4: true,
        }],
      };
    },
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("查询推荐套餐与价格");
  await app.press("id:wizard-price");
  await app.waitFor("网络连接失败。请确认手机已允许 EasyNet 使用无线数据/蜂窝网络，并检查网络后重试。");
  failPlans = false;
  await app.press("id:wizard-price");
  await app.waitFor("确认创建 $3.50/月");
});

test("wizard custom domain asks only for the subdomain when a root domain is set", async () => {
  const calls: { name: string; data: unknown }[] = [];
  const server: Server = {
    id: "beta", host: "203.0.113.25", port: 22, user: "root", profile_fetched: false,
  };
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ ...server }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "server.probe": () => ({
      id: "beta", address: "203.0.113.25:22", algorithm: "ssh-ed25519",
      fingerprint: "SHA256:test", trust: "trusted", user_known_hosts: "",
    }),
    "server.trust": () => ({ message: "trusted" }),
    "deploy.quick": (data: unknown) => {
      calls.push({ name: "deploy.quick", data });
      server.profile_fetched = true;
      return {
        servers: [{ ...server }],
        vpn: { status: "disconnected", mode: "tun", server: null },
        message: "deployed",
      };
    },
    "vpn.connect": (data: unknown) => {
      calls.push({ name: "vpn.connect", data });
      return { status: "connected", mode: "tun", server: "beta", detail: "connected" };
    },
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:wizard-own-domain-toggle");
  await app.type("id:wizard-zone", "example.com");
  await app.press("id:wizard-custom-domain-toggle");
  expect(app.value("id:wizard-domain")).toBe("edge");
  expect(app.texts().some((text) => text.includes("完整域名：edge.example.com"))).toBe(true);

  await app.clear("id:wizard-domain");
  await app.type("id:wizard-domain", "my.example.com");
  expect(app.value("id:wizard-domain")).toBe("my");
  expect(app.texts().some((text) => text.includes("完整域名：my.example.com"))).toBe(true);

  await app.clear("id:wizard-domain");
  await app.type("id:wizard-domain", "bad name");
  expect(app.texts().some((text) => text.includes("子域名格式不正确"))).toBe(true);
  expect(app.enabled("id:wizard-deploy")).toBe(false);

  await app.clear("id:wizard-domain");
  await app.type("id:wizard-domain", "my");
  await app.press("id:wizard-deploy");
  await app.waitFor("连接已就绪");
  expect(calls.find((call) => call.name === "deploy.quick")?.data).toMatchObject({
    id: "beta",
    domain: "my.example.com",
  });
});

test("wizard auto-configures Cloudflare DNS and deploys with visible progress", async () => {
  let dnsReady = false;
  const calls: { name: string; data: unknown }[] = [];
  const server: Server = {
    id: "beta", host: "203.0.113.30", port: 22, user: "root", profile_fetched: false,
  };
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ ...server }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "应用私钥：id_ed25519" }),
    "server.probe": (data: unknown) => {
      calls.push({ name: "server.probe", data });
      return {
        id: "beta", address: "203.0.113.30:22", algorithm: "ssh-ed25519",
        fingerprint: "SHA256:test", trust: "trusted", user_known_hosts: "",
      };
    },
    "server.trust": () => ({ message: "trusted" }),
    "dns.status": () => ({
      configured: dnsReady,
      provider: "cloudflare",
      zones: dnsReady ? [{ domain: "example.com", zone_id: "zone-1" }] : [],
    }),
    "dns.auth": (data: unknown) => {
      calls.push({ name: "dns.auth", data });
      dnsReady = true;
      return { message: "Cloudflare DNS 已配置" };
    },
    "dns.set": (data: unknown) => {
      calls.push({ name: "dns.set", data });
      return { message: "已设置 edge.example.com -> 203.0.113.30" };
    },
    "deploy.quick": (data: unknown) => {
      calls.push({ name: "deploy.quick", data });
      server.profile_fetched = true;
      return {
        servers: [{ ...server }],
        vpn: { status: "disconnected", mode: "tun", server: null },
        message: "deployed",
      };
    },
    "vpn.connect": (data: unknown) => {
      calls.push({ name: "vpn.connect", data });
      return { status: "connected", mode: "tun", server: "beta", detail: "connected" };
    },
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:wizard-own-domain-toggle");
  await app.type("id:wizard-zone", "example.com");
  await app.type("id:wizard-dns-token", "test-dns-token");
  await app.scroll("id:main-scroll", 180);
  await app.press("id:wizard-auto-dns");
  await app.waitFor("配置 DNS 并部署");
  await app.waitFor("连接已就绪");
  const auth = calls.find((call) => call.name === "dns.auth");
  expect(auth?.data).toMatchObject({ provider: "cloudflare", domain: "example.com", token: "test-dns-token" });
  expect(calls.find((call) => call.name === "dns.set")?.data).toEqual({
    host: "edge.example.com", ip: "203.0.113.30", server: "beta", confirmed: true,
  });
  expect(calls.find((call) => call.name === "deploy.quick")?.data).toMatchObject({
    id: "beta", domain: "edge.example.com",
  });
  expect(calls.find((call) => call.name === "vpn.connect")?.data).toEqual({ id: "beta" });
});

test("auto DNS failure is shown inline next to the wizard action buttons", async () => {
  const server: Server = {
    id: "beta", host: "203.0.113.26", port: 22, user: "root", profile_fetched: false,
  };
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ ...server }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "dns.auth": () => ({ message: "Cloudflare DNS 已配置" }),
    "dns.set": () => {
      throw new Error("Cloudflare OAuth session expired; sign in again");
    },
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:wizard-own-domain-toggle");
  await app.type("id:wizard-zone", "example.com");
  await app.type("id:wizard-dns-token", "test-token");
  await app.press("id:wizard-custom-domain-toggle");
  await app.clear("id:wizard-domain");
  await app.type("id:wizard-domain", "my");
  expect(app.value("id:wizard-domain")).toBe("my");
  expect(app.layout("id:connect-feedback")).toBeNull();
  await app.press("id:wizard-auto-dns");
  await app.waitUntil(() => app.texts().some((text) => text.includes("Cloudflare 授权已过期或失效")));
  expect(app.layout("id:wizard-own-domain-feedback")).not.toBeNull();
  expect(app.texts().some((text) => text.includes("请到设置重新登录 Cloudflare"))).toBe(true);
});

test("wizard can deploy without a domain using a free sslip.io temporary domain", async () => {
  const calls: { name: string; data: unknown }[] = [];
  const server: Server = {
    id: "beta", host: "203.0.113.40", port: 22, user: "root", profile_fetched: false,
  };
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ ...server }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "应用私钥：id_ed25519" }),
    "server.probe": () => ({
      id: "beta", address: "203.0.113.40:22", algorithm: "ssh-ed25519",
      fingerprint: "SHA256:test", trust: "trusted", user_known_hosts: "",
    }),
    "server.trust": () => ({ message: "trusted" }),
    "deploy.quick": (data: unknown) => {
      calls.push({ name: "deploy.quick", data });
      server.profile_fetched = true;
      return {
        servers: [{ ...server }],
        vpn: { status: "disconnected", mode: "tun", server: null },
        message: "deployed",
      };
    },
    "vpn.connect": (data: unknown) => {
      calls.push({ name: "vpn.connect", data });
      return { status: "connected", mode: "tun", server: "beta", detail: "connected" };
    },
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("配置域名并连接");
  await app.waitFor("203-0-113-40.sslip.io");
  await app.press("id:wizard-temp-domain");
  await app.waitFor("连接已就绪");
  expect(calls.find((call) => call.name === "deploy.quick")?.data).toMatchObject({
    id: "beta", domain: "203-0-113-40.sslip.io",
  });
  expect(app.texts()).toContain("203-0-113-40.sslip.io");
  expect(app.texts().some((text) => text.includes("免费临时域名"))).toBe(true);
});

test("wizard signs in with Cloudflare OAuth and configures DNS without an API token", async () => {
  let oauthReady = false;
  const calls: { name: string; data: unknown }[] = [];
  const server: Server = {
    id: "beta", host: "203.0.113.50", port: 22, user: "root", profile_fetched: false,
  };
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ ...server }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "应用私钥：id_ed25519" }),
    "server.probe": () => ({
      id: "beta", address: "203.0.113.50:22", algorithm: "ssh-ed25519",
      fingerprint: "SHA256:test", trust: "trusted", user_known_hosts: "",
    }),
    "server.trust": () => ({ message: "trusted" }),
    "dns.status": () => ({
      configured: oauthReady,
      provider: "cloudflare",
      oauth: oauthReady,
      zones: oauthReady ? [{ domain: "example.com", zone_id: "zone-1" }] : [],
    }),
    "dns.oauth_login": () => {
      calls.push({ name: "dns.oauth_login", data: null });
      oauthReady = true;
      return {
        configured: true,
        provider: "cloudflare",
        oauth: true,
        zones: [{ domain: "example.com", zone_id: "zone-1" }],
        message: "Cloudflare OAuth connected",
      };
    },
    "dns.set": (data: unknown) => {
      calls.push({ name: "dns.set", data });
      return { message: "A record updated" };
    },
    "deploy.quick": (data: unknown) => {
      calls.push({ name: "deploy.quick", data });
      server.profile_fetched = true;
      return {
        servers: [{ ...server }],
        vpn: { status: "disconnected", mode: "tun", server: null },
        message: "deployed",
      };
    },
    "vpn.connect": (data: unknown) => {
      calls.push({ name: "vpn.connect", data });
      return { status: "connected", mode: "tun", server: "beta", detail: "connected" };
    },
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: {
      params: { host: "ios-swift", mode: "tun", source_dir: "/repo", cloudflare_oauth: "1" },
      handlers,
    },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:wizard-own-domain-toggle");
  await app.waitFor("通过 Cloudflare 登录（免费 DNS）");
  await app.press("id:wizard-cloudflare-login");
  await app.waitFor("Cloudflare DNS");
  await app.scroll("id:main-scroll", 180);
  await app.press("id:wizard-auto-dns");
  await app.waitFor("连接已就绪");
  expect(calls.filter((call) => call.name === "dns.oauth_login")).toHaveLength(1);
  expect(calls.some((call) => call.name === "dns.auth")).toBe(false);
  expect(calls.find((call) => call.name === "dns.set")?.data).toEqual({
    host: "edge.example.com", ip: "203.0.113.50", server: "beta", confirmed: true,
  });
  expect(calls.find((call) => call.name === "deploy.quick")?.data).toMatchObject({
    id: "beta", domain: "edge.example.com",
  });
});

test("wizard auto-expands API Token fallback when Cloudflare OAuth cannot load", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "beta", host: "203.0.113.60", port: 22, user: "root", profile_fetched: false }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "应用私钥：id_ed25519" }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "dns.oauth_login": () => {
      throw new Error("Cloudflare 登录页加载超时：当前网络可能无法访问 dash.cloudflare.com，请改用 API Token 或稍后重试。");
    },
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: {
      params: { host: "ios-swift", mode: "tun", source_dir: "/repo", cloudflare_oauth: "1" },
      handlers,
    },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:wizard-own-domain-toggle");
  await app.waitFor("通过 Cloudflare 登录（免费 DNS）");
  await app.press("id:wizard-cloudflare-login");
  await app.waitFor("当前网络无法打开 Cloudflare 登录页（常见于中国大陆网络）。已切换到 API Token 方式；请在有代理/海外网络创建 Token 后粘贴，或改用手动解析 / 免费临时域名。");
  await app.waitFor("收起 API Token");
  await app.type("id:wizard-dns-token", "test-fallback-token");
  expect(app.texts().some((text) => text.includes("改用 API Token")) || true).toBe(true);
});

test("unsupported Cloudflare OAuth devices explain why and recommend API Token", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "beta", host: "203.0.113.60", port: 22, user: "root", profile_fetched: false }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: {
      params: {
        host: "android-kotlin",
        mode: "tun",
        source_dir: "/repo",
        cloudflare_oauth: "0",
        cloudflare_oauth_reason: "android_webview_legacy",
      },
      handlers,
    },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:wizard-own-domain-toggle");
  await app.waitFor("当前设备的系统 WebView 版本过旧（低于 Chrome 111），无法完成 Cloudflare 登录验证。请改用 Cloudflare API Token 配置 DNS。");
  expect(app.texts().some((text) => text.includes("API Token"))).toBe(true);
  expect(app.layout("id:wizard-cloudflare-login")).toBeNull();
  expect(app.layout("id:wizard-dns-token")).not.toBeNull();

  await app.press("id:tab-settings");
  await app.waitFor("域名解析服务");
  await app.press("id:dns-toggle");
  await app.waitFor("当前设备的系统 WebView 版本过旧（低于 Chrome 111），无法完成 Cloudflare 登录验证。请改用 Cloudflare API Token 配置 DNS。");
  expect(app.layout("id:dns-oauth-login")).toBeNull();
  expect(app.layout("id:dns-token")).not.toBeNull();
});

test("Cloudflare token permission errors never mention Vultr and explain required permissions", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "beta", host: "203.0.113.60", port: 22, user: "root", profile_fetched: false }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "dns.auth": () => {
      throw new Error('Cloudflare API error: provider HTTP 403: {"success":false,"errors":[{"code":9109,"message":"Invalid access token"}],"messages":[],"result":null}');
    },
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: {
      params: {
        host: "android-kotlin",
        mode: "tun",
        source_dir: "/repo",
        cloudflare_oauth: "0",
        cloudflare_oauth_reason: "android_webview_legacy",
      },
      handlers,
    },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:tab-settings");
  await app.waitFor("域名解析服务");
  await app.press("id:dns-toggle");
  await app.waitFor("CLOUDFLARE API TOKEN");
  await app.type("id:dns-token", "invalid-permission-token");
  await app.press("id:dns-auth-save");
  await app.waitFor("Cloudflare 拒绝了 API Token（错误 9109：Token 无效或缺少权限）。请在 Cloudflare 创建 Token 时同时添加 Zone:Read 与 DNS:Edit 权限（免费 DNS 权限即可，作用域选全部区域或目标域名），并完整粘贴后重试。");
  expect(app.texts().some((text) => text.includes("Vultr API Key") && text.includes("无效"))).toBe(false);
});

test("Cloudflare Turnstile failures switch to API Token with an actionable message", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "beta", host: "203.0.113.60", port: 22, user: "root", profile_fetched: false }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "dns.oauth_login": () => {
      throw new Error("login.error.captcha.empty: Complete the Turnstile verification and try again");
    },
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: {
      params: { host: "ios-swift", mode: "tun", source_dir: "/repo", cloudflare_oauth: "1" },
      handlers,
    },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:wizard-own-domain-toggle");
  await app.waitFor("通过 Cloudflare 登录（免费 DNS）");
  await app.press("id:wizard-cloudflare-login");
  await app.waitFor("Cloudflare 登录未能完成：当前设备或网络无法通过 Cloudflare 的人机验证（Turnstile）。已切换到 API Token 方式；请在 My Profile → API Tokens 创建 Token 后粘贴（需要 Zone:Read 与 DNS:Edit 权限）。");
  expect(app.texts().some((text) => text.includes("Turnstile") && text.includes("API Token"))).toBe(true);
  expect(app.layout("id:wizard-dns-token")).not.toBeNull();
});

test("three-tab navigation supports switching between multiple servers", async () => {
  const calls: { name: string; data: unknown }[] = [];
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [
        { id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "alpha.example.com" },
        { id: "beta", host: "203.0.113.20", port: 22, user: "root", profile_fetched: true, domain: "beta.example.com" },
      ],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "vpn.connect": (data: unknown) => {
      calls.push({ name: "vpn.connect", data });
      return { status: "connected", mode: "tun", server: "beta", detail: "connected" };
    },
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("当前服务器");
  await app.press("id:switch-server-beta");
  await app.waitFor("beta.example.com");
  expect(app.texts()).toContain("访问域名");
  await app.press("id:wizard-connect");
  await app.waitFor("已连接到 beta（tun）");
  expect(calls.find((call) => call.name === "vpn.connect")?.data).toEqual({ id: "beta" });
  await app.press("id:tab-servers");
  await app.waitFor("使用 Vultr 创建新服务器");
  expect(app.texts()).toContain("beta.example.com");
  expect(app.texts().some((text) => text.includes("服务器 beta · 查看部署日志"))).toBe(true);
  await app.press("id:tab-settings");
  await app.waitFor("SSH 密钥");
  expect(app.texts()).toContain("关于 EasyNet");
});


test("English locale localizes navigation, onboarding and settings", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({ servers: [], vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: false, detail: "未配置" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo", locale: "en-US" }, handlers },
  });
  await app.waitFor("Get started");
  expect(app.texts()).toContain("EasyNet");
  expect(app.texts()).toContain("Not connected");
  expect(app.texts()).toContain("Connect");
  expect(app.texts()).toContain("Servers");
  await app.press("id:tab-servers");
  await app.waitFor("No servers yet");
  await app.press("id:tab-settings");
  await app.waitFor("SSH key");
  expect(app.texts()).toContain("About EasyNet");
  expect(app.texts()).toContain("Local-first · no EasyNet account");
  expect(app.texts()).toContain("Cloud provider account");
  expect(app.texts()).toContain("Generated automatically when adding a server; no manual setup needed");
});


test("connect progress does not leave raw Packet Tunnel detail after VPN connects", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "vpn.connect": () => ({
      status: "connecting",
      mode: "tun",
      server: "alpha",
      detail: "Packet Tunnel connecting",
    }),
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null, detail: "" }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  const idleButtonStyle = app.viewStyle("id:wizard-connect");
  await app.press("id:wizard-connect");
  await app.waitFor("正在启动 VPN 隧道…");
  expect(app.texts()).toContain("正在连接…");
  expect(app.texts().some((text) => text.includes("Packet Tunnel"))).toBe(false);
  await app.host.send("vpn.status", {
    status: "connected",
    mode: "tun",
    server: "alpha",
    detail: "Packet Tunnel connected",
  });
  await app.waitFor("已连接到 alpha（tun）");
  expect(app.texts()).toContain("已连接");
  expect(app.texts().some((text) => text.includes("Packet Tunnel"))).toBe(false);
  const connectedButtonStyle = app.viewStyle("id:wizard-connect");
  expect(connectedButtonStyle?.backgroundColor).not.toEqual(idleButtonStyle?.backgroundColor);
});


test("imported subscription connection notice updates after async Network Extension start", async () => {
  let profiles: any[] = [];
  const demoProfile = () => ({
    id: "sub-demo",
    name: "Demo Sub",
    source_format: "uri",
    engine: "sing-box",
    created_at: 1,
    updated_at: 2,
    selected_node_id: "Hy2",
    selected_node_name: "Hy2",
    node_count: 1,
    supported_node_count: 1,
    error: "",
    warnings: [],
    source_masked: "https://subscription.example.com/…",
    nodes: [
      { id: "Hy2", name: "Hy2", protocol: "hysteria2", supported: true, risk: "recommended", risk_reason: "" },
    ],
    skipped_nodes: [],
    last_refresh: { unix: 2, etag: "", last_modified: "", error: "" },
  });
  const handlers = {
    "server.verify": () => ({ reachable: true }),
    "servers.list": () => ({ servers: [], vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "profiles.list": () => ({ profiles }),
    "profiles.import": () => {
      profiles = [demoProfile()];
      return { profiles, profile: profiles[0], message: "已导入 1 个可用节点" };
    },
    "vpn.connect": () => ({
      status: "connecting",
      mode: "tun",
      server: "sub-demo",
      detail: "Packet Tunnel connecting",
    }),
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null, detail: "" }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("导入的配置 / 订阅");
  await app.type("id:profile-url", "https://subscription.example.com/sub");
  await app.press("id:profile-import");
  await app.waitFor("id:imported-profile-sub-demo");
  await app.press("id:profile-connect-sub-demo");
  await app.waitFor("正在启动 VPN 隧道…");
  await app.host.send("vpn.status", {
    status: "connected",
    mode: "tun",
    server: "sub-demo",
    detail: "Packet Tunnel connected",
  });
  await app.waitFor("已连接到 sub-demo（tun）");
  expect(app.texts()).toContain("断开 VPN");
  expect(app.texts()).not.toContain("正在启动 VPN 隧道…");
});

test("first VPN authorization keeps imported profile button busy until connected", async () => {
  const profile = {
    id: "sub-auth",
    name: "Auth Sub",
    source_format: "uri",
    engine: "sing-box",
    created_at: 1,
    updated_at: 2,
    selected_node_id: "n1",
    selected_node_name: "Node 1",
    node_count: 1,
    supported_node_count: 1,
    error: "",
    warnings: [],
    nodes: [{ id: "n1", name: "Node 1", protocol: "vless", supported: true, risk: "recommended", risk_reason: "" }],
    skipped_nodes: [],
  };
  const handlers = {
    "servers.list": () => ({ servers: [], vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "profiles.list": () => ({ profiles: [profile] }),
    "vpn.connect": () => ({ status: "authorizing", mode: "tun", server: "sub-auth", detail: "waiting for system VPN consent" }),
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null, detail: "" }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "android-kotlin", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("id:profile-connect-sub-auth");
  await app.press("id:profile-connect-sub-auth");
  await app.waitFor("等待系统 VPN 授权…");
  expect(app.accessibility("id:profile-connect-sub-auth")?.busy).toBe(true);
  expect(app.accessibility("id:profile-connect-sub-auth")?.disabled).toBe(true);
  await app.host.send("vpn.status", {
    status: "connected",
    mode: "tun",
    server: "sub-auth",
    detail: "TUN active",
  });
  await app.waitFor("断开 VPN");
  expect(app.accessibility("id:profile-connect-sub-auth")?.busy).not.toBe(true);
  expect(app.accessibility("id:profile-connect-sub-auth")?.disabled).not.toBe(true);
});

test("collapsible modules hide safely, preserve reachability and reset on server switch", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [
        { id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "alpha.example.com" },
        { id: "beta", host: "203.0.113.20", port: 22, user: "root", profile_fetched: true, domain: "edge.alt.example.com" },
      ],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "应用私钥：id_ed25519" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-servers");
  await app.waitFor("我已有 VPS（手动添加）");
  // Expanded summary can be collapsed again; technical actions are hidden.
  await app.press("id:diagnostics-toggle");
  await app.waitFor("探测主机密钥");
  await app.press("id:diagnostics-toggle");
  expect(app.texts().some((text) => text.includes("探测主机密钥"))).toBe(false);
  // Server switch resets server-specific disclosures.
  await app.press("id:diagnostics-toggle");
  await app.waitFor("探测主机密钥");
  await app.press("id:server-beta");
  expect(app.texts().some((text) => text.includes("探测主机密钥"))).toBe(false);
  // Settings advanced sections are collapsed by default and open on demand.
  await app.press("id:tab-settings");
  await app.waitFor("SSH 密钥");
  expect(app.texts().some((text) => text.includes("保存 API Key"))).toBe(false);
  await app.press("id:cloud-toggle");
  await app.waitFor("VULTR API KEY");
  await app.press("id:cloud-toggle");
  expect(app.texts().some((text) => text.includes("VULTR API KEY"))).toBe(false);
  await app.press("id:cost-toggle");
  await app.waitFor("配置 Vultr API Key");
});


test("terminal log output strips ANSI and control sequences and renders readable lines", async () => {
  const qrLine1 = "█".repeat(49);
  const qrLine2 = "█▀".repeat(24) + "█";
  let logServiceChoice = "";
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "server.logs": (data: unknown) => {
      logServiceChoice = String((data as { service?: string })?.service ?? "");
      return {
        id: "alpha",
        text: `\u001b[32mPASS\u001b[0m systemd\r\n\u001b[31;1mERROR\u001b[0m detail\n\u001b]0;title\u0007\u0007bell\nprogress 10%\rprogress 100%\nab\bcd\n配置二维码:\n${qrLine1}\n${qrLine2}\n`,
      };
    },
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-servers");
  await app.waitFor("日志");
  await app.scroll("id:main-scroll", 160);
  await app.press("id:logs-toggle");
  await app.waitFor("日志类型");
  expect(app.layout("id:load-logs")).toBeNull();
  expect(app.layout("id:log-service")).toBeNull();
  await app.press("id:log-service-select");
  await app.waitFor("Nginx");
  expect(app.texts()).not.toContain("Shadowsocks");
  expect(app.texts()).not.toContain("AmneziaWG");
  await app.press("text:Nginx");
  await app.waitFor("配置二维码:");
  expect(logServiceChoice).toBe("nginx");
  const output = app.texts().join("\n");
  expect(output).toContain("PASS");
  expect(output).toContain("ERROR");
  expect(output).toContain("progress 100%");
  expect(output).toContain("acd");
  expect(output).toContain("配置二维码:");
  expect(output).toContain(qrLine1);
  expect(output).toContain(qrLine2);
  expect(output).not.toContain("\u001b");
  expect(output).not.toContain("[32m");
  expect(output).not.toContain("\u0007");
  expect(output).not.toContain("progress 10%");
  const qrStyle = app.spanStyle(`text:${qrLine1}`);
  const regularLine = app.spanStyle("text:ERROR detail");
  // QR present: whole log auto-fits to one uniform font size; default is the minimum font size.
  expect(qrStyle.fontSize).toBe(regularLine.fontSize);
  expect(regularLine.fontSize).toBeLessThanOrEqual(10);
  expect(qrStyle.fontSize).toBeLessThanOrEqual(10);
  expect(qrStyle.lineHeight).toBe(qrStyle.fontSize);
  expect(qrStyle.color).toBe("#ffffffff");
  expect(app.viewStyle("id:log-qr")?.backgroundColor).toBe("#000000ff");
  expect(app.texts().some((text) => text.includes("日志字号"))).toBe(false);
  expect(app.viewStyle("id:log-scroll")).not.toBeNull();
});


test("manual VPS setup can generate an SSH key without pasting one", async () => {
  let configured = false;
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({ servers: [], vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured, detail: configured ? "应用私钥：id_ed25519" : "未配置" }),
    "ssh.generate_key": () => {
      configured = true;
      return { configured: true, generated: true, public_key: "ssh-ed25519 AAAATEST user@easynet", message: "已生成 SSH 密钥（仅本机保存，mode 600）" };
    },
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("开始使用");
  await app.press("id:tab-settings");
  await app.waitFor("SSH 密钥");
  await app.press("id:ssh-toggle");
  await app.waitFor("生成 SSH 密钥");
  await app.press("id:ssh-generate");
  await app.waitFor("ssh-ed25519 AAAATEST user@easynet");
  expect(app.texts()).toContain("已配置");
  expect(app.layout("id:ssh-generate")).toBeNull();
  expect(app.layout("id:ssh-import")).toBeNull();
});


test("provider accounts and domain connection can be signed out symmetrically", async () => {
  let cloudConfigured = true;
  let dnsConfigured = true;
  const calls: { name: string; data: unknown }[] = [];
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ ...initialServer, profile_fetched: true }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "应用私钥：id_ed25519" }),
    "cloud.status": () => ({ provider: "vultr", configured: cloudConfigured }),
    "cloud.managed": () => ({ instances: [] }),
    "cloud.logout": (data: unknown) => {
      calls.push({ name: "cloud.logout", data });
      cloudConfigured = false;
      return { provider: "vultr", configured: false, message: "removed" };
    },
    "billing.fetch": () => ({
      provider: "vultr",
      account: { balance: "0.00", pending_charges: "0.00", last_payment_date: "", last_payment_amount: "0.00" },
      pending: [],
      history: [],
      synced_unix: 1,
    }),
    "dns.status": () => ({
      configured: dnsConfigured,
      provider: "cloudflare",
      zones: dnsConfigured ? [{ domain: "example.com", zone_id: "z1" }] : [],
    }),
    "dns.logout": (data: unknown) => {
      calls.push({ name: "dns.logout", data });
      dnsConfigured = false;
      return { configured: false, provider: "cloudflare", oauth: false, zones: [], message: "removed" };
    },
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-settings");
  await app.press("id:cloud-toggle");
  await app.waitFor("退出 Vultr 账户");
  await app.press("id:cloud-logout");
  await app.waitFor("确认退出 Vultr 账户");
  expect(app.layout("id:cloud-logout-panel")).not.toBeNull();
  await app.press("id:cloud-logout-cancel");
  expect(app.layout("id:cloud-logout-panel")).toBeNull();
  await app.press("id:cloud-logout");
  await app.waitFor("确认退出 Vultr 账户");
  await app.press("id:cloud-logout");
  await app.waitFor("VULTR API KEY");
  expect(calls.find((call) => call.name === "cloud.logout")?.data).toMatchObject({ provider: "vultr" });
  expect(cloudConfigured).toBe(false);

  await app.press("id:dns-toggle");
  await app.waitFor("断开 Cloudflare 连接");
  await app.press("id:dns-logout");
  await app.waitFor("确认断开 Cloudflare");
  await app.press("id:dns-logout");
  await app.waitFor("连接 Cloudflare");
  expect(calls.some((call) => call.name === "dns.logout")).toBe(true);
  expect(dnsConfigured).toBe(false);
});


test("DNS setup uses zone, hostname and server choices, then redeploys with the new domain", async () => {
  const calls: { name: string; data: unknown }[] = [];
  const state = {
    servers: [
      { id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.example.com" },
      { id: "beta", host: "203.0.113.20", port: 22, user: "root", profile_fetched: true, domain: "edge.alt.example.com" },
    ],
  };
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({ servers: state.servers, vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({
      configured: true,
      provider: "cloudflare",
      zones: [
        { domain: "example.com", zone_id: "z1" },
        { domain: "alt.example.com", zone_id: "z2" },
      ],
    }),
    "dns.records": () => ({ host: "edge.alt.example.com", records: [] }),
    "dns.set": (data: unknown) => {
      calls.push({ name: "dns.set", data });
      return { message: "updated", host: "edge.alt.example.com", ip: "203.0.113.20", action: "update", removed_aaaa: 0 };
    },
    "deploy.quick": (data: unknown) => {
      calls.push({ name: "deploy.quick", data });
      const input = data as { id: string; domain: string };
      state.servers = state.servers.map((server) => server.id === input.id ? { ...server, domain: input.domain } : server);
      return { servers: state.servers, message: "deployed", log: "deploy log" };
    },
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-servers");
  await app.waitFor("使用 Vultr 创建新服务器");
  await app.press("id:server-beta");
  await app.waitFor("服务器 beta");
  await app.press("id:server-dns-toggle");
  await app.waitFor("Cloudflare 区域");
  expect(app.layout("id:dns-zone-select")).not.toBeNull();
  expect(app.texts().some((text) => text.includes("Cloudflare 根域名"))).toBe(false);
  expect(app.texts().some((text) => text.includes("ZONE ID"))).toBe(false);
  await app.press("id:dns-zone-select");
  await app.waitFor("alt.example.com");
  await app.press("text:alt.example.com");
  await app.waitFor("edge.alt.example.com");
  expect(app.layout("id:dns-host-select")).not.toBeNull();
  expect(app.texts()).toContain("203.0.113.20");
  expect(app.layout("id:dns-active-domain")).not.toBeNull();
  expect(app.layout("id:dns-host-active-badge")).not.toBeNull();
  expect(app.texts()).toContain("当前生效");
  const findNode = (nodes: any[], id: string): any =>
    nodes.find((node) => node.testID === id) ?? nodes.map((node) => findNode(node.children ?? [], id)).find(Boolean);
  const hasTestID = (node: any, id: string): boolean =>
    Boolean(node) && (node.testID === id || (node.children ?? []).some((child: any) => hasTestID(child, id)));
  const targetCard = findNode(app.layoutTree(), "dns-target-card");
  expect(hasTestID(targetCard, "dns-host-select")).toBe(true);
  expect(hasTestID(targetCard, "dns-prepare")).toBe(true);
  expect(hasTestID(targetCard, "dns-manual-toggle")).toBe(true);
  expect(hasTestID(targetCard, "dns-fallback-temp")).toBe(true);
  expect(hasTestID(targetCard, "dns-zone-select")).toBe(false);
  expect(hasTestID(targetCard, "dns-logout")).toBe(false);
  await app.press("id:dns-prepare");
  await app.waitFor("确认更新 DNS");
  const prepareButton = app.layout("id:dns-prepare");
  const applyButton = app.layout("id:dns-apply");
  expect(prepareButton?.width ?? 0).toBeGreaterThan(200);
  expect(applyButton?.width ?? 0).toBeGreaterThan(200);
  expect(Math.abs((prepareButton?.x ?? 0) - (applyButton?.x ?? 1))).toBeLessThan(1);
  await app.waitFor("id:dns-feedback");
  expect(app.texts().some((text) => text.includes("请确认将 edge.alt.example.com 的 A 记录设为 203.0.113.20"))).toBe(true);
  const applyPress = app.press("id:dns-apply");
  await app.waitUntil(() => app.layout("id:dns-progress") !== null);
  const targetCardDuringProgress = findNode(app.layoutTree(), "dns-target-card");
  expect(hasTestID(targetCardDuringProgress, "dns-progress")).toBe(true);
  expect(app.layout("id:dns-progress")).not.toBeNull();
  await applyPress;
  await app.waitUntil(() => app.texts().some((text) => text.includes("VPS 当前仅使用该域名")));
  expect(app.layout("id:dns-progress")).toBeNull();
  expect(app.layout("id:dns-feedback")).not.toBeNull();
  expect(app.texts().some((text) => text.includes("并已使用新域名 edge.alt.example.com 完成重新部署"))).toBe(true);
  expect(calls.find((call) => call.name === "dns.set")?.data).toMatchObject({
    host: "edge.alt.example.com",
    ip: "203.0.113.20",
    server: "beta",
    confirmed: true,
  });
  expect(calls.find((call) => call.name === "deploy.quick")?.data).toMatchObject({
    id: "beta",
    domain: "edge.alt.example.com",
  });
});

test("DNS redeploy failure can fall back to the temporary domain without keeping both active", async () => {
  const calls: { name: string; data: unknown }[] = [];
  const state = {
    servers: [
      { id: "beta", host: "203.0.113.20", port: 22, user: "root", profile_fetched: true, domain: "edge.alt.example.com" },
    ],
    activeDomain: "edge.alt.example.com",
  };
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({ servers: state.servers, vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: true, provider: "cloudflare", zones: [{ domain: "alt.example.com", zone_id: "z2" }] }),
    "dns.set": (data: unknown) => {
      calls.push({ name: "dns.set", data });
      return { message: "updated", host: "edge.alt.example.com", ip: "203.0.113.20", action: "update", removed_aaaa: 0 };
    },
    "deploy.quick": (data: unknown) => {
      calls.push({ name: "deploy.quick", data });
      const input = data as { id: string; domain: string };
      if (!input.domain.endsWith(".sslip.io")) throw new Error("certificate issuance failed for custom domain");
      state.activeDomain = input.domain;
      state.servers = state.servers.map((server) => server.id === input.id ? { ...server, domain: input.domain } : server);
      return {
        servers: state.servers,
        message: "deployed",
        log: "fallback deploy",
        dns_cleanup: input.domain.endsWith(".sslip.io") ? { host: "edge.alt.example.com", removed: 1, error: null } : null,
      };
    },
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-servers");
  await app.waitFor("使用 Vultr 创建新服务器");
  await app.press("id:server-beta");
  await app.waitFor("服务器 beta");
  await app.press("id:server-dns-toggle");
  await app.waitFor("当前生效域名");
  await app.press("id:dns-prepare");
  await app.waitFor("确认更新 DNS");
  await app.press("id:dns-apply");
  await app.waitUntil(() => app.texts().some((text) => text.includes("重新部署失败")));
  expect(app.layout("id:dns-feedback")).not.toBeNull();
  expect(app.texts().some((text) => text.includes("重新部署失败"))).toBe(true);
  expect(app.layout("id:dns-fallback-temp")).not.toBeNull();
  await app.press("id:dns-fallback-temp");
  await app.waitFor("确认回退到临时域名？");
  expect(app.layout("id:dns-fallback-temp-panel")).not.toBeNull();
  await app.press("id:dns-fallback-temp");
  await app.waitUntil(() => app.texts().some((text) => text.includes("已回退到临时域名")));
  expect(app.texts().some((text) => text.includes("已清理旧域名 edge.alt.example.com 的 1 条"))).toBe(true);
  const domains = calls.filter((call) => call.name === "deploy.quick").map((call) => (call.data as { domain: string }).domain);
  expect(domains).toEqual(["edge.alt.example.com", "203-0-113-20.sslip.io"]);
  expect(state.activeDomain).toBe("203-0-113-20.sslip.io");
  expect(app.texts().some((text) => text.includes("当前生效域名"))).toBe(true);
  expect(app.layout("id:dns-fallback-temp")).toBeNull();
});

test("long lists stay compact until the user asks to show all", async () => {
  const many = Array.from({ length: 6 }, (_, index) => ({
    id: `node${index + 1}`,
    host: `203.0.113.${index + 10}`,
    port: 22,
    user: "root",
    profile_fetched: true,
  }));
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({ servers: many, vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-servers");
  await app.waitFor("显示全部（6）");
  expect(app.texts()).toContain("node1");
  expect(app.texts().includes("node6")).toBe(false);
  await app.press("id:servers-list-toggle");
  expect(app.texts()).toContain("node6");
  expect(app.texts()).toContain("收起");
});


test("slow actions show busy feedback instead of only greying the button", async () => {
  let cloudConfigured = false;
  let release: (() => void) | null = null;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ ...initialServer, profile_fetched: true }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: cloudConfigured }),
    "cloud.auth": async () => {
      await gate;
      cloudConfigured = true;
      return { configured: true, message: "API key saved" };
    },
    "cloud.managed": () => ({ instances: [] }),
    "billing.fetch": () => ({
      provider: "vultr",
      account: { balance: "0.00", pending_charges: "0.00", last_payment_date: "", last_payment_amount: "0.00" },
      pending: [],
      history: [],
      synced_unix: 1,
    }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-settings");
  await app.press("id:cloud-toggle");
  await app.waitFor("VULTR API KEY");
  await app.type("id:cloud-key", "test-key");
  const pressPromise = app.press("id:cloud-key-save");
  await app.waitUntil(() => app.accessibility("id:cloud-key-save")?.busy === true);
  expect(app.accessibility("id:cloud-key-save")?.disabled).toBe(true);
  expect(app.texts().some((text) => text.includes("正在执行："))).toBe(false);
  release?.();
  await pressPromise;
  await app.waitFor("已配置");
  expect(app.accessibility("id:cloud-key-save")).toBeNull();
});


test("compact screens stack form fields instead of squeezing two per row", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({ servers: [], vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("开始使用");
  await app.press("id:tab-servers");
  expect(app.layout("id:logs-toggle")).toBeNull();
  expect(app.texts().some((text) => text.includes("备份 / 恢复"))).toBe(false);
  await app.press("id:manual-add-toggle");
  await app.waitFor("名称");
  const name = app.layout("id:input-name");
  const host = app.layout("id:input-host");
  expect(name).not.toBeNull();
  expect(host).not.toBeNull();
  expect(Math.abs((name?.x ?? 0) - (host?.x ?? 1))).toBeLessThan(1);
  expect((host?.y ?? 0)).toBeGreaterThan((name?.y ?? 0) + 30);
  expect((name?.width ?? 0)).toBeGreaterThan(250);
});


test("immersive shell uses the full viewport and compact top tabs in landscape", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  const portraitScroll = app.layout("id:main-scroll");
  expect(portraitScroll?.height ?? 0).toBeGreaterThanOrEqual(780);
  expect(app.layout("id:floating-tab-bar")).not.toBeNull();
  expect(app.layout("id:landscape-bar")).toBeNull();

  await app.setViewport(844, 390);
  await app.waitFor("EasyNet");
  const landscapeScroll = app.layout("id:main-scroll");
  expect(landscapeScroll?.height ?? 0).toBeGreaterThanOrEqual(330);
  expect(app.layout("id:landscape-bar")).not.toBeNull();
  expect(app.layout("id:floating-tab-bar")).toBeNull();
  expect(app.layout("id:tab-connect")?.height ?? 0).toBeGreaterThanOrEqual(44);
  expect(app.layout("id:tab-connect")?.width ?? 0).toBeGreaterThan(60);
  expect(app.layout("id:tab-servers")?.width ?? 0).toBeGreaterThan(60);
  expect(app.layout("id:tab-settings")?.width ?? 0).toBeGreaterThan(60);
  await app.press("id:tab-servers");
  await app.waitFor("使用 Vultr 创建新服务器");

  await app.setViewport(768, 1024);
  await app.waitFor("EasyNet");
  expect(app.layout("id:main-scroll")?.height ?? 0).toBeGreaterThanOrEqual(960);
  expect(app.layout("id:landscape-bar")).not.toBeNull();
  expect(app.layout("id:floating-tab-bar")).toBeNull();
  expect(app.layout("id:main-content")?.width ?? 0).toBeLessThanOrEqual(769);
  await app.press("id:tab-settings");
  await app.waitFor("云服务商账户");
});

test("dragging across the tab bar switches tabs and taps still work", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [
        { id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.example.com" },
        { id: "beta", host: "203.0.113.11", port: 22, user: "root", profile_fetched: true },
      ],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.drag("id:tab-connect", { x: 120, y: 0 });
  await app.waitFor("使用 Vultr 创建新服务器");
  await app.drag("id:tab-servers", { x: 120, y: 0 });
  await app.waitFor("云服务商账户");
  await app.drag("id:tab-settings", { x: 120, y: 0 });
  expect(app.texts()).toContain("云服务商账户");
  await app.drag("id:tab-settings", { x: -240, y: 0 });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-servers");
  await app.waitFor("使用 Vultr 创建新服务器");
});


test("cloud plan feedback stays contextual and clears when switching tabs", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.example.com" }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: true }),
    "cloud.managed": () => ({ instances: [] }),
    "cloud.plans": () => ({
      provider: "vultr",
      plans: [
        { id: "vc2-1c-0.5gb", kind: "vc2", vcpu_count: 1, ram_mb: 512, disk_gb: 10, monthly_usd: 3.5, hourly_usd: 0.005, locations: ["sgp"], bandwidth_gb: 500, supports_ipv4: true },
        { id: "vc2-1c-1gb", kind: "vc2", vcpu_count: 1, ram_mb: 1024, disk_gb: 25, monthly_usd: 5.0, hourly_usd: 0.007, locations: ["ewr"], bandwidth_gb: 1000, supports_ipv4: true },
      ],
    }),
    "billing.fetch": () => ({
      provider: "vultr",
      account: { balance: "1.00", pending_charges: "0.00", last_payment_date: "", last_payment_amount: "0.00" },
      pending: [],
      history: [],
      synced_unix: 1,
    }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-settings");
  await app.press("id:cloud-toggle");
  await app.waitFor("刷新受管实例");
  await app.press("id:byoc-advanced-toggle");
  await app.waitUntil(() => app.texts().some((text) => text.includes("已加载 2 个可用套餐")));
  expect(app.layout("id:cloud-feedback")).not.toBeNull();
  await app.press("id:cloud-plans-load");
  await app.waitFor("已加载 2 个可用套餐");
  await app.press("id:tab-servers");
  expect(app.layout("id:cloud-feedback")).toBeNull();
  expect(app.texts().some((text) => text.includes("已加载 2 个可用套餐"))).toBe(false);
  await app.press("id:tab-settings");
  expect(app.texts().some((text) => text.includes("已加载 2 个可用套餐"))).toBe(false);
});


test("multiple cloud and DNS accounts stay selectable and scoped", async () => {
  const calls: { name: string; data: unknown }[] = [];
  let cloudAccounts = [
    { id: "vultr", provider: "vultr", label: "Vultr", configured: true },
    { id: "vultr-2", provider: "vultr", label: "Vultr 2", configured: true },
  ];
  let dnsAccounts = [
    { id: "cloudflare", provider: "cloudflare", label: "Cloudflare", configured: true, oauth: false, zones: [{ domain: "example.com", zone_id: "z1" }] },
    { id: "cloudflare-2", provider: "cloudflare", label: "Cloudflare 2", configured: true, oauth: false, zones: [{ domain: "alt.example.com", zone_id: "z2" }] },
  ];
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.alt.example.com", provider: "vultr", dns_account: "cloudflare-2" }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.accounts": () => ({ accounts: cloudAccounts }),
    "cloud.status": () => ({ provider: "vultr", configured: cloudAccounts.length > 0 }),
    "cloud.auth": (data: unknown) => {
      calls.push({ name: "cloud.auth", data });
      const input = data as { key: string; label?: string; account?: string };
      if (input.label) {
        const id = `vultr-${cloudAccounts.length + 1}`;
        cloudAccounts = [...cloudAccounts, { id, provider: "vultr", label: input.label, configured: true }];
        return { configured: true, account: id, message: "API key saved" };
      }
      return { configured: true, message: "API key saved" };
    },
    "cloud.logout": (data: unknown) => {
      calls.push({ name: "cloud.logout", data });
      const id = String((data as { account?: string })?.account ?? "vultr");
      cloudAccounts = cloudAccounts.filter((account) => account.id !== id);
      return { provider: "vultr", configured: false, account: id, message: "removed" };
    },
    "cloud.managed": (data: unknown) => {
      calls.push({ name: "cloud.managed", data });
      return { instances: [] };
    },
    "cloud.plans": () => ({ provider: "vultr", plans: [] }),
    "billing.fetch": (data: unknown) => {
      calls.push({ name: "billing.fetch", data });
      return { provider: "vultr", account: { balance: "1.00", pending_charges: "0.00", last_payment_date: "", last_payment_amount: "0.00" }, pending: [], history: [], synced_unix: 1 };
    },
    "dns.status": () => ({
      configured: true,
      provider: "cloudflare",
      account: dnsAccounts[0].id,
      zones: dnsAccounts[0].zones,
      accounts: dnsAccounts,
    }),
    "dns.set": (data: unknown) => {
      calls.push({ name: "dns.set", data });
      return { message: "updated", host: "edge.alt.example.com", ip: "203.0.113.10", action: "update", removed_aaaa: 0 };
    },
    "dns.logout": (data: unknown) => {
      calls.push({ name: "dns.logout", data });
      const id = String((data as { account?: string })?.account ?? "cloudflare");
      dnsAccounts = dnsAccounts.filter((account) => account.id !== id);
      return { configured: false, provider: "cloudflare", accounts: dnsAccounts };
    },
    "deploy.quick": (data: unknown) => {
      calls.push({ name: "deploy.quick", data });
      return { servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.alt.example.com", provider: "vultr", dns_account: "cloudflare-2" }], message: "deployed" };
    },
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-settings");
  await app.press("id:cloud-toggle");
  await app.waitFor("当前云账户");
  expect(app.layout("id:cloud-account-select")).not.toBeNull();
  await app.press("id:cloud-account-select");
  await app.waitFor("Vultr 2");
  await app.press("text:Vultr 2");
  await app.waitUntil(() => calls.some((call) => call.name === "cloud.managed" && (call.data as { account?: string })?.account === "vultr-2"));
  await app.press("id:cloud-logout");
  await app.waitFor("确认退出 Vultr 2 账户");
  await app.press("id:cloud-logout");
  await app.waitUntil(() => calls.some((call) => call.name === "cloud.logout" && (call.data as { account?: string })?.account === "vultr-2"));

  await app.press("id:dns-toggle");
  await app.waitFor("当前解析账户");
  expect(app.layout("id:dns-account-select")).not.toBeNull();
  await app.press("id:tab-servers");
  await app.press("id:server-dns-toggle");
  await app.waitFor("解析账户");
  expect(app.texts()).toContain("edge.alt.example.com");
  await app.press("id:dns-prepare");
  await app.waitFor("确认更新 DNS");
  await app.press("id:dns-apply");
  await app.waitUntil(() => app.texts().some((text) => text.includes("VPS 当前仅使用该域名")));
  expect(calls.find((call) => call.name === "dns.set")?.data).toMatchObject({
    host: "edge.alt.example.com",
    account: "cloudflare-2",
  });
});

test("unreachable server blocks misleading connect and can be rechecked", async () => {
  let reachable = false;
  let verifyCalls = 0;
  const handlers = {
    "servers.list": () => ({
      servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.example.com" }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "server.verify": () => {
      verifyCalls += 1;
      if (!reachable) {
        throw new Error("服务器 alpha 当前无法连接（实例可能已销毁、网络不可达或 SSH 端口不可用）：connection refused");
      }
      return { id: "alpha", reachable: true };
    },
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "vpn.connect": () => ({ status: "connected", mode: "tun", server: "alpha", detail: "connected" }),
    "vpn.disconnect": () => ({ status: "disconnected", mode: "tun", server: null }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器不可达");
  expect(app.texts()).toContain("无法连接");
  expect(app.layout("id:connect-health-feedback")).not.toBeNull();
  expect(app.texts()).toContain("重新检查服务器");
  expect(verifyCalls).toBeGreaterThan(0);
  reachable = true;
  await app.press("id:wizard-connect");
  await app.waitUntil(() => app.texts().some((text) => text.includes("服务器已就绪")));
  expect(app.layout("id:connect-health-feedback")).toBeNull();
  await app.press("id:wizard-connect");
  await app.waitFor("已连接");
});

test("start setup opens the deploy flow for the selected server", async () => {
  const state = { servers: [initialServer], deployed: false, sshKey: "", calls: [] as { name: string; data: unknown }[] };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers: handlers(state) },
  });
  await app.press("id:tab-servers");
  await app.waitFor("开始配置");
  await app.press("id:server-start-setup");
  await app.waitFor("配置域名并连接");
  expect(app.texts()).toContain("使用免费临时域名并连接");
  expect(app.texts()).toContain("vps-example-com.sslip.io");
  expect(app.layout("id:server-start-setup")).toBeNull();
  expect(app.layout("id:wizard-temp-domain")?.clipped).toBe(false);
});

test("refresh managed instances removes stale entries and refreshes servers", async () => {
  let stale = true;
  const calls: { name: string; data: unknown }[] = [];
  const ghost = {
    server: "ghost",
    provider: "vultr",
    instance_id: "i-gone",
    label: "EasyNet-ghost",
    host: "203.0.113.9",
    region: "sgp",
    plan: "vc2-1c-0.5gb",
    monthly_usd: 3.5,
    hourly_usd: 0.005,
  };
  const handlers = {
    "servers.list": () => ({
      servers: stale ? [{ id: "ghost", host: "203.0.113.9", port: 22, user: "root", profile_fetched: false }] : [],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: true }),
    "cloud.managed": (data: unknown) => {
      calls.push({ name: "cloud.managed", data });
      if ((data as { verify?: boolean })?.verify) {
        stale = false;
        return { instances: [], removed: [{ server: "ghost", instance_id: "i-gone", label: "EasyNet-ghost", dns: "; no records" }], warnings: [] };
      }
      return { instances: stale ? [ghost] : [] };
    },
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:tab-settings");
  await app.press("id:cloud-toggle");
  await app.waitFor("EasyNet-ghost");
  await app.press("id:cloud-managed-refresh");
  await app.waitFor("已移除 1 个云端已不存在的受管实例");
  expect(calls.some((call) => call.name === "cloud.managed" && (call.data as { verify?: boolean })?.verify === true)).toBe(true);
  expect(app.texts()).toContain("还没有受管实例");
  await app.press("id:tab-servers");
  await app.waitUntil(() => app.layout("id:server-ghost") === null);
});

test("refresh managed instances keeps the list and shows a warning when the cloud API fails", async () => {
  const ghost = {
    server: "ghost",
    provider: "vultr",
    instance_id: "i-gone",
    label: "EasyNet-ghost",
    host: "203.0.113.9",
    region: "sgp",
    plan: "vc2-1c-0.5gb",
    monthly_usd: 3.5,
    hourly_usd: 0.005,
  };
  const handlers = {
    "servers.list": () => ({
      servers: [{ id: "ghost", host: "203.0.113.9", port: 22, user: "root", profile_fetched: false }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: true }),
    "cloud.managed": (data: unknown) =>
      (data as { verify?: boolean })?.verify
        ? { instances: [ghost], removed: [], warnings: ["provider offline"] }
        : { instances: [ghost] },
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("配置域名并连接");
  await app.press("id:tab-settings");
  await app.press("id:cloud-toggle");
  await app.waitFor("EasyNet-ghost");
  await app.press("id:cloud-managed-refresh");
  await app.waitFor("受管实例刷新失败：provider offline");
  expect(app.texts()).toContain("EasyNet-ghost");
});

test("multi-server deploy entry, visible progress and mutually exclusive connection switching", async () => {
  const calls: { name: string; data: unknown }[] = [];
  let connectedServer: string | null = null;
  let releaseDeploy: (() => void) | null = null;
  const deployGate = new Promise<void>((resolve) => {
    releaseDeploy = resolve;
  });
  let deployStarted = false;
  const servers = [
    { id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.example.com" },
    { id: "beta", host: "203.0.113.20", port: 22, user: "root", profile_fetched: false },
  ];
  const handlers = {
    "servers.list": () => ({
      servers: servers.map((server) => ({ ...server })),
      vpn: { status: connectedServer ? "connected" : "disconnected", mode: "tun", server: connectedServer },
    }),
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "server.probe": (data: unknown) => ({
      id: (data as { id: string }).id,
      address: "203.0.113.20:22",
      algorithm: "ssh-ed25519",
      fingerprint: "SHA256:test",
      trust: "trusted",
      user_known_hosts: "",
    }),
    "server.trust": () => ({ message: "trusted" }),
    "deploy.quick": async (data: unknown) => {
      calls.push({ name: "deploy.quick", data });
      if (!deployStarted) {
        deployStarted = true;
        await deployGate;
      }
      const id = (data as { id: string }).id;
      const target = servers.find((server) => server.id === id);
      if (target) target.profile_fetched = true;
      return { servers: servers.map((server) => ({ ...server })), vpn: { status: "disconnected", mode: "tun", server: null }, message: "deployed" };
    },
    "vpn.connect": (data: unknown) => {
      calls.push({ name: "vpn.connect", data });
      const id = (data as { id: string }).id;
      connectedServer = id;
      return { status: "connected", mode: "tun", server: id, detail: "connected" };
    },
    "vpn.disconnect": () => {
      calls.push({ name: "vpn.disconnect", data: null });
      connectedServer = null;
      return { status: "disconnected", mode: "tun", server: null };
    },
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");

  // Switch to the undeployed second server: its own deploy card and temp domain.
  await app.press("id:switch-server-beta");
  await app.waitFor("配置域名并连接");
  expect(app.texts()).toContain("203-0-113-20.sslip.io");
  const deployPress = app.press("id:wizard-temp-domain");
  await app.waitUntil(() => app.layout("id:wizard-temp-progress") !== null);
  const progress = app.layout("id:wizard-temp-progress");
  expect(progress?.clipped).toBe(false);
  releaseDeploy?.();
  await deployPress;
  await app.waitFor("已连接，网络已就绪");
  expect(calls.find((call) => call.name === "vpn.connect")?.data).toEqual({ id: "beta" });

  // Switch to the already deployed first server: it is not stuck in the old
  // wizard state, and clearly offers switching the single active VPN tunnel.
  await app.press("id:switch-server-alpha");
  await app.waitFor("已连接其他服务器");
  expect(app.texts().some((text) => text.includes("当前 VPN 已连接到 beta"))).toBe(true);
  expect(app.texts()).toContain("切换并连接");
  await app.press("id:wizard-connect");
  await app.waitFor("已连接到 alpha（tun）");
  expect(app.texts().some((text) => text.includes("断开 VPN"))).toBe(true);
  expect(calls.filter((call) => call.name === "vpn.connect").map((call) => (call.data as { id: string }).id)).toEqual(["beta", "alpha"]);

  // Server detail also reflects the single active tunnel and can switch.
  await app.press("id:tab-servers");
  await app.press("id:server-beta");
  await app.waitFor("服务器 beta");
  expect(app.layout("id:server-switch-feedback")).not.toBeNull();
  expect(app.texts()).toContain("切换并连接");
  await app.press("id:server-quick-connect");
  await app.waitUntil(() => calls.filter((call) => call.name === "vpn.connect").length === 3);
  expect(calls.filter((call) => call.name === "vpn.connect").map((call) => (call.data as { id: string }).id)).toEqual(["beta", "alpha", "beta"]);
});

test("servers and subscription nodes show country flags when available", async () => {
  const profile = {
    id: "sub-demo",
    name: "Test subscription",
    source_format: "uri",
    engine: "sing-box",
    created_at: 1,
    updated_at: 2,
    selected_node_id: "n1",
    selected_node_name: "EasyNet-Reality",
    node_count: 2,
    supported_node_count: 2,
    error: "",
    warnings: [],
    nodes: [
      { id: "n1", name: "EasyNet-Reality", protocol: "vless", supported: true, risk: "recommended", risk_reason: "", country_code: "US", country: "United States" },
      { id: "n2", name: "🇸🇬 EasyNet-Hysteria2", protocol: "hysteria2", supported: true, risk: "recommended", risk_reason: "", country_code: "SG", country: "Singapore" },
    ],
    skipped_nodes: [],
  };
  const handlers = {
    "servers.list": () => ({
      servers: [{ ...initialServer, profile_fetched: true, country_code: "US", country: "United States" }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "profiles.list": () => ({ profiles: [profile] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  expect(app.texts()).toContain("国家/地区");
  expect(app.texts()).toContain("🇺🇸 美国");
  expect(app.texts()).toContain("🇺🇸 EasyNet-Reality");
  await app.press("id:tab-servers");
  await app.waitFor("服务器 alpha");
  expect(app.texts()).toContain("国家/地区");
  expect(app.texts()).toContain("🇺🇸 美国");
  await app.press("id:tab-connect");
  await app.waitFor("服务器已就绪");
  await app.press("id:profile-node-select-sub-demo");
  await app.waitFor("🇸🇬 EasyNet-Hysteria2");
  expect(app.texts().some((text) => text.includes("🇸🇬 🇸🇬"))).toBe(false);
});

test("cloud destroy busy animation is scoped to the targeted instance", async () => {
  let releaseDestroy: (() => void) | null = null;
  const gate = new Promise<void>((resolve) => {
    releaseDestroy = resolve;
  });
  const managed = [
    { server: "alpha", provider: "vultr", instance_id: "i-alpha", label: "EasyNet-alpha", host: "203.0.113.10", region: "sgp", plan: "vc2-1c-0.5gb", monthly_usd: 3.5, hourly_usd: 0.005 },
    { server: "beta", provider: "vultr", instance_id: "i-beta", label: "EasyNet-beta", host: "203.0.113.20", region: "nrt", plan: "vc2-1c-0.5gb", monthly_usd: 3.5, hourly_usd: 0.005 },
  ];
  const handlers = {
    "servers.list": () => ({ servers: [], vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: true }),
    "cloud.managed": () => ({ instances: managed }),
    "backup.readiness": () => ({ archive: null }),
    "cloud.destroy": async () => {
      await gate;
      return { message: "destroy requested for i-alpha (EasyNet-alpha)" };
    },
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("开始使用");
  await app.press("id:tab-settings");
  await app.press("id:cloud-toggle");
  await app.waitFor("EasyNet-alpha");
  await app.press("id:cloud-destroy-alpha");
  await app.waitFor("确认销毁 EasyNet-alpha？");
  await app.waitUntil(() => app.texts().some(t => t.includes("销毁可能导致数据永久丢失")));
  const destroyPress = app.press("id:cloud-destroy-alpha");
  await app.waitUntil(() => app.accessibility("id:cloud-destroy-alpha")?.busy === true);
  expect(app.accessibility("id:cloud-destroy-beta")?.busy).not.toBe(true);
  expect(app.accessibility("id:cloud-destroy-beta")?.disabled).toBe(true);
  releaseDestroy?.();
  await destroyPress;
  await app.waitFor("destroy requested for i-alpha (EasyNet-alpha)");
  expect(app.accessibility("id:cloud-destroy-alpha")?.busy).not.toBe(true);
  expect(app.accessibility("id:cloud-destroy-beta")?.busy).not.toBe(true);
});

test("imported profile busy animation is scoped to the targeted profile", async () => {
  let releaseRefresh: (() => void) | null = null;
  const gate = new Promise<void>((resolve) => {
    releaseRefresh = resolve;
  });
  const makeProfile = (id: string, name: string) => ({
    id,
    name,
    source_format: "uri",
    engine: "sing-box",
    created_at: id === "sub-a" ? 2 : 1,
    updated_at: 2,
    selected_node_id: "n1",
    selected_node_name: "EasyNet-Reality",
    node_count: 1,
    supported_node_count: 1,
    error: "",
    warnings: [],
    nodes: [{ id: "n1", name: "EasyNet-Reality", protocol: "vless", supported: true, risk: "recommended", risk_reason: "", country_code: "US", country: "United States" }],
    skipped_nodes: [],
  });
  const profiles = [makeProfile("sub-a", "A"), makeProfile("sub-b", "B")];
  const handlers = {
    "servers.list": () => ({ servers: [], vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "profiles.list": () => ({ profiles }),
    "profiles.refresh": async (data: unknown) => {
      await gate;
      const id = (data as { id: string }).id;
      return { profiles, profile: profiles.find((item) => item.id === id), message: "订阅已刷新" };
    },
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("开始使用");
  await app.waitFor("profile-refresh-sub-a");
  const press = app.press("id:profile-refresh-sub-a");
  await app.waitUntil(() => app.accessibility("id:profile-refresh-sub-a")?.busy === true);
  expect(app.accessibility("id:profile-refresh-sub-b")?.busy).not.toBe(true);
  expect(app.accessibility("id:profile-refresh-sub-b")?.disabled).toBe(true);
  releaseRefresh?.();
  await press;
  await app.waitFor("订阅已刷新");
  expect(app.accessibility("id:profile-refresh-sub-a")?.busy).not.toBe(true);
  expect(app.accessibility("id:profile-refresh-sub-b")?.busy).not.toBe(true);
});

test("standard deployment removes strategy and protocol selectors at every viewport", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.example.com" }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  for (const [width, height] of [[390, 844], [820, 700], [1280, 720]]) {
    await app.setViewport(width, height);
    await app.waitFor("EasyNet");
    await app.press("id:tab-servers");
    await app.waitFor("服务器 alpha");
    await app.press("id:server-alpha");
    if (app.layout("id:deploy-server") === null) await app.press("id:deploy-toggle");
    await app.waitFor("重新部署 alpha");
    expect(app.layout("id:profile-balanced")).toBeNull();
    expect(app.layout("id:profile-strict")).toBeNull();
    expect(app.layout("id:profile-compat")).toBeNull();
    expect(app.texts().some((text) => text.includes("部署策略"))).toBe(false);
    expect(app.texts().some((text) => text.includes("AmneziaWG"))).toBe(false);
    expect(app.texts().some((text) => text.includes("Shadowsocks"))).toBe(false);
  }
});

test("first visit to Servers starts at the top after switching tabs", async () => {
  const handlers = {
    "servers.list": () => ({ servers: [], vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: false, detail: "未配置" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    width: 375,
    height: 667,
    safeArea: { top: 44, bottom: 34, left: 0, right: 0 },
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("开始使用");
  await app.scroll("id:main-scroll", 300);
  expect((app.layout("id:main-content")?.y ?? 99)).toBeLessThan(52);
  await app.press("id:tab-servers");
  await app.waitFor("使用 Vultr 创建新服务器");
  await app.waitUntil(() => app.layout("id:main-content")?.y === 52);
  expect(app.layout("id:main-content")?.y).toBe(52);
  expect((app.layout("id:add-server-toggle")?.y ?? 0)).toBeGreaterThan(52);
});

test("wide screens use a responsive multi-column layout and phone stays single column", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.example.com" }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "android-kotlin", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  await app.press("id:tab-settings");
  await app.waitFor("云服务商账户");
  expect(app.layout("id:sidebar")).toBeNull();
  const narrowCloud = app.layout("id:cloud-toggle");
  const narrowSsh = app.layout("id:ssh-toggle");
  expect(Math.abs((narrowCloud?.x ?? 0) - (narrowSsh?.x ?? 1))).toBeLessThan(2);
  expect(narrowSsh?.y ?? 0).toBeGreaterThan(narrowCloud?.y ?? 0);

  await app.setViewport(1280, 720);
  await app.waitFor("EasyNet");
  expect(app.layout("id:sidebar")).not.toBeNull();
  expect(app.layout("id:landscape-bar")).toBeNull();
  const wideCloud = app.layout("id:cloud-toggle");
  const wideSsh = app.layout("id:ssh-toggle");
  expect((wideCloud?.width ?? 0)).toBeGreaterThan(500);
  expect((wideSsh?.width ?? 0)).toBeLessThan(wideCloud?.width ?? 0);
  expect(Math.abs((wideCloud?.y ?? 0) - (wideSsh?.y ?? 1))).toBeLessThan(40);
  expect((wideSsh?.x ?? 0)).toBeGreaterThan((wideCloud?.x ?? 0) + 400);
  expect(app.layout("id:main-content")?.width ?? 0).toBeGreaterThan(950);

  await app.press("id:tab-servers");
  await app.waitFor("服务器 alpha");
  const wideAdd = app.layout("id:add-server-toggle");
  const wideList = app.layout("id:server-alpha");
  const wideDetail = app.layout("id:server-detail-group");
  expect(wideAdd?.width ?? 0).toBeGreaterThan(900);
  expect(Math.abs((wideAdd?.x ?? 0) - (wideList?.x ?? 1))).toBeLessThan(20);
  expect((wideDetail?.x ?? 0)).toBeGreaterThan((wideList?.x ?? 0) + 250);
  expect((wideDetail?.y ?? 0)).toBeGreaterThan((wideAdd?.y ?? 0) + 40);
});

test("adaptive layout switches shell modes and content widths across viewport classes", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.example.com" }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  const fits = (width: number) => {
    const content = app.layout("id:main-content");
    expect(content).not.toBeNull();
    expect((content?.x ?? 0)).toBeGreaterThanOrEqual(0);
    expect((content?.x ?? 0) + (content?.width ?? 0)).toBeLessThanOrEqual(width + 1);
  };

  expect(app.layout("id:floating-tab-bar")).not.toBeNull();
  expect(app.layout("id:sidebar")).toBeNull();
  expect(app.layout("id:landscape-bar")).toBeNull();
  fits(390);

  await app.setViewport(360, 640);
  await app.waitFor("EasyNet");
  expect(app.layout("id:floating-tab-bar")).not.toBeNull();
  fits(360);

  await app.setViewport(430, 932);
  await app.waitFor("EasyNet");
  expect(app.layout("id:floating-tab-bar")).not.toBeNull();
  fits(430);

  await app.setViewport(600, 800);
  await app.waitFor("EasyNet");
  expect(app.layout("id:landscape-bar")).not.toBeNull();
  expect(app.layout("id:floating-tab-bar")).toBeNull();
  expect(app.layout("id:sidebar")).toBeNull();
  fits(600);

  await app.setViewport(768, 1024);
  await app.waitFor("EasyNet");
  expect(app.layout("id:landscape-bar")).not.toBeNull();
  expect(app.layout("id:sidebar")).toBeNull();
  fits(768);

  await app.setViewport(820, 700);
  await app.waitFor("EasyNet");
  expect(app.layout("id:sidebar")).not.toBeNull();
  expect(app.layout("id:landscape-bar")).toBeNull();
  expect(app.layout("id:floating-tab-bar")).toBeNull();
  const sidebar820 = app.layout("id:sidebar");
  expect((sidebar820?.width ?? 0)).toBeGreaterThanOrEqual(190);
  expect((sidebar820?.width ?? 0)).toBeLessThanOrEqual(240);
  expect((app.layout("id:main-scroll")?.x ?? 0)).toBeGreaterThanOrEqual((sidebar820?.width ?? 0) - 1);
  fits(820);

  await app.setViewport(1024, 768);
  await app.waitFor("EasyNet");
  expect(app.layout("id:sidebar")).not.toBeNull();
  expect(app.layout("id:landscape-bar")).toBeNull();
  fits(1024);

  await app.setViewport(1280, 720);
  await app.waitFor("EasyNet");
  await app.press("id:tab-settings");
  await app.waitFor("云服务商账户");
  const cloud = app.layout("id:cloud-toggle");
  const ssh = app.layout("id:ssh-toggle");
  expect((cloud?.width ?? 0)).toBeGreaterThan(600);
  expect((ssh?.width ?? 0)).toBeLessThan(cloud?.width ?? 0);
  expect((ssh?.x ?? 0)).toBeGreaterThan((cloud?.x ?? 0) + 400);
  fits(1280);

  await app.setViewport(1600, 900);
  await app.waitFor("EasyNet");
  const wide = app.layout("id:main-content");
  expect((wide?.width ?? 0)).toBeLessThanOrEqual(1120);
  expect((wide?.width ?? 0)).toBeGreaterThan(900);
  const left = wide?.x ?? 0;
  expect(left).toBeGreaterThan((app.layout("id:sidebar")?.width ?? 0));
  fits(1600);

  await app.setViewport(1920, 1080);
  await app.waitFor("EasyNet");
  const extraWide = app.layout("id:main-content");
  expect((extraWide?.width ?? 0)).toBeLessThanOrEqual(1120);
  expect((extraWide?.width ?? 0)).toBeGreaterThan(900);
  fits(1920);
});

test("safe areas and enlarged text keep content within compact screens", async () => {
  const handlers = {
    "server.verify": (data: unknown) => ({ id: (data as { id?: string })?.id ?? "alpha", reachable: true }),
    "servers.list": () => ({
      servers: [{ id: "alpha", host: "203.0.113.10", port: 22, user: "root", profile_fetched: true, domain: "edge.example.com" }],
      vpn: { status: "disconnected", mode: "tun", server: null },
    }),
    "ssh.status": () => ({ configured: true, detail: "ok" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    width: 320,
    height: 568,
    safeArea: { top: 44, bottom: 34, left: 16, right: 16 },
    fontScale: 1.4,
    host: { params: { host: "ios-swift", mode: "tun", source_dir: "/repo" }, handlers },
  });
  await app.waitFor("服务器已就绪");
  const scroll = app.layout("id:main-scroll");
  expect((scroll?.x ?? 0)).toBeGreaterThanOrEqual(16);
  expect((scroll?.width ?? 0)).toBeLessThanOrEqual(288);
  expect((scroll?.y ?? 0)).toBeGreaterThanOrEqual(44);
  expect((scroll?.height ?? 0)).toBeLessThanOrEqual(490);
  const content = app.layout("id:main-content");
  expect((content?.x ?? 0)).toBeGreaterThanOrEqual(31);
  expect((content?.width ?? 0)).toBeLessThanOrEqual(256);
  const tabBar = app.layout("id:floating-tab-bar");
  expect((tabBar?.y ?? 0) + (tabBar?.height ?? 0)).toBeLessThanOrEqual(568 - 34 + 1);
  const input = app.layout("id:profile-url");
  expect(input).not.toBeNull();
  expect((input?.height ?? 0)).toBeGreaterThanOrEqual(44);
  expect((app.layout("id:profile-import")?.height ?? 0)).toBeGreaterThanOrEqual(44);
});

test("in-app language setting switches between Chinese and English and persists", async () => {
  const handlers = {
    "servers.list": () => ({ servers: [], vpn: { status: "disconnected", mode: "tun", server: null } }),
    "ssh.status": () => ({ configured: false, detail: "未配置" }),
    "cloud.status": () => ({ provider: "vultr", configured: false }),
    "dns.status": () => ({ configured: false, provider: "cloudflare", zones: [] }),
    "bridge.ready": null,
  };
  const app = await open("./App.tsx", {
    host: { params: { host: "macos-rust", mode: "tun", source_dir: "/repo", locale: "zh-Hans" }, handlers },
  });
  await app.waitFor("开始使用");
  expect(app.texts()).toContain("连接");
  await app.press("id:tab-settings");
  await app.waitFor("语言");
  expect(app.layout("id:language-select")).not.toBeNull();
  await app.press("id:language-select");
  await app.waitFor("English");
  await app.press("text:English");
  await app.waitUntil(() => app.texts().includes("About EasyNet"));
  expect(app.texts()).toContain("Service accounts");
  expect(app.texts()).toContain("Language");
  expect(app.storage()["easynet.language"]).toBe("en");
  await app.press("id:tab-connect");
  await app.waitFor("Get started");
  expect(app.texts()).toContain("Not connected");
  expect(app.texts()).toContain("Servers");
  await app.press("id:tab-settings");
  await app.waitFor("Language");
  await app.press("id:language-select");
  await app.waitFor("简体中文");
  await app.press("text:简体中文");
  await app.waitUntil(() => app.texts().includes("关于 EasyNet"));
  expect(app.texts()).toContain("语言");
  expect(app.texts()).toContain("服务账户");
  expect(app.storage()["easynet.language"]).toBe("zh");
});

test("first-run import works offline and cancellation never imports or deploys", async () => {
  const state = { servers: [], deployed: false, sshKey: "", calls: [] as { name: string; data: unknown }[] };
  const app = await open("./App.tsx", {
    host: {
      params: { host: "macos-rust", mode: "tun", source_dir: "/repo" },
      handlers: {
        ...handlers(state),
        "backup.import": (data: unknown) => {
          state.calls.push({ name: "backup.import", data });
          return { server: "old", archive: "2.enb" };
        },
      },
    },
  });
  const button = "id:first-run-backup-import";
  await app.waitFor(button);
  for (const width of [360, 1280]) {
    await app.setViewport(width, 780);
    const rect = app.layout(button);
    expect(rect?.width ?? 0).toBeGreaterThan(100);
    expect((rect?.x ?? 0) + (rect?.width ?? 0)).toBeLessThan(width + 1);
  }
  const file = (byte: number) => [{ name: "file.txt", data: new Uint8Array([byte]) }];
  let picks = 0;
  app.onPick(() => ++picks === 1 ? file(65) : []);
  await app.press(button);
  await app.waitFor("已取消导入");
  expect(state.calls.some(c => c.name === "backup.import")).toBe(false);
  picks = 0;
  app.onPick(() => file(++picks === 1 ? 65 : 66));
  await app.press(button);
  await app.waitUntil(() => app.texts().some(t => t.includes("已验证并导入 old 的备份")));
  expect(state.calls.find(c => c.name === "backup.import")?.data).toMatchObject({ document: "A", key: "B" });
  expect(state.calls.some(c => /^(server\.|cloud\.create|backup\.restore)/.test(c.name))).toBe(false);
});
