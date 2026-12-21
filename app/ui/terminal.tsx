import { Scroll, Text, View, platform } from "nsh";
import { adaptiveLayout, textSize } from "./layout";
import { PrimaryButton } from "./components";
import { tr } from "./env";
import { LOG_MAX_FONT_SIZE, LOG_MIN_FONT_SIZE, logFontSize, logManualSize } from "./state";

export type LogTone = "default" | "muted" | "error" | "accent" | "warning";

export type LogSegment = { text: string; tone: LogTone; bold: boolean };

export function logToneClass(tone: LogTone): string {
  if (tone === "error") return "text-destructive";
  if (tone === "accent") return "text-primary";
  if (tone === "warning") return "text-warning";
  if (tone === "muted") return "text-muted-foreground";
  return "text-foreground";
}

export function ansiToneFrom256(index: number): LogTone {
  if (index >= 9 && index <= 15) {
    if (index === 9 || index === 13) return "error";
    if (index === 11 || index === 14) return "accent";
    if (index === 10 || index === 12) return "accent";
    if (index === 15) return "default";
    return "muted";
  }
  if (index >= 196 && index <= 201 || index >= 160 && index <= 195 && index % 36 >= 16) return "error";
  if (index >= 46 && index <= 51 || index >= 82 && index <= 87 || index >= 118 && index <= 123) return "accent";
  if (index >= 226 && index <= 231) return "warning";
  if (index >= 232 && index <= 255) return "muted";
  return "default";
}

export function ansiToneFromRgb(r: number, g: number, b: number): LogTone {
  if (r > 180 && r >= g + 40 && r >= b + 40) return "error";
  if (r > 160 && g > 130 && b < 110) return "warning";
  if (g >= r && g >= b && g > 80) return "accent";
  if (b > r + 30 || (g > 100 && b > 100)) return "accent";
  if (r < 120 && g < 120 && b < 120) return "muted";
  return "default";
}

export function parseTerminalLog(raw: string): LogSegment[] {
  const out: LogSegment[] = [];
  let tone: LogTone = "default";
  let bold = false;
  let lineStart = 0;
  let column = 0;

  const pushText = (text: string) => {
    if (!text) return;
    const last = out[out.length - 1];
    if (last && last.text !== "\n" && last.tone === tone && last.bold === bold) {
      last.text += text;
    } else {
      out.push({ text, tone, bold });
    }
  };

  const applySgr = (params: string) => {
    const parts = params === "" ? [0] : params.split(";").map((part) => (part === "" ? 0 : Number(part)));
    for (let i = 0; i < parts.length; i += 1) {
      const code = Number.isFinite(parts[i]) ? parts[i] : 0;
      if (code === 0) {
        tone = "default";
        bold = false;
      } else if (code === 1) {
        bold = true;
      } else if (code === 2) {
        tone = "muted";
      } else if (code === 22) {
        bold = false;
      } else if (code === 39 || code === 49) {
        tone = "default";
      } else if (code >= 30 && code <= 37) {
        if (code === 31 || code === 35) tone = "error";
        else if (code === 32 || code === 36 || code === 34) tone = "accent";
        else if (code === 33) tone = "warning";
        else if (code === 30) tone = "muted";
        else tone = "default";
      } else if (code >= 90 && code <= 97) {
        if (code === 91 || code === 95) tone = "error";
        else if (code === 92 || code === 96 || code === 94) tone = "accent";
        else if (code === 93) tone = "warning";
        else if (code === 90) tone = "muted";
        else tone = "default";
      } else if (code === 38 && parts[i + 1] === 5) {
        tone = ansiToneFrom256(parts[i + 2] ?? 0);
        i += 2;
      } else if (code === 38 && parts[i + 1] === 2) {
        tone = ansiToneFromRgb(parts[i + 2] ?? 0, parts[i + 3] ?? 0, parts[i + 4] ?? 0);
        i += 4;
      }
    }
  };

  for (let i = 0; i < raw.length; i += 1) {
    const ch = raw[i];
    const code = raw.charCodeAt(i);
    if (ch === "") {
      const next = raw[i + 1];
      if (next === "[") {
        let j = i + 2;
        while (j < raw.length) {
          const c = raw.charCodeAt(j);
          if (c >= 0x40 && c <= 0x7e) break;
          j += 1;
        }
        const final = raw[j] ?? "";
        const params = raw.slice(i + 2, j);
        if (final === "m") applySgr(params);
        i = j;
      } else if (next === "]") {
        let j = i + 2;
        while (j < raw.length) {
          if (raw.charCodeAt(j) === 0x07) break;
          if (raw[j] === "" && raw[j + 1] === "\\") {
            j += 1;
            break;
          }
          j += 1;
        }
        i = j;
      } else if (next === "(" || next === ")" || next === "#" || next === "%") {
        i += 2;
      } else if (next !== undefined) {
        i += 1;
      }
      continue;
    }
    if (ch === "\r") {
      if (raw[i + 1] === "\n") continue;
      while (out.length > lineStart) out.pop();
      column = 0;
      continue;
    }
    if (ch === "\n") {
      out.push({ text: "\n", tone: "default", bold: false });
      lineStart = out.length;
      column = 0;
      continue;
    }
    if (ch === "\b") {
      if (out.length > lineStart) {
        const last = out[out.length - 1];
        if (last.text.length > 1) last.text = last.text.slice(0, -1);
        else out.pop();
        column = Math.max(0, column - 1);
      }
      continue;
    }
    if (ch === "\t") {
      const spaces = 8 - (column % 8);
      pushText(" ".repeat(spaces));
      column += spaces;
      continue;
    }
    if (code < 0x20 || code === 0x7f) continue;
    pushText(ch);
    column += 1;
  }
  return out;
}

