import { host, Picker } from "nsh";
import type { VPN, DeviceInfo, ServerTrafficResult, ServersResult, ProbeResult, CheckResult, TextResult, SshStatus, SshResult, CloudPlan, CloudPlansResult, CloudResult, DnsStatus, DnsResult, SubscriptionLink, SubscriptionLinksResult, CustomRule, ImportedProfile, ProfileLatencyResult, ProfilesResult, ProfileExportResult } from "./types";
import * as _env from "./env";
import * as _state from "./state";
const { english, tr, delay, localizeMessage, friendlyError, errorText, nextAccountLabel, dnsCleanupSuffix } = _env;
const { servers, selected, vpn, log, probe, findings, sourcePath, newName, newHost, newPort, newUser, logService, sshConfigured, sshPublicKey, connectNotice, connectNoticeError, serverNotice, serverNoticeError, routingNotice, routingNoticeError, routingRuleValue, routingDnsDraft, deployNotice, deployNoticeError, backupNotice, backupNoticeError, logsNotice, logsNoticeError, sshNotice, sshNoticeError, cloudConfigured, cloudProvider, cloudAccounts, cloudAccountId, cloudAccountsEnabled, cloudAddOpen, dnsProvider, dnsAccounts, dnsAccountId, dnsAccountsEnabled, dnsAddOpen, cloudNotice, cloudNoticeError, cloudManagedNotice, cloudManagedNoticeError, cloudDestroyNotice, cloudDestroyNoticeError, cloudDestroyTarget, cloudAccountNotice, cloudAccountNoticeError, cloudKey, cloudPlans, cloudManaged, cloudName, cloudPlan, cloudRegion, cloudOs, cloudLabel, cloudPublicKey, cloudPending, cloudDestroyConfirm, cloudLogoutConfirm, dnsLogoutConfirm, dnsConfigured, dnsZones, dnsDomain, dnsToken, dnsHost, dnsIp, dnsPending, dnsNotice, dnsNoticeError, dnsAccountNotice, dnsAccountNoticeError, dnsTokenFallback, billing, billingError, billingSyncedAt, backups, backupPending, backupRestoreNotice, backupRestoreNoticeError, tab, wizardAdd, diagnosticsNotice, diagnosticsNoticeError, logsOpen, subscriptionLinks, subscriptionQr, subscriptionNotice, subscriptionNoticeError, subscriptionCopied, importedProfiles, profileLatencies, profileUrl, profilesNotice, profilesNoticeError, profileNoticeTarget, profileExport, profileExportId, profileExportCopied, profileDeleteConfirm, wizardStep, wizardPlan, wizardRegion, wizardServerId, wizardHost, wizardDomain, wizardZone, wizardDnsToken, wizardOwnDomain, wizardCustomDomain, wizardRebuildConfirm, wizardTokenFallback, oauthAvailable, clearContextStatus, switchTab, applyServers, appendLog, flushDeployLog, resetDeployLogStream, deployLogWasStreamed, refreshSsh, refreshCloud, refreshDns, refreshBilling, refreshBackups, refresh, run, current, connected, vpnTransitioning, simpleResumable, simpleReadyServer, wizardManagedName, normalizeWizardDomain, deriveWizardSubdomain, normalizeWizardSubdomain, validWizardSubdomain, wizardSubdomainError, connectionProgressMessage, applyConnectSnapshot, dnsTargetServer, isTemporaryDomain, tempDomainForTarget, resetDnsNotice, cloudAccountPayload, dnsAccountPayload, selectedCloudAccountLabel, selectedDnsAccountLabel, verifyServerHealth, resetWizardState, selectServer } = _state;
let subscriptionCopiedTimer: number | undefined;
let profileExportCopiedTimer: number | undefined;

function isCloudAuthError(err: unknown): boolean {
  return /\b(401|403)\b|invalid authentication|invalid api token|unauthorized|forbidden/i.test(errorText(err));
}

async function clearRejectedCloudKey() {
  try {
    await host.call("cloud.logout", { provider: cloudProvider(), ...cloudAccountPayload() }, { timeout: 15000 });
  } catch {
    // Still clear UI state below; the original authentication error is shown.
  }
  cloudPlans.set([]);
  cloudPending.set(null);
  wizardPlan.set(null);
  await refreshCloud();
}

export const addServer = () =>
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

export const removeServer = (id: string) =>
  run("remove", async () => {
    const result = await host.call<ServersResult>("server.remove", { id }, { timeout: 15000 });
    applyServers(result);
    probe.set(null);
    findings.set([]);
    serverNoticeError.set(false);
    serverNotice.set(tr("服务器已从本机列表移除", "Server removed from this device"));
  });

