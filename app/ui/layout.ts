import { computed, keyboardFrame, platform, safeArea, windowSize } from "nsh";

/**
 * One adaptive layout system for every EasyNet host.
 *
 * Decisions are based on the actual window (size class, height class, idiom,
 * pointer/touch) rather than on a platform name. That keeps phones, tablets,
 * PICO's 2D panel, macOS/Linux/Windows windows, and future tvOS/watchOS
 * surfaces on the same rules, while leaving room for platform-specific skin
 * (for example Android elevation).
 */
export const BREAKPOINTS = {
  medium: 600,
  expanded: 820,
  large: 1200,
  wide: 1400,
} as const;

export const SPACING = {
  xs: 4,
  sm: 8,
  md: 12,
  lg: 16,
  xl: 20,
  xxl: 24,
  xxxl: 32,
  tv: 48,
} as const;

export type WidthClass = "compact" | "medium" | "expanded" | "large";
export type HeightClass = "short" | "regular" | "tall";
export type Orientation = "portrait" | "landscape";
export type DeviceIdiom = "phone" | "tablet" | "desktop" | "tv" | "watch" | "terminal" | "other";
export type ShellMode = "floating-tabs" | "top-tabs" | "sidebar" | "tv-tabs" | "watch";

export interface ViewportInput {
  width: number;
  height: number;
  idiom: DeviceIdiom;
  desktop: boolean;
  catalyst?: boolean;
}

export interface AdaptiveLayout {
  width: number;
  height: number;
  widthClass: WidthClass;
  heightClass: HeightClass;
  orientation: Orientation;
  idiom: DeviceIdiom;
  shell: ShellMode;
  isDesktop: boolean;
  isTouch: boolean;
  isTV: boolean;
  isWatch: boolean;
  textScale: number;
  sidebarWidth: number;
  pagePadding: number;
  pagePaddingTop: number;
  pagePaddingBottom: number;
  gap: number;
  contentMaxWidth: number;
  contentWidth: number;
  split: boolean;
  sideWidth: number;
  listWidth: number;
  compactForm: boolean;
  topBarMaxWidth: number;
  floatingTabMaxWidth: number;
  radiusCard: number;
  radiusControl: number;
  controlHeight: number;
  controlPaddingY: number;
  rowMinHeight: number;
  rowPaddingY: number;
  cardPadding: number;
  cardGap: number;
  fieldGap: number;
  switchRowHeight: number;
  switchCardWidth: number;
  inputFont: number;
  buttonFont: number;
  largeButtonFont: number;
  bodyFont: number;
  secondaryFont: number;
  sectionTitleFont: number;
  prominentTitleFont: number;
  navFont: number;
}

function normalizeIdiom(rawIdiom: string, rawName: string, desktop: boolean): DeviceIdiom {
  const idiom = rawIdiom.toLowerCase();
  const name = rawName.toLowerCase();
  if (idiom.includes("watch") || name.includes("watch")) return "watch";
  if (idiom === "tv" || idiom.includes("television") || idiom.includes("androidtv") || name.includes("tvos")) return "tv";
  if (idiom === "terminal" || idiom === "tui") return "terminal";
  if (desktop) return "desktop";
  if (idiom === "pad" || idiom === "tablet" || idiom === "mac") return "tablet";
  if (idiom === "phone") return "phone";
  return "other";
}

