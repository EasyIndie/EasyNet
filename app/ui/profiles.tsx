import { Text, token, View } from "nsh";
import { textSize } from "./layout";
import { tr } from "./env";
import type { ProfileNode, QrMatrix } from "./types";

export function subscriptionFormatLabel(format: string): string {
  if (format === "uri") return tr("URI 订阅", "URI subscription");
  if (format === "clash") return tr("Clash / Mihomo", "Clash / Mihomo");
  if (format === "singbox") return tr("sing-box", "sing-box");
  return format;
}

export function subscriptionFormatHint(format: string): string {
  if (format === "uri") return tr("适用于 Shadowrocket / v2rayN / v2rayNG", "For Shadowrocket / v2rayN / v2rayNG");
  if (format === "clash") return tr("适用于 Clash Verge Rev / Mihomo", "For Clash Verge Rev / Mihomo");
  if (format === "singbox") return tr("适用于 sing-box / 卡片机 / 无界面客户端", "For sing-box / embedded / headless clients");
  return "";
}

export type QrRun = { margin: number; length: number };

export function qrRows(qr: QrMatrix): boolean[][] {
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

export function qrDarkRuns(row: boolean[]): QrRun[] {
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

export const qrRunCache = new Map<string, QrRun[][]>();
export const QR_RUN_CACHE_LIMIT = 8;

export function qrRowRuns(qr: QrMatrix): QrRun[][] {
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

export function QrMatrixView(props: { qr: QrMatrix; testID?: string }) {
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
      <Text class="text-muted-foreground" style={{ fontSize: textSize(11) }}>
        {tr("使用对应客户端扫描二维码", "Scan with the matching client")}
      </Text>
    </View>
  );
}

export function profileRiskLabel(risk: string): string {
  if (risk === "recommended") return tr("推荐", "Recommended");
  if (risk === "caution") return tr("谨慎", "Caution");
  if (risk === "unsafe") return tr("不安全", "Unsafe");
  return tr("不支持", "Unsupported");
}

export function profileRiskTone(risk: string): "success" | "info" | "danger" | "muted" {
  if (risk === "recommended") return "success";
  if (risk === "caution") return "info";
  if (risk === "unsafe") return "danger";
  return "muted";
}

export function profileRiskReason(node: ProfileNode): string {
  if (node.risk === "caution" && node.protocol === "shadowsocks") {
    return tr(
      "Shadowsocks 2022 加密安全，但抗 DPI/主动探测能力弱于 TLS/QUIC，不建议在严格审查网络使用",
      "Shadowsocks 2022 is cryptographically sound, but its anti-DPI/active-probing resistance is weaker than TLS/QUIC; avoid on heavily filtered networks.",
    );
  }
  return node.risk_reason;
}

export function profileFormatLabel(format: string): string {
  if (format === "singbox") return "sing-box";
  if (format === "clash") return "Clash";
  if (format === "uri") return "URI";
  return format;
}