export const setDiagnosticsNotice = (text: string, isError = false) => {
  diagnosticsNotice.set(text);
  diagnosticsNoticeError.set(isError);
};
export const diagnosticError = (text: string) => setDiagnosticsNotice(text, true);

export const probeServer = (id: string) => {
  setDiagnosticsNotice("");
  return run("probe", async () => {
    const result = await host.call<ProbeResult>("server.probe", { id }, { timeout: 0 });
    probe.set(result);
    setDiagnosticsNotice(result.trust === "trusted" ? tr("主机密钥已信任", "Host key is already trusted") : tr("已获取主机密钥", "Host key fetched"));
  }, diagnosticError);
};

export const trustServer = (id: string) => {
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

export const checkServer = (id: string) => {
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

export const fetchProfile = (id: string) => {
  setDiagnosticsNotice("");
  return run("fetch", async () => {
    const result = await host.call<ServersResult>("profile.fetch", { id }, { timeout: 0 });
    applyServers(result);
    appendLog(result.message ? `${result.message}\n` : "");
    setDiagnosticsNotice(localizeMessage(result.message ?? tr("已获取客户端配置", "Client profile fetched")));
  }, diagnosticError);
};

export const loadSubscriptionLinks = (id: string) =>
  run("subscription-links", async () => {
    subscriptionQr.set("");
    let result: SubscriptionLinksResult;
    try {
      result = await host.call<SubscriptionLinksResult>(
        "subscription.server_links",
        { id },
        { timeout: 30000 },
      );
    } catch (error) {
      void verifyServerHealth(id);
      throw error;
    }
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

export const copySubscriptionLink = (link: SubscriptionLink) =>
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

async function callDeploy<T extends ServersResult>(
  method: "deploy.quick" | "deploy.start",
  args: Record<string, unknown>,
): Promise<T> {
  log.set("");
  resetDeployLogStream();
  try {
    const result = await host.call<T>(method, args, { timeout: 0 });
    flushDeployLog();
    if (!deployLogWasStreamed()) appendLog(result.log ?? "");
    return result;
  } catch (error) {
    flushDeployLog();
    throw error;
  }
}

export const deployServer = (id: string) =>
  run("deploy", async () => {
    const server = servers().find((item) => item.id === id);
    const domain = (server?.domain ?? "").trim();
    if (!domain) {
      throw new Error(tr("当前服务器还没有生效域名，请先在连接页或设置 → 域名解析中完成域名配置", "This server has no active domain yet. Configure a domain from Connect or Settings → DNS first."));
    }
    const result = await callDeploy<ServersResult>(
      "deploy.quick",
      { id, domain, profile: "balanced", source: sourcePath() },
    );
    applyServers(result);
    deployNoticeError.set(false);
    deployNotice.set(localizeMessage(result.message ?? "deployed"));
  });

export const setRoutingMode = (id: string, mode: string) =>
  run("routing-set", async () => {
    const result = await host.call<ServersResult>("routing.set", { id, mode }, { timeout: 15000 });
    applyServers(result);
    routingNoticeError.set(false);
    const label = mode === "global"
      ? tr("已切换为全局代理", "Switched to global proxy")
      : mode === "direct"
        ? tr("已切换为直连", "Switched to direct")
        : tr("已切换为智能分流", "Switched to smart split");
    const connectedNow = vpn().status === "connected" && (vpn().server ?? "") === id;
    routingNotice.set(connectedNow ? `${label}；${tr("重新连接后生效", "reconnect to apply")}` : label);
  }, (text) => {
    routingNotice.set(text);
    routingNoticeError.set(true);
  });

export const checkRoutingRules = (id: string) =>
  run("routing-status", async () => {
    const result = await host.call<ServersResult>("routing.status", { id }, { timeout: 0 });
    applyServers(result);
    routingNoticeError.set(false);
    routingNotice.set(result.rules_published
      ? tr("分流规则集已发布", "Split rule set is published")
      : tr("分流规则集尚未发布；智能分流会退化为全量代理，请构建规则集", "Split rule set is missing; smart split falls back to full proxy — build the rule set"));
  }, (text) => {
    routingNotice.set(text);
    routingNoticeError.set(true);
  });

export const enableRoutingRules = (id: string) =>
  run("routing-enable", async () => {
    const result = await host.call<ServersResult>("routing.enable", { id }, { timeout: 0 });
    applyServers(result);
    routingNoticeError.set(false);
    const connectedNow = vpn().status === "connected" && (vpn().server ?? "") === id;
    routingNotice.set(connectedNow
      ? tr("分流规则集已构建并刷新配置；重新连接后生效", "Split rule set built and profile refreshed; reconnect to apply")
      : tr("分流规则集已构建并刷新配置", "Split rule set built and profile refreshed"));
  }, (text) => {
    routingNotice.set(text);
    routingNoticeError.set(true);
  });

export const saveCustomRules = (id: string, rules: CustomRule[], clearRuleValue = false) =>
  run("routing-rules", async () => {
    const result = await host.call<ServersResult>("routing.set_rules", { id, rules }, { timeout: 15000 });
    applyServers(result);
    if (clearRuleValue) routingRuleValue.set("");
    routingNoticeError.set(false);
    const connectedNow = vpn().status === "connected" && (vpn().server ?? "") === id;
    routingNotice.set(connectedNow
      ? tr("自定义分流规则已保存；重新连接后生效", "Custom rules saved; reconnect to apply")
      : tr("自定义分流规则已保存", "Custom rules saved"));
  }, (text) => {
    routingNotice.set(text);
    routingNoticeError.set(true);
  });

export const setRoutingDns = (id: string, mode: string, remoteUrl: string) =>
  run("routing-dns", async () => {
    const result = await host.call<ServersResult>(
      "routing.set_dns",
      { id, mode, remote_url: remoteUrl },
      { timeout: 15000 },
    );
    applyServers(result);
    routingDnsDraft.set(result.dns_remote_url ?? remoteUrl);
    routingNoticeError.set(false);
    const connectedNow = vpn().status === "connected" && (vpn().server ?? "") === id;
    routingNotice.set(connectedNow
      ? tr("DNS 设置已保存；重新连接后生效", "DNS settings saved; reconnect to apply")
      : tr("DNS 设置已保存", "DNS settings saved"));
  }, (text) => {
    routingNotice.set(text);
    routingNoticeError.set(true);
  });

export const setAppSplit = (mode: string, packages: string[]) =>
  run("device-app-split", async () => {
    const result = await host.call<DeviceInfo>("vpn.set_app_split", { mode, packages }, { timeout: 15000 });
    _state.device.set(result);
    _state.deviceNoticeError.set(false);
    const connectedNow = vpn().status === "connected";
    _state.deviceNotice.set(connectedNow
      ? tr("按 App 分流已保存；重新连接后生效", "Per-app split saved; reconnect to apply")
      : tr("按 App 分流已保存", "Per-app split saved"));
  }, (text) => {
    _state.deviceNotice.set(text);
    _state.deviceNoticeError.set(true);
  });

export const setOnDemand = (enabled: boolean) =>
  run("device-on-demand", async () => {
    const result = await host.call<DeviceInfo>("vpn.set_on_demand", { enabled }, { timeout: 15000 });
    _state.device.set(result);
    _state.deviceNoticeError.set(false);
    _state.deviceNotice.set(enabled
      ? tr("按需连接已开启；系统会在 VPN 断开时自动重连", "On-demand enabled; the system reconnects when the VPN drops")
      : tr("按需连接已关闭", "On-demand disabled"));
  }, (text) => {
    _state.deviceNotice.set(text);
    _state.deviceNoticeError.set(true);
  });

export const performMaintenance = (id: string, operation: "restart" | "upgrade") =>
  run("maintenance", async () => {
    if (_state.maintenance() !== operation + ":" + id) return;
    _state.maintenance.set("");
    const result = await host.call<TextResult>("server." + operation, {
      id, confirmed: true, tag: _state.upgradeTag().trim(), sha256: _state.upgradeDigest().trim(),
    }, { timeout: 0 });
    log.set(result.text);
    logsOpen.set(true);
    setDiagnosticsNotice(tr("操作已返回，请在日志中核对各服务状态", "Review the service results in Logs"));
  }, diagnosticError);

export const statusServer = (id: string) =>
  run("status", async () => {
    const result = await host.call<TextResult>("server.status", { id }, { timeout: 0 });
    log.set(result.text);
    logsOpen.set(true);
    setDiagnosticsNotice(tr("服务状态已加载，见下方日志", "Service status loaded — see Logs below"));
  }, diagnosticError);

export const logsServer = (id: string) =>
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

export const connect = (id: string) =>
  run("connect", async () => {
    connectNoticeError.set(false);
    const switchingFrom = vpn().status === "connected" && vpn().server && vpn().server !== id ? vpn().server! : "";
    connectNotice.set(switchingFrom
      ? tr(`正在从 ${switchingFrom} 切换到 ${id}…`, `Switching from ${switchingFrom} to ${id}…`)
      : tr("正在启动 VPN 隧道…", "Starting the VPN tunnel…"));
    let payload: VPN;
    try {
      payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
    } catch (error) {
      void verifyServerHealth(id);
      throw error;
    }
    applyConnectSnapshot(payload);
    if (payload.status === "error") void verifyServerHealth(id);
    connectNoticeError.set(payload.status === "error");
    connectNotice.set(connectionProgressMessage(payload, id));
  });

export const disconnect = () =>
  run("disconnect", async () => {
    const payload = await host.call<VPN>("vpn.disconnect", null, { timeout: 15000 });
    vpn.set(payload);
    connectNoticeError.set(false);
    connectNotice.set(tr("已断开连接", "Disconnected"));
  });

export const toggleVpn = () => {
  if (vpnTransitioning()) return;
  const server = current();
  if (server && vpn().status === "connected" && (vpn().server ?? "") === server.id) {
    void disconnect();
    return;
  }
  if (server) void connect(server.id);
};

export const setProfileError = (text: string) => {
  profilesNotice.set(text);
  profilesNoticeError.set(true);
};

export const importProfileRequest = async (url: string) => {
  const result = await host.call<ProfilesResult>("profiles.import", { url }, { timeout: 0 });
  importedProfiles.set(result.profiles ?? importedProfiles());
  profileNoticeTarget.set("");
  profilesNoticeError.set(false);
  profilesNotice.set(result.message ?? tr("订阅已导入", "Subscription imported"));
};

export const importProfile = (overrideUrl?: string) =>
  run("profile-import", async () => {
    const url = (overrideUrl ?? profileUrl()).trim();
    if (!url) throw new Error(tr("请输入订阅链接", "Enter a subscription URL"));
    await importProfileRequest(url);
    profileUrl.set("");
  }, setProfileError);

export const scanProfile = () =>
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

export const connectProfile = (id: string) => {
  profileNoticeTarget.set(id);
  return run("profile-connect", async () => {
    profilesNoticeError.set(false);
    const switchingFrom = vpn().status === "connected" && vpn().server && vpn().server !== id ? vpn().server! : "";
    profilesNotice.set(switchingFrom
      ? tr(`正在从 ${switchingFrom} 切换到 ${id}…`, `Switching from ${switchingFrom} to ${id}…`)
      : tr("正在启动 VPN 隧道…", "Starting the VPN tunnel…"));
    let payload: VPN;
    try {
      payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
    } catch (error) {
      void verifyServerHealth(id);
      throw error;
    }
    applyConnectSnapshot(payload);
    if (payload.status === "error") void verifyServerHealth(id);
    profilesNoticeError.set(payload.status === "error");
    profilesNotice.set(connectionProgressMessage(payload, id));
  }, setProfileError);
};

export const disconnectProfile = () => {
  const target = vpn().server ?? "";
  profileNoticeTarget.set(target);
  return run("profile-disconnect", async () => {
    const payload = await host.call<VPN>("vpn.disconnect", null, { timeout: 15000 });
    vpn.set(payload);
    profilesNoticeError.set(false);
    profilesNotice.set(tr("已断开连接", "Disconnected"));
  }, setProfileError);
};

function clearProfileLatency(id: string) {
  const next = { ...profileLatencies() };
  delete next[id];
  profileLatencies.set(next);
}

export const refreshProfile = (id: string) => {
  profileNoticeTarget.set(id);
  return run("profile-refresh", async () => {
    const result = await host.call<ProfilesResult>("profiles.refresh", { id }, { timeout: 0 });
    importedProfiles.set(result.profiles ?? importedProfiles());
    clearProfileLatency(id);
    profilesNoticeError.set(false);
    profilesNotice.set(result.message ?? tr("订阅已刷新", "Subscription refreshed"));
  }, setProfileError);
};

export const testProfileLatency = (id: string) => {
  profileNoticeTarget.set(id);
  return run("profile-latency", async () => {
    const result = await host.call<ProfileLatencyResult>(
      "profiles.test_latency",
      { id, apply: true },
      { timeout: 0 },
    );
    importedProfiles.set(result.profiles ?? importedProfiles());
    if (result.latencies) {
      profileLatencies.set({ ...profileLatencies(), [id]: result.latencies });
    }
    profilesNoticeError.set(false);
    profilesNotice.set(result.message ?? tr("测速完成", "Latency test complete"));
  }, setProfileError);
};

export const selectProfileNode = (id: string, nodeId: string) => {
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

export const deleteProfile = (id: string) => {
  profileNoticeTarget.set(id);
  return run("profile-delete", async () => {
    const result = await host.call<ProfilesResult>("profiles.delete", { id }, { timeout: 15000 });
    importedProfiles.set(result.profiles ?? importedProfiles());
    clearProfileLatency(id);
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

export const toggleProfileExport = (profile: ImportedProfile) => {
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

export const copyProfileExport = (profileId: string, link: SubscriptionLink) => {
  profileNoticeTarget.set(profileId);
  return run("profile-copy", async () => {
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

export const generateSshKey = () =>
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

export const removeSshKey = () =>
  run("ssh-remove", async () => {
    const result = await host.call<SshResult>("ssh.remove_key", null, { timeout: 15000 });
    sshPublicKey.set("");
    await refreshSsh();
    sshNoticeError.set(false);
    sshNotice.set(localizeMessage(result.message ?? tr("SSH 私钥已删除", "SSH private key deleted")));
  });

export const saveCloudKey = () =>
  run("cloud-key", async () => {
    if (!cloudKey().trim()) throw new Error(tr("请输入 Vultr API Key", "Enter your Vultr API Key"));
    const adding = cloudAccountsEnabled() && cloudAddOpen();
    const payload: Record<string, unknown> = { provider: cloudProvider(), key: cloudKey(), validate: true };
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

export const logoutCloud = () =>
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

export const logoutDns = () =>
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

export const selectCloudPlan = (plan: CloudPlan) => {
  const locations = plan.locations ?? [];
  const preferred = ["sgp", "nrt", "hnd", "syd", "lax", "ewr"].find((region) => locations.includes(region)) ?? locations[0] ?? "ewr";
  cloudPlan.set(plan.id);
  cloudRegion.set(preferred);
  cloudPending.set(plan);
};

export const selectCloudAccount = (id: string) => {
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

export const selectDnsAccount = (id: string) => {
  if (!id || id === dnsAccountId()) return;
  resetDnsNotice();
  dnsPending.set(null);
  void refreshDns(id);
};

export const loadCloudPlans = () =>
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
      cloudNotice.set(english() ? `Loaded ${plans.length} plans` : `已加载 ${plans.length} 个可用套餐`);
    } catch (err) {
      const text = friendlyError(err);
      cloudNotice.set(text);
      cloudNoticeError.set(true);
      throw err;
    }
  });

export const createCloud = () =>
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

async function recoveryWarning(id: string) {
  const result = await host.call<{ archive?: string }>("backup.readiness", { id }, { timeout: 60000 });
  return result.archive
    ? tr("已验证本地加密备份，请核对时间并另存恢复密钥。", "Local encrypted backup verified. Check its age and keep a separate recovery key.") + " " + result.archive
    : tr("未找到与此主机匹配且验证通过的加密备份。销毁可能导致数据永久丢失。", "No verified encrypted backup matches this host. Deletion may permanently lose data.");
}

export const destroyCloud = (name: string) =>
  run("cloud-destroy", async () => {
    if (cloudDestroyConfirm() !== name) {
      const warning = await recoveryWarning(name);
      cloudDestroyConfirm.set(name);
      cloudDestroyTarget.set(name);
      cloudDestroyNoticeError.set(false);
      cloudDestroyNotice.set(warning);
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

export const saveDnsConfig = (newAccount = false) =>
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

export const prepareDns = () =>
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
    const text = english()
      ? `Confirm setting A ${host} -> ${ip} (DNS-only; AAAA for this host will be removed)`
      : `请确认将 ${host} 的 A 记录设为 ${ip}（DNS-only，删除该主机 AAAA）`;
    dnsPending.set(true);
    dnsNotice.set(text);
    dnsNoticeError.set(false);
  });

export const applyDns = () =>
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
      const deployed = await callDeploy<ServersResult>(
        "deploy.quick",
        { id, domain, profile: "balanced", source: sourcePath() },
      );
      applyServers(deployed);
      selected.set(id);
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

export const fallbackToTempDomain = () =>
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
      const deployed = await callDeploy<ServersResult>(
        "deploy.quick",
        { id, domain: temp, profile: "balanced", source: sourcePath() },
      );
      applyServers(deployed);
      selected.set(id);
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

export const loadBackups = () =>
  run("backup-list", async () => {
    backupNoticeError.set(false);
    await refreshBackups(_state.backupSource() || selected());
    if (backupNoticeError()) return;
    backupNotice.set(english() ? `Loaded ${backups().length} backups` : `已加载 ${backups().length} 个备份`);
  });

export const createBackup = () =>
  run("backup-create", async () => {
    const id = selected();
    if (!id) throw new Error(tr("请选择服务器", "Select a server"));
    const result = await host.call<SshResult>("backup.create", { id }, { timeout: 0 });
    await refreshBackups(id);
    backupNoticeError.set(false);
    backupNotice.set(result.message ?? tr("备份完成", "Backup completed"));
  });

function trafficSize(bytes?: number): string {
  const value = Math.max(0, Number(bytes) || 0);
  if (value < 1024) return `${Math.round(value)} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let amount = value / 1024;
  let index = 0;
  while (amount >= 1024 && index < units.length - 1) {
    amount /= 1024;
    index += 1;
  }
  return `${amount >= 100 ? amount.toFixed(0) : amount.toFixed(1)} ${units[index]}`;
}

export const loadServerTraffic = (id: string) =>
  run("server-traffic", async () => {
    _state.serverTrafficReport.set("");
    const result = await host.call<ServerTrafficResult>("server.traffic", { id }, { timeout: 60000 });
    let report = "";
    if (result.source === "provider") {
      report = (result.days ?? []).slice(-7).map((day) =>
        `${day.date ?? ""}  ↓ ${trafficSize(day.incoming_bytes)}  ↑ ${trafficSize(day.outgoing_bytes)}`
      ).join("\n") || tr("暂无流量数据", "No traffic data");
    } else {
      const uptime = Math.max(0, Number(result.uptime_seconds) || 0);
      const hours = Math.floor(uptime / 3600);
      const minutes = Math.floor((uptime % 3600) / 60);
      report = tr(
        `网卡 ${result.interface ?? "-"} · 本次启动累计\n接收 ${trafficSize(result.rx_bytes)}  发送 ${trafficSize(result.tx_bytes)}\n运行时长 ${hours} 小时 ${minutes} 分钟`,
        `Interface ${result.interface ?? "-"} · since boot\nRX ${trafficSize(result.rx_bytes)}  TX ${trafficSize(result.tx_bytes)}\nUptime ${hours}h ${minutes}m`,
      );
    }
    if (id === selected()) _state.serverTrafficReport.set(report);
  }, (text) => _state.serverTrafficReport.set(text));

export const exportLogs = (id: string) =>
  run("logs-export", async () => {
    const result = await host.call<TextResult>(
      "server.logs",
      { id, service: logService() },
      { timeout: 0 },
    );
    log.set(result.text);
    const saved = await host.call<{ saved?: boolean }>(
      "file.save",
      { name: `easynet-${id}-logs.txt`, text: result.text },
      { timeout: 0 },
    );
    _state.logsNoticeError.set(false);
    _state.logsNotice.set(saved.saved
      ? tr("脱敏日志已导出（凭据已遮盖）", "Redacted logs exported")
      : tr("已取消导出", "Export cancelled"));
  }, (text) => {
    _state.logsNotice.set(text);
    _state.logsNoticeError.set(true);
  });

export const loadTraffic = () => run("cloud-traffic", async () => {
  const id = selected();
  _state.trafficReport.set("");
  const result = await host.call<{ days: { date: string; incoming_bytes: number; outgoing_bytes: number }[] }>("cloud.traffic", { id }, { timeout: 60000 });
  if (id === selected()) _state.trafficReport.set(result.days.slice(-7).map(d =>
    d.date + "  ↓ " + d.incoming_bytes + " B  ↑ " + d.outgoing_bytes + " B"
  ).join("\n") || tr("Vultr 暂无流量数据", "No traffic data reported by Vultr"));
}, (text) => _state.trafficReport.set(text));

export const exportDocument = (kind: "key" | "backup" | "yaml") => run("backup-export", async () => {
  const id = kind === "yaml" ? selected() : _state.backupSource();
  const archive = _state.backupArchive();
  const name = kind === "yaml" ? id + ".yaml" : kind === "key" ? id + ".key.txt" : id + "-" + archive + ".json";
  const result = await host.call<TextResult>(kind === "yaml" ? "profile.hysteria" : "backup.export",
    { id, archive, key_only: kind === "key", confirmed: true }, { timeout: 0 });
  const saved = await host.call<{ saved: boolean }>("file.save", { name, text: result.text }, { timeout: 0 });
  backupNoticeError.set(false);
  backupNotice.set(saved.saved ? tr("文件已保存", "File saved") : tr("已取消保存", "Save cancelled"));
});

export const importBackup = () => run("backup-import", async () => {
  backupNoticeError.set(false);
  backupNotice.set(tr("先选择加密备份 JSON 文件", "Choose the encrypted JSON backup first"));
  const [document] = await Picker.pickFiles({ maxSize: 12 * 1024 * 1024 });
  if (!document) { backupNotice.set(tr("已取消导入", "Import cancelled")); return; }
  if (!document.file) throw new Error(tr("文件过大", "File too large"));
  backupNotice.set(tr("再选择单独保存的密钥文件", "Now select the separate key file"));
  const [key] = await Picker.pickFiles({ maxSize: 128 });
  if (!key) { backupNotice.set(tr("已取消导入", "Import cancelled")); return; }
  if (!key.file) throw new Error(tr("恢复密钥文件无效", "Invalid recovery key file"));
  const result = await host.call<{ server: string; archive: string }>("backup.import",
    { document: await document.file.text(), key: await key.file.text(), confirmed: true }, { timeout: 0 });
  if (!servers().length) {
    backupNotice.set(tr(
      `已验证并导入 ${result.server} 的备份。添加目标服务器后，在“备份 / 恢复”中选择该来源和归档。`,
      `Verified and imported a backup from ${result.server}. Add a target server, then choose this source and archive under Backup / Restore.`
    ));
    return;
  }
  await refreshBackups(result.server, result.archive);
  if (backupNoticeError()) return;
  backupNotice.set(tr("已验证并导入备份，尚未修改服务器", "Backup verified and imported. Server unchanged."));
});

export const restoreBackup = () =>
  run("backup-restore", async () => {
    const id = selected();
    if (!id) throw new Error(tr("请选择目标服务器", "Select a target server"));
    const sourceServer = _state.backupSource();
    const archive = _state.backupArchive();
    if (!sourceServer || !archive) throw new Error(tr("请选择备份", "Select a backup"));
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
        expected_host: current()?.host,
        expected_sha256: backups().find(b => b.archive === archive)?.sha256,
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

export const prepareWizard = () =>
  run("wizard-price", async () => {
    if (!cloudConfigured()) {
      if (!cloudKey().trim()) throw new Error(tr("请输入 Vultr API Key", "Enter your Vultr API Key"));
      await host.call<SshResult>(
        "cloud.auth",
        { provider: "vultr", key: cloudKey().trim(), validate: true },
        { timeout: 15000 },
      );
      cloudKey.set("");
      await refreshCloud();
    }
    let list = cloudPlans();
    if (list.length === 0) {
      let result: CloudPlansResult;
      try {
        result = await host.call<CloudPlansResult>(
          "cloud.plans",
          { provider: cloudProvider(), ipv4: true, limit: 100, ...cloudAccountPayload() },
          { timeout: 30000 },
        );
      } catch (err) {
        if (isCloudAuthError(err)) await clearRejectedCloudKey();
        throw err;
      }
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
    connectNotice.set(english() ? `Recommended: ${plan.id} · ${region} · $${plan.monthly_usd.toFixed(2)}/month. Nothing is created until you confirm.` : `推荐套餐 ${plan.id} · ${region} · $${plan.monthly_usd.toFixed(2)}/月，确认后才会创建`);
  });

export const createWizard = () =>
  run("wizard-create", async () => {
    const plan = wizardPlan();
    if (!plan) throw new Error(tr("请先查询推荐套餐与价格", "Check the recommended plan and price first"));
    if (!cloudConfigured()) {
      if (!cloudKey().trim()) throw new Error(tr("请输入 Vultr API Key", "Enter your Vultr API Key"));
      await host.call<SshResult>(
        "cloud.auth",
        { provider: "vultr", key: cloudKey().trim(), validate: true },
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
      if (isCloudAuthError(err)) {
        await clearRejectedCloudKey();
        throw err;
      }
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
          english()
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

export const deployWizardAction = async (id: string, domain: string) => {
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
    const result = await callDeploy<CloudResult>(
      "deploy.quick",
      { id, domain, profile: "balanced", source: sourcePath() },
    );
    applyServers(result);
    selected.set(id);
    wizardStep.set("deployed");
  }
  connectNoticeError.set(false);
  const switchingFrom = vpn().status === "connected" && vpn().server && vpn().server !== id ? vpn().server! : "";
  connectNotice.set(switchingFrom
    ? tr(`服务器已部署，正在从 ${switchingFrom} 切换到 ${id}…`, `Server deployed. Switching from ${switchingFrom} to ${id}…`)
    : tr("服务器已部署，正在连接…", "Server deployed. Connecting…"));
  void verifyServerHealth(id);
  let payload: VPN;
  try {
    payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
  } catch (error) {
    void verifyServerHealth(id);
    throw error;
  }
  applyConnectSnapshot(payload);
  if (payload.status === "error") void verifyServerHealth(id);
  if (payload.status === "connected") {
    wizardStep.set("done");
    connectNotice.set(tr("已连接，网络已就绪", "Connected. Your network is ready."));
  } else {
    wizardStep.set("deployed");
    connectNotice.set(connectionProgressMessage(payload, id));
  }
};

export const deployWizard = () =>
  run("wizard-deploy", async () => {
    const id = wizardServerId() || simpleResumable()?.id || "";
    if (!id) throw new Error(tr("缺少服务器信息，请打开高级设置继续", "Server information is missing. Open Servers to continue."));
    wizardServerId.set(id);
    if (wizardSubdomainError()) throw new Error(wizardSubdomainError());
    const domain = normalizeWizardDomain(wizardDomain());
    if (!domain) throw new Error(tr("请输入已解析到服务器的域名", "Enter a domain that resolves to the server"));
    await deployWizardAction(id, domain);
  });

export const useTempDomainAndDeploy = () =>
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
    connectNotice.set(english() ? `Using free temporary domain ${domain}…` : `正在使用免费临时域名 ${domain}…`);
    await deployWizardAction(id, domain);
  });

export const loginCloudflare = (newAccount = false) =>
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

export const handleWizardZone = (value: string) => {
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

export const handleWizardSubdomain = (value: string) => {
  const zone = normalizeWizardDomain(wizardZone());
  if (!zone) {
    wizardDomain.set(value);
    return;
  }
  const subdomain = normalizeWizardSubdomain(value, zone);
  wizardDomain.set(subdomain ? `${subdomain}.${zone}` : "");
};

export const autoDnsAndDeploy = () =>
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
      throw new Error(english() ? `The server domain must belong to ${zone} (for example edge.${zone})` : `服务器域名需要属于根域名 ${zone}（例如 edge.${zone}）`);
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
      throw new Error(english() ? `Configured Cloudflare domains: ${dnsZones().map((item) => item.domain).join(", ")}. Use one of those domains, or update DNS settings in Settings.` : `已配置的 Cloudflare 域名为 ${dnsZones().map((item) => item.domain).join("、")}；请使用该域名，或到高级设置更新 DNS 配置`);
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
    connectNotice.set(english() ? tr("DNS 已更新，等待解析生效后自动部署…", "DNS updated. Deployment will start automatically after propagation…") : applied.message ? `${applied.message}；等待解析生效后自动部署…` : tr("DNS 已更新，等待解析生效后自动部署…", "DNS updated. Deployment will start automatically after propagation…"));
    await delay(2500);
    await deployWizardAction(id, fqdn);
  });

export const startServerSetup = (id: string) => {
  const server = servers().find((item) => item.id === id);
  if (!server) return;
  if (selected() !== id) {
    selectServer(id);
  } else {
    resetWizardState(id);
  }
  switchTab("connect");
};

export const startAddWizard = () => {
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

export const rebuildWizardServer = () =>
  run("wizard-rebuild", async () => {
    const id = wizardManagedName();
    if (!id) throw new Error(tr("当前服务器不是应用管理的 Vultr 实例，无法自动销毁；请到高级设置手动处理", "This server is not a Vultr instance managed by the app, so it cannot be destroyed automatically. Handle it manually in Servers."));
    if (!wizardRebuildConfirm()) {
      const warning = await recoveryWarning(id);
      wizardRebuildConfirm.set(true);
      connectNoticeError.set(false);
      connectNotice.set(warning);
      return;
    }
    wizardRebuildConfirm.set(false);
    const destroyed = await host.call<SshResult>("cloud.destroy", { id, confirmed: true }, { timeout: 60000 });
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
    connectNotice.set(destroyed.message ?? tr("旧服务器已销毁；请重新查询套餐并创建（API Key 已保存）", "Old server destroyed. Check plans and create a new one (API Key is saved)."));
  });

export const connectWizard = () =>
  run("connect", async () => {
    const id = wizardServerId() || simpleReadyServer()?.id || "";
    if (!id) throw new Error(tr("缺少服务器信息，请打开高级设置", "Server information is missing. Open Servers."));
    wizardServerId.set(id);
    const switchingFrom = vpn().status === "connected" && vpn().server && vpn().server !== id ? vpn().server! : "";
    connectNotice.set(switchingFrom
      ? tr(`正在从 ${switchingFrom} 切换到 ${id}…`, `Switching from ${switchingFrom} to ${id}…`)
      : tr("正在启动 VPN 隧道…", "Starting the VPN tunnel…"));
    connectNoticeError.set(false);
    let payload: VPN;
    try {
      payload = await host.call<VPN>("vpn.connect", { id }, { timeout: 0 });
    } catch (error) {
      void verifyServerHealth(id);
      throw error;
    }
    applyConnectSnapshot(payload);
    if (payload.status === "error") void verifyServerHealth(id);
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