/** Pure classification, exported so layout decisions can be documented and tested. */
export function computeAdaptiveLayout(input: ViewportInput): AdaptiveLayout {
  const width = Math.max(0, input.width);
  const height = Math.max(0, input.height);
  const widthClass: WidthClass =
    width >= BREAKPOINTS.large ? "large" :
    width >= BREAKPOINTS.expanded ? "expanded" :
    width >= BREAKPOINTS.medium ? "medium" : "compact";
  const heightClass: HeightClass = height < 480 ? "short" : height >= 840 ? "tall" : "regular";
  const orientation: Orientation = width > height ? "landscape" : "portrait";
  const idiom = input.idiom;
  const isDesktop = input.desktop;
  const isTV = idiom === "tv";
  const isWatch = idiom === "watch";
  const isTouch = !isDesktop && !isTV && idiom !== "terminal";

  let shell: ShellMode;
  if (isWatch) shell = "watch";
  else if (isTV) shell = "tv-tabs";
  else if (width >= BREAKPOINTS.expanded && height >= 560) shell = "sidebar";
  else if (isDesktop || width >= BREAKPOINTS.medium || (orientation === "landscape" && heightClass === "short")) shell = "top-tabs";
  else shell = "floating-tabs";

  const textScale = isTV ? 1.25 : 1;

  const sidebarWidth = shell === "sidebar" ? Math.round(Math.min(232, Math.max(196, width * 0.2))) : 0;
  const pagePadding = isWatch ? SPACING.sm : isTV ? SPACING.tv :
    shell === "sidebar" ? (width >= BREAKPOINTS.wide ? SPACING.xxxl : SPACING.xxl) :
    shell === "top-tabs" ? (widthClass === "compact" ? SPACING.lg : widthClass === "medium" ? SPACING.xl : 28) : SPACING.lg;
  const pagePaddingTop = isWatch ? SPACING.sm : isTV ? SPACING.xxxl : shell === "sidebar" ? SPACING.xl : shell === "top-tabs" ? SPACING.md : SPACING.sm;
  const pagePaddingBottom = isWatch ? 10 : isTV ? SPACING.tv : shell === "sidebar" ? SPACING.xxxl : shell === "floating-tabs" ? SPACING.xxl : SPACING.xl;
  const gap = isWatch ? SPACING.sm : isTV ? SPACING.xxl : shell === "sidebar" ? SPACING.lg : SPACING.md;
  const contentMaxWidth = isWatch ? width : isTV ? 1440 :
    shell === "sidebar" ? (isDesktop ? 1120 : 1180) :
    widthClass === "compact" ? width : 840;
  const availableWidth = Math.max(0, Math.min(contentMaxWidth, width - sidebarWidth));
  const contentWidth = Math.max(0, availableWidth - pagePadding * 2);
  const split = !isWatch && heightClass !== "short" && contentWidth >= 860;
  const sideWidth = Math.round(Math.min(380, Math.max(300, contentWidth * 0.34)));
  const listWidth = Math.round(Math.min(360, Math.max(280, contentWidth * 0.32)));
  const compactForm = contentWidth < 600;

  const controlHeight = isWatch ? 40 : isTV ? 60 : isTouch ? 44 : 38;
  const rowMinHeight = isWatch ? 44 : isTV ? 64 : isTouch ? 52 : 48;
  const cardPadding = isWatch ? SPACING.md : isTV ? SPACING.xxl : isTouch ? SPACING.lg : 14;
  const cardGap = isWatch ? SPACING.sm : isTV ? SPACING.lg : SPACING.md;
  const pageFontBase = isTouch ? 15 : 14;

  return {
    width,
    height,
    widthClass,
    heightClass,
    orientation,
    idiom,
    shell,
    isDesktop,
    isTouch,
    isTV,
    isWatch,
    textScale,
    sidebarWidth,
    pagePadding,
    pagePaddingTop,
    pagePaddingBottom,
    gap,
    contentMaxWidth,
    contentWidth,
    split,
    sideWidth,
    listWidth,
    compactForm,
    topBarMaxWidth: isWatch ? width : isTV ? 1200 : 760,
    floatingTabMaxWidth: isWatch ? Math.max(180, width - 16) : 360,
    radiusCard: 16,
    radiusControl: 12,
    controlHeight,
    controlPaddingY: isTV ? 12 : isWatch ? 8 : isTouch ? 8 : 6,
    rowMinHeight,
    rowPaddingY: isTV ? 18 : isWatch ? 10 : 12,
    cardPadding,
    cardGap,
    fieldGap: isWatch ? 6 : isTV ? 12 : 8,
    switchRowHeight: isWatch ? 68 : isTV ? 112 : 82,
    switchCardWidth: isWatch ? Math.max(120, width - 32) : isTV ? 200 : 158,
    inputFont: pageFontBase,
    buttonFont: pageFontBase,
    largeButtonFont: pageFontBase + 1,
    bodyFont: pageFontBase,
    secondaryFont: pageFontBase - 1,
    sectionTitleFont: isTV ? 17 : 16,
    prominentTitleFont: isTV ? 20 : 19,
    navFont: pageFontBase,
  };
}

const layoutState = computed<AdaptiveLayout>(() => {
  const raw = platform as unknown as { idiom?: string; name?: string };
  return computeAdaptiveLayout({
    width: windowSize().width,
    height: windowSize().height,
    idiom: normalizeIdiom(raw.idiom ?? "", raw.name ?? "", platform.desktop),
    desktop: platform.desktop,
    catalyst: platform.catalyst,
  });
});

export function adaptiveLayout(): AdaptiveLayout {
  return layoutState();
}

/** Scale a base type size for distance (TV); user Dynamic Type stays intact. */
export function textSize(base: number): number {
  const scaled = base * layoutState().textScale;
  return Math.round(scaled * 100) / 100;
}

/** Single owner of safe-area and keyboard insets at the app root. */
export function safeAreaPadding() {
  const safe = safeArea();
  const keyboard = keyboardFrame().height;
  return {
    paddingTop: Math.max(0, safe.top ?? 0),
    paddingRight: Math.max(0, safe.right ?? 0),
    paddingBottom: Math.max(0, safe.bottom ?? 0, keyboard ?? 0),
    paddingLeft: Math.max(0, safe.left ?? 0),
  };
}

export function formLayoutRow() {
  const layout = adaptiveLayout();
  const compact = layout.compactForm;
  return {
    flexDirection: compact ? ("column" as const) : ("row" as const),
    gap: layout.fieldGap,
    alignItems: compact ? ("stretch" as const) : ("flex-end" as const),
    flexWrap: compact ? ("nowrap" as const) : ("wrap" as const),
  };
}
