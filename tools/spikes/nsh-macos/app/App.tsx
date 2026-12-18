import { host, mount, signal, Text, View } from "nsh";

type VPNStatus = { status: string; host?: string; mode?: string; detail?: string };

const hostName = signal(String((host.params as Record<string, unknown>)?.host ?? "unknown"));
const status = signal("checking");
const mode = signal("proxy");
const detail = signal("");
const error = signal("");

function apply(result: VPNStatus) {
  status.set(result.status);
  if (result.host) hostName.set(result.host);
  if (result.mode) mode.set(result.mode);
  detail.set(result.detail ?? "");
}

async function refresh() {
  try {
    apply((await host.call("vpn.status")) as VPNStatus);
  } catch (e) {
    error.set(String(e));
    status.set("error");
  }
}

async function setVPN(name: "vpn.start" | "vpn.stop") {
  try {
    apply((await host.call(name)) as VPNStatus);
    error.set("");
  } catch (e) {
    error.set(String(e));
  }
}

host.on("vpn.status", (payload) => {
  apply(payload as VPNStatus);
  host.post("bridge.event", { event: "vpn.status", status: status(), detail: detail() });
});

function Row(props: { label: string; value: string }) {
  return (
    <View class="flex-row items-center justify-between w-full px-5 py-2">
      <Text class="text-muted-foreground text-base">{props.label}</Text>
      <Text class="text-foreground text-base font-medium">{props.value}</Text>
    </View>
  );
}

function App() {
  return (
    <View
      class="flex-1 bg-background items-center justify-center gap-2"
      style={{
        paddingTop: "env(safe-area-inset-top)",
        paddingBottom: "env(safe-area-inset-bottom)",
      }}
    >
      <Text class="text-foreground text-2xl font-semibold">EasyNet macOS Spike</Text>
      <Text class="text-muted-foreground text-sm mb-2">Rust host + NSH UI + sing-box helper</Text>
      <Row label="Native host" value={hostName()} />
      <Row label="Mode" value={mode()} />
      <Row label="VPN status" value={status()} />
      {detail() ? <Text class="text-muted-foreground text-xs px-5">{detail()}</Text> : null}
      {error() ? <Text class="text-destructive text-xs px-5">{error()}</Text> : null}
      <View class="flex-row gap-3 mt-4">
        <View
          role="button"
          onPress={() => setVPN("vpn.start")}
          class="rounded-lg bg-primary px-5 py-3"
        >
          <Text class="text-primary-foreground text-base font-medium">Connect</Text>
        </View>
        <View
          role="button"
          onPress={() => setVPN("vpn.stop")}
          class="rounded-lg border border-border px-5 py-3"
        >
          <Text class="text-foreground text-base font-medium">Disconnect</Text>
        </View>
      </View>
    </View>
  );
}

mount(App);
host.post("bridge.ready", { host: hostName() });
refresh();
