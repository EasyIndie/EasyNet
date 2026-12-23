export type DeviceApp = { id: string; label: string };

export type AppSplitInfo = {
  supported?: boolean;
  reason?: string;
  mode?: string;
  packages?: string[];
  apps?: DeviceApp[];
};

export type OnDemandInfo = { supported?: boolean; enabled?: boolean; reason?: string };
export type ShortcutInfo = { supported?: boolean; mode?: string; reason?: string };
export type ProxyInfo = { supported?: boolean; mode?: string; hint?: string };

export type DeviceInfo = {
  platform?: string;
  app_split?: AppSplitInfo;
  on_demand?: OnDemandInfo;
  shortcuts?: ShortcutInfo;
  proxy?: ProxyInfo;
};

export type TrafficStatus = {
  available?: boolean;
  uplink?: number;
  downlink?: number;
  uplink_total?: number;
  downlink_total?: number;
};

export type VPN = {
  status: string;
  mode?: string;
  detail?: string;
  server?: string | null;
  root?: boolean;
  helper_socket?: string;
};

export type CustomRule = { kind: string; value: string; action: string };
export type ServerInfo = {
  id: string;
  host: string;
  port: number;
  user: string;
  profile_fetched: boolean;
  domain?: string | null;
  provider?: string | null;
  dns_account?: string | null;
  routing_mode?: string;
  routing_rules?: string;
  custom_rules?: CustomRule[];
  dns_mode?: string;
  dns_remote_url?: string;
  country_code?: string | null;
  country?: string | null;
};

export type ServersResult = {
  servers?: ServerInfo[];
  vpn?: VPN;
  mode?: string;
  state_dir?: string;
  message?: string;
  rules_published?: boolean;
  dns_cleanup?: { host?: string; removed?: number | null; error?: string | null } | null;
};

export type ProbeResult = {
  id: string;
  address: string;
  algorithm: string;
  fingerprint: string;
  trust: string;
  trust_detail?: string;
  user_known_hosts: string;
};

export type Finding = { name: string; status: string; detail: string };
export type CheckResult = { id: string; findings: Finding[]; blocking: boolean };
export type TextResult = { id: string; text: string };
export type ServerTrafficResult = {
  id?: string;
  source?: string;
  interface?: string;
  rx_bytes?: number;
  tx_bytes?: number;
  uptime_seconds?: number;
  days?: { date?: string; incoming_bytes?: number; outgoing_bytes?: number }[];
};
export type SshStatus = { configured: boolean; detail?: string; keys?: string[] };
export type SshResult = { message?: string };
export type DeployLog = { server?: string; text?: string };
export type CloudStatus = { provider?: string; configured?: boolean };
export type CloudAccount = { id: string; provider: string; label: string; configured?: boolean };
export type CloudAccountsResult = { accounts?: CloudAccount[] };
export type CloudPlan = {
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
export type CloudPlansResult = { provider?: string; plans?: CloudPlan[] };
export type CloudManaged = {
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
export type CloudManagedRemoval = { server: string; instance_id: string; label: string; dns?: string };
export type CloudManagedResult = { instances?: CloudManaged[]; removed?: CloudManagedRemoval[]; warnings?: string[] };
export type CloudResult = ServersResult & { message?: string; log?: string; instance_id?: string; ip?: string };
export type BillingItem = {
  description: string;
  product: string;
  start_date: string;
  end_date: string;
  units: number;
  unit_type: string;
  unit_price: string;
  total: string;
};
export type BillingHistoryEntry = {
  id: number;
  date: string;
  type: string;
  description: string;
  amount: string;
  balance: string;
};
export type BillingData = {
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
export type BackupItem = { archive: string; created_unix: number; size: number; sha256: string; env_keys: string[] };
export type BackupListResult = { id?: string; sources?: string[]; backups?: BackupItem[] };
export type DnsAccount = { id: string; provider: string; label: string; configured?: boolean; oauth?: boolean; zones?: { domain: string; zone_id: string }[] };
export type DnsStatus = { configured?: boolean; provider?: string; oauth?: boolean; zones?: { domain: string; zone_id: string }[]; account?: string | null; accounts?: DnsAccount[]; message?: string };
export type DnsResult = { message?: string; host?: string; ip?: string; action?: string; removed_aaaa?: number };
export type QrMatrix = { width: number; lines: string[] };
export type SubscriptionLink = { format: string; url: string; qr_payload?: string; qr?: QrMatrix };
export type SubscriptionLinksResult = { id?: string; links?: SubscriptionLink[] };
export type ProfileNode = {
  id: string;
  name: string;
  protocol: string;
  supported: boolean;
  risk: string;
  risk_reason: string;
  country_code?: string | null;
  country?: string | null;
};
export type ImportedProfile = {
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
export type NodeLatency = { id: string; latency_ms?: number | null; error?: string };
export type ProfileLatencyResult = ProfilesResult & { id?: string; latencies?: NodeLatency[]; fast_node_id?: string | null; selected_node_id?: string };
export type ProfilesResult = { profiles?: ImportedProfile[]; profile?: ImportedProfile; message?: string };
export type ProfileExportResult = { id?: string; links?: SubscriptionLink[] };

export type ServerVerifyResult = { id?: string; reachable?: boolean; address?: string; fingerprint?: string };