export function splitLogLines(segments: LogSegment[]): LogSegment[][] {
  const lines: LogSegment[][] = [[]];
  for (const segment of segments) {
    if (segment.text === "\n") {
      lines.push([]);
      continue;
    }
    const parts = segment.text.split("\n");
    parts.forEach((part, index) => {
      if (index > 0) lines.push([]);
      if (part) lines[lines.length - 1].push({ ...segment, text: part });
    });
  }
  return lines;
}

export function logLineText(line: LogSegment[]): string {
  return line.map((segment) => segment.text).join("");
}

export function renderLogLineSpans(line: LogSegment[]) {
  return line.map((segment) => (
    <Text class={logToneClass(segment.tone)} style={{ fontWeight: segment.bold ? "700" : "400" }}>
      {segment.text}
    </Text>
  ));
}

export function isQrLine(line: LogSegment[]): boolean {
  const text = logLineText(line);
  const blocks = (text.match(/[█▀▄]/g) ?? []).length;
  return blocks >= 1 && text.trim().length >= 8;
}

export function qrFittedFontSize(lines: LogSegment[][], baseSize: number): number {
  const qrWidths = lines.filter(isQrLine).map((line) => logLineText(line).length);
  if (qrWidths.length === 0) return baseSize;
  const maxColumns = Math.max(...qrWidths, 1);
  const fitted = Math.floor((200 / (maxColumns * 0.62)) * 10) / 10;
  return Math.max(4.5, Math.min(baseSize, fitted));
}

let terminalCache: { raw: string; baseSize: number; autoFitQr: boolean; result: any } | null = null;

export function renderTerminalLog(raw: string, baseSize: number, autoFitQr: boolean) {
  if (terminalCache && terminalCache.raw === raw && terminalCache.baseSize === baseSize && terminalCache.autoFitQr === autoFitQr) {
    return terminalCache.result;
  }
  const lines = splitLogLines(parseTerminalLog(raw));
  const fontSize = autoFitQr && raw.length <= 60000 ? qrFittedFontSize(lines, baseSize) : baseSize;
  const lineHeight = Math.round(fontSize * 1.5 * 10) / 10;
  const groups: { kind: "text" | "qr"; lines: LogSegment[][] }[] = [];
  for (const line of lines) {
    const kind = isQrLine(line) ? "qr" : "text";
    const last = groups[groups.length - 1];
    if (last && last.kind === kind) last.lines.push(line);
    else groups.push({ kind, lines: [line] });
  }
  const result = (
    <View selectable style={{ gap: 0, paddingLeft: 12, paddingRight: 12, paddingTop: 10, paddingBottom: 10 }}>
      {groups.map((group) => {
        if (group.kind === "text") {
          return group.lines.map((line) => (
            <Text
              class="text-foreground whitespace-nowrap"
              style={{ fontSize, lineHeight, fontFamily: "Menlo" }}
            >
              {renderLogLineSpans(line)}
            </Text>
          ));
        }
        const qrLineHeight = Math.round(fontSize * 10) / 10;
        return (
          <View
            testID="log-qr"
            class="rounded-lg"
            style={{ backgroundColor: "#000000", paddingLeft: 8, paddingRight: 8, paddingTop: 6, paddingBottom: 6, marginTop: 6, marginBottom: 6, alignSelf: "flex-start" }}
          >
            {group.lines.map((line) => (
              <Text
                class="whitespace-nowrap"
                style={{ color: "#FFFFFF", fontSize, lineHeight: qrLineHeight, fontFamily: "Menlo" }}
              >
                {logLineText(line)}
              </Text>
            ))}
          </View>
        );
      })}
    </View>
  );
  terminalCache = { raw, baseSize, autoFitQr, result };
  return result;
}

export function LogOutput(props: { text: string }) {
  return (
    <View style={{ gap: !adaptiveLayout().isTouch ? 8 : 0 }}>
      {!adaptiveLayout().isTouch ? (
        <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "flex-end", gap: 6 }}>
          <Text class="text-muted-foreground" style={{ fontSize: textSize(12) }}>
            {tr("日志字号", "Log size")}
          </Text>
          <PrimaryButton
            testID="log-font-smaller"
            compact
            label="A−"
            onPress={() => {
              logManualSize.set(true);
              logFontSize.update((size) => Math.max(LOG_MIN_FONT_SIZE, size - 1));
            }}
            disabled={logFontSize() <= LOG_MIN_FONT_SIZE}
          />
          <Text testID="log-font-value" class="text-foreground" style={{ fontSize: textSize(13), fontWeight: "600", minWidth: 28, textAlign: "center" }}>
            {logFontSize()}
          </Text>
          <PrimaryButton
            testID="log-font-larger"
            compact
            label="A+"
            onPress={() => {
              logManualSize.set(true);
              logFontSize.update((size) => Math.min(LOG_MAX_FONT_SIZE, size + 1));
            }}
            disabled={logFontSize() >= LOG_MAX_FONT_SIZE}
          />
        </View>
      ) : null}
      <Scroll
        testID="log-scroll"
        zoomable
        minimumZoomScale={0.5}
        maximumZoomScale={4}
        bouncesZoom
        scrollbar
        class="rounded-xl border border-border bg-muted"
        style={{ height: 260, width: "100%", maxWidth: "100%" }}
        contentStyle={{ padding: 0 }}
      >
        {renderTerminalLog(props.text, logFontSize(), !logManualSize())}
      </Scroll>
    </View>
  );
}

