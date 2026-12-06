import type { CoWorkerModelChoice, HarnessItem } from "./appState";
import {
  DEFAULT_REASONING_EFFORT,
  REASONING_EFFORT_OPTIONS,
  ReasoningEffort,
  SpeedTier,
} from "./gatewayApi";

export const EFFORT_STOPS = REASONING_EFFORT_OPTIONS;
export const EFFORT_THUMB_SIZE = 18;
export const EFFORT_DETENT_SIZE = 6;

export type EffortEngineKind =
  | "eigna"
  | "claude-code"
  | "anthropic"
  | "codex"
  | "openai"
  | "google-gemini"
  | "gemini-cli"
  | "antigravity"
  | "openrouter"
  | "cursor"
  | "opencode"
  | "ollama"
  | "lmstudio"
  | "privatemode"
  | "openai-compatible"
  | "custom";

export const ALL_EFFORT_ENGINE_KINDS: readonly EffortEngineKind[] = [
  "eigna",
  "claude-code",
  "anthropic",
  "codex",
  "openai",
  "google-gemini",
  "gemini-cli",
  "antigravity",
  "openrouter",
  "cursor",
  "opencode",
  "ollama",
  "lmstudio",
  "privatemode",
  "openai-compatible",
  "custom",
];

export interface HarnessEffortPalette {
  primary: string;
  highlight: string;
  glow: string;
  badgeBg: string;
  badgeInk: string;
}

export interface EffortAnimProfile {
  fillAlpha: number;
  shimmerPeriodMs: number | null;
  shimmerAlpha: number;
  glowAlpha: number;
  trackHeightPx: number;
}

export type SpeedSupport =
  | { kind: "none" }
  | { kind: "selectable"; tiers: readonly SpeedTier[] }
  | { kind: "always_ultrafast_dedicated" };

const EFFORT_RANK: Record<ReasoningEffort, number> = {
  none: 0,
  low: 1,
  medium: 2,
  high: 3,
  xhigh: 4,
  max: 5,
  ultra: 6,
};

const SPEED_RANK: Record<SpeedTier, number> = {
  standard: 0,
  fast: 1,
  ultrafast: 2,
};

const DEFAULT_EIGNA_STOPS: readonly ReasoningEffort[] = [
  "low",
  "medium",
  "high",
];

function parseHexRgb(hex: string): [number, number, number] {
  const clean = hex.replace(/^#/, "");
  const value = Number.parseInt(clean, 16);
  if (clean.length !== 6 || Number.isNaN(value)) {
    return [56, 178, 172];
  }
  return [(value >> 16) & 0xff, (value >> 8) & 0xff, value & 0xff];
}

export function hexWithAlpha(hex: string, alpha: number): string {
  const [r, g, b] = parseHexRgb(hex);
  const clamped = Math.max(0, Math.min(1, alpha));
  const rounded = Math.round(clamped * 1000) / 1000;
  return `rgba(${r}, ${g}, ${b}, ${rounded})`;
}

function blendHex(fromHex: string, toHex: string, t: number): string {
  const clamped = Math.max(0, Math.min(1, t));
  const [fr, fg, fb] = parseHexRgb(fromHex);
  const [tr, tg, tb] = parseHexRgb(toHex);
  const r = Math.round(fr + (tr - fr) * clamped);
  const g = Math.round(fg + (tg - fg) * clamped);
  const b = Math.round(fb + (tb - fb) * clamped);
  const toByte = (n: number) => n.toString(16).padStart(2, "0").toUpperCase();
  return `#${toByte(r)}${toByte(g)}${toByte(b)}`;
}

function hexLuminance(hex: string): number {
  const [r, g, b] = parseHexRgb(hex);
  return (0.299 * r + 0.587 * g + 0.114 * b) / 255;
}

export function isDarkObsidianPalette(
  palette: HarnessEffortPalette,
  isDark: boolean
): boolean {
  return isDark && hexLuminance(palette.primary) < 0.2;
}

export function effortAccentColor(
  palette: HarnessEffortPalette,
  isDark: boolean
): string {
  return isDarkObsidianPalette(palette, isDark)
    ? palette.highlight
    : palette.primary;
}

export function isLightPrimaryPalette(palette: HarnessEffortPalette): boolean {
  return hexLuminance(palette.primary) > 0.85;
}

/**
 * Resolves the canonical harness brand palette matching Desktop GPUI `harness_effort_palette`.
 * Any `grok` / `grok-build` model or Cursor harness resolves to the Black / Graphite palette.
 */
export function harnessEffortPalette(
  engineKind: string,
  isDark: boolean,
  modelId?: string
): HarnessEffortPalette {
  const normalized = engineKind
    .trim()
    .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
    .toLowerCase()
    .replace(/[_\s]+/g, "-");

  const isGrokModel = (modelId ?? "").toLowerCase().includes("grok");

  // Eigna: Pure Black & White (crisp white in Dark mode, pure ink black in Light mode).
  if (!isGrokModel && (normalized === "eigna" || normalized === "mcp")) {
    if (isDark) {
      return {
        primary: "#F4F5F7",
        highlight: "#FFFFFF",
        glow: hexWithAlpha("#FFFFFF", 0.36),
        badgeBg: hexWithAlpha("#F4F5F7", 0.14),
        badgeInk: "#FFFFFF",
      };
    }
    return {
      primary: "#0D0E10",
      highlight: "#6B7280",
      glow: hexWithAlpha("#0D0E10", 0.28),
      badgeBg: hexWithAlpha("#0D0E10", 0.1),
      badgeInk: "#0D0E10",
    };
  }

  // Cursor / Grok: Black in Light mode, sleek Obsidian Graphite + silver-white highlight in Dark mode.
  if (isGrokModel || normalized === "cursor" || normalized.includes("grok")) {
    if (isDark) {
      return {
        primary: "#1E2026",
        highlight: "#D4D7DD",
        glow: hexWithAlpha("#D4D7DD", 0.3),
        badgeBg: hexWithAlpha("#D4D7DD", 0.12),
        badgeInk: "#E5E7EB",
      };
    }
    return {
      primary: "#0D0E10",
      highlight: "#D4D7DD",
      glow: hexWithAlpha("#0D0E10", 0.28),
      badgeBg: hexWithAlpha("#0D0E10", 0.1),
      badgeInk: "#0D0E10",
    };
  }

  let darkHex: string;
  let lightHex: string;
  let highlight: string;

  switch (normalized) {
    case "claude-code":
    case "anthropic":
    case "claude":
    case "bars":
      darkHex = "#D97757";
      lightHex = "#C96442";
      highlight = "#F5B097";
      break;
    case "codex":
    case "openai":
    case "open-ai":
    case "burst":
      darkHex = "#10A37F";
      lightHex = "#0E8F6F";
      highlight = "#6EE7C8";
      break;
    case "google-gemini":
    case "gemini-cli":
    case "gemini":
    case "star":
      darkHex = "#4E8CFF";
      lightHex = "#2563EB";
      highlight = "#9CC0FF";
      break;
    case "antigravity":
    case "agy":
      darkHex = "#3B82F6";
      lightHex = "#2563EB";
      highlight = "#93C5FD";
      break;
    case "openrouter":
    case "open-router":
    case "routes":
      darkHex = "#7C5CFC";
      lightHex = "#6441F5";
      highlight = "#B4A2FF";
      break;
    case "opencode":
    case "open-code":
      darkHex = "#F59E0B";
      lightHex = "#D97706";
      highlight = "#FCD34D";
      break;
    case "ollama":
    case "lmstudio":
    case "lm-studio":
    case "privatemode":
    case "openai-compatible":
    case "open-ai-compatible":
    case "custom":
    case "local":
    case "studio":
    case "relay":
    default:
      darkHex = "#38BDF8";
      lightHex = "#0284C7";
      highlight = "#93DEFD";
      break;
  }

  const primary = isDark ? darkHex : lightHex;
  const glow = hexWithAlpha(primary, isDark ? 0.45 : 0.3);
  const badgeBg = hexWithAlpha(primary, isDark ? 0.16 : 0.12);
  const badgeInk = isDark
    ? blendHex(primary, highlight, 0.28)
    : blendHex(primary, "#0D0E10", 0.14);

  return {
    primary,
    highlight,
    glow,
    badgeBg,
    badgeInk,
  };
}

/**
 * Splits an Antigravity suffixed model ID (`gemini-4-neon-xhigh`) into its base model and effort.
 */
export function splitAntigravityModelEffortSuffix(
  modelId: string
): { baseModel: string; effort: ReasoningEffort | null } {
  const trimmed = modelId.trim();
  if (!trimmed) return { baseModel: "", effort: null };
  const lower = trimmed.toLowerCase();
  const suffixes: ReadonlyArray<[string, ReasoningEffort]> = [
    ["-xhigh", "xhigh"],
    ["-ultra", "ultra"],
    ["-medium", "medium"],
    ["-high", "high"],
    ["-low", "low"],
    ["-max", "max"],
  ];
  for (const [suffix, effort] of suffixes) {
    if (lower.endsWith(suffix) && trimmed.length > suffix.length) {
      return {
        baseModel: trimmed.slice(0, trimmed.length - suffix.length),
        effort,
      };
    }
  }
  return { baseModel: trimmed, effort: null };
}

export function normalizeAntigravityBaseModel(modelId: string): string {
  return splitAntigravityModelEffortSuffix(modelId).baseModel;
}

/**
 * Collapses suffixed Antigravity variants (`gemini-4-neon-{low,medium,high,xhigh}` -> `gemini-4-neon`)
 * preserving first-seen order and keeping non-suffixed orchestrator models intact.
 */
export function deduplicateAntigravityModels(
  rawModels: readonly string[]
): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const raw of rawModels) {
    const base = normalizeAntigravityBaseModel(raw);
    if (base && !seen.has(base)) {
      seen.add(base);
      out.push(base);
    }
  }
  return out;
}

/**
 * Resolves the exact supported reasoning effort stops for `(engineKind, modelId)` matching
 * Desktop GPUI `supported_efforts_for`. Zero harnesses expose an `"Off"` (`"none"`) stop.
 */
export function supportedEffortsFor(
  engineKind: EffortEngineKind | string,
  modelId = ""
): ReasoningEffort[] {
  const normalized = engineKind
    .trim()
    .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
    .toLowerCase()
    .replace(/[_\s]+/g, "-");
  const model = modelId.trim().toLowerCase();

  switch (normalized) {
    case "claude-code":
      return ["low", "medium", "high", "xhigh", "max"];
    case "codex":
      if (
        model === "gpt-reserve" ||
        model.includes("luna") ||
        model === "codex-auto-review"
      ) {
        return ["low", "medium", "high", "xhigh", "max"];
      }
      return ["low", "medium", "high", "xhigh", "max", "ultra"];
    case "antigravity":
    case "agy": {
      const base = normalizeAntigravityBaseModel(modelId).toLowerCase();
      if (base.startsWith("gemini-4-carbon") || base.startsWith("claude-")) {
        return ["low", "medium", "high"];
      }
      return ["low", "medium", "high", "xhigh"];
    }
    case "opencode":
    case "open-code":
    case "anthropic":
      return ["low", "medium", "high", "max"];
    case "openai":
    case "open-ai":
      return ["low", "medium", "high", "xhigh"];
    case "eigna":
    default:
      return ["low", "medium", "high"];
  }
}

export function clampEffortToStops(
  effort: ReasoningEffort,
  stops: readonly ReasoningEffort[]
): ReasoningEffort {
  if (stops.length === 0) return DEFAULT_REASONING_EFFORT;
  if (stops.includes(effort)) return effort;
  const target = EFFORT_RANK[effort] ?? 0;
  let best = stops[0];
  let bestDist = Math.abs(EFFORT_RANK[best] - target);
  for (const stop of stops.slice(1)) {
    const dist = Math.abs(EFFORT_RANK[stop] - target);
    if (dist < bestDist || (dist === bestDist && EFFORT_RANK[stop] < EFFORT_RANK[best])) {
      best = stop;
      bestDist = dist;
    }
  }
  return best;
}

export function clampEffortFor(
  effort: ReasoningEffort,
  engineKind: EffortEngineKind | string,
  modelId = ""
): ReasoningEffort {
  return clampEffortToStops(effort, supportedEffortsFor(engineKind, modelId));
}

/**
 * Resolves per-model inference speed tier capabilities matching Desktop GPUI `supported_speed_tiers_for`.
 */
export function supportedSpeedTiersFor(
  engineKind: EffortEngineKind | string,
  modelId = ""
): SpeedSupport {
  const normalized = engineKind
    .trim()
    .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
    .toLowerCase()
    .replace(/[_\s]+/g, "-");
  const model = modelId.trim().toLowerCase();

  if (normalized === "eigna" || normalized === "mcp") {
    return { kind: "always_ultrafast_dedicated" };
  }
  if (normalized === "codex") {
    if (!model || model === "gpt-6.2-sol") {
      return { kind: "selectable", tiers: ["standard", "fast", "ultrafast"] };
    }
    if (
      model === "gpt-6.2-astra" ||
      model === "gpt-6.1-terra" ||
      model === "gpt-reserve" ||
      model === "gpt-6.1-sol" ||
      model === "gpt-6-astra" ||
      model === "gpt-6-sol" ||
      model === "gpt-5.6-sol" ||
      model === "gpt-5.6-terra" ||
      model === "codex-auto-review"
    ) {
      return { kind: "selectable", tiers: ["standard", "fast"] };
    }
    return { kind: "none" };
  }
  return { kind: "none" };
}

export function clampSpeedTierToSupport(
  tier: SpeedTier,
  support: SpeedSupport
): SpeedTier {
  if (support.kind === "always_ultrafast_dedicated") return "ultrafast";
  if (support.kind === "none" || support.tiers.length === 0) return "standard";
  if (support.tiers.includes(tier)) return tier;
  const target = SPEED_RANK[tier];
  let best = support.tiers[0];
  let bestDist = Math.abs(SPEED_RANK[best] - target);
  for (const candidate of support.tiers.slice(1)) {
    const dist = Math.abs(SPEED_RANK[candidate] - target);
    if (
      dist < bestDist ||
      (dist === bestDist && SPEED_RANK[candidate] < SPEED_RANK[best])
    ) {
      best = candidate;
      bestDist = dist;
    }
  }
  return best;
}

export function clampSpeedTierFor(
  tier: SpeedTier,
  engineKind: EffortEngineKind | string,
  modelId = ""
): SpeedTier {
  return clampSpeedTierToSupport(tier, supportedSpeedTiersFor(engineKind, modelId));
}

/**
 * Resolves the canonical EffortEngineKind for the active model/harness selection on mobile.
 */
export function resolveEffortEngineKind(
  choice: CoWorkerModelChoice,
  harnesses: readonly HarnessItem[]
): EffortEngineKind {
  if (
    choice.kind === "eigna" ||
    choice.kind === "auto" ||
    choice.kind === "markets_mcp"
  ) {
    return "eigna";
  }

  const matched = harnesses.find((h) => h.id === choice.harnessId);
  const hint =
    `${matched?.providerId ?? ""} ${matched?.id ?? ""} ${matched?.name ?? ""} ${choice.harnessId} ${choice.label}`.toLowerCase();

  if (hint.includes("antigravity") || /\bagy\b/.test(hint)) {
    return "antigravity";
  }
  if (hint.includes("claude-code") || hint.includes("claude code")) {
    return "claude-code";
  }
  if (hint.includes("anthropic") || hint.includes("claude")) {
    return "anthropic";
  }
  if (hint.includes("codex")) {
    return "codex";
  }
  if (hint.includes("openai-compatible")) {
    return "openai-compatible";
  }
  if (hint.includes("openai")) {
    return "openai";
  }
  if (hint.includes("gemini-cli") || hint.includes("gemini cli")) {
    return "gemini-cli";
  }
  if (hint.includes("google-gemini") || hint.includes("gemini")) {
    return "google-gemini";
  }
  if (hint.includes("openrouter") || hint.includes("open-router")) {
    return "openrouter";
  }
  if (hint.includes("cursor")) {
    return "cursor";
  }
  if (hint.includes("opencode") || hint.includes("open-code")) {
    return "opencode";
  }
  if (hint.includes("privatemode") || hint.includes("private-mode")) {
    return "privatemode";
  }
  if (hint.includes("ollama")) {
    return "ollama";
  }
  if (hint.includes("lmstudio") || hint.includes("lm studio")) {
    return "lmstudio";
  }
  if (hint.includes("eigna")) {
    return "eigna";
  }

  switch (matched?.kind) {
    case "eigna":
    case "mcp":
      return "eigna";
    case "bars":
      return "anthropic";
    case "burst":
      return "openai";
    case "star":
      return "google-gemini";
    case "routes":
      return "openrouter";
    case "local":
      return "ollama";
    case "studio":
      return "lmstudio";
    default:
      return "custom";
  }
}

export function resolveActiveModelId(
  choice: CoWorkerModelChoice,
  harnesses: readonly HarnessItem[]
): string {
  if (choice.kind === "eigna") return choice.modelId;
  if (choice.kind === "harness") {
    if (choice.modelId?.trim()) return choice.modelId.trim();
    const matched = harnesses.find((h) => h.id === choice.harnessId);
    if (matched?.selectedModel?.trim()) return matched.selectedModel.trim();
    if (matched?.discoveredModels?.[0]?.trim()) {
      return matched.discoveredModels[0].trim();
    }
    return "";
  }
  return "eigna-base";
}

/**
 * Progressive 7-level animation profile matching Desktop GPUI `effort_animation_profile`.
 */
export function effortAnimationProfile(
  effort: ReasoningEffort
): EffortAnimProfile {
  switch (effort) {
    case "none":
      return {
        fillAlpha: 0,
        shimmerPeriodMs: null,
        shimmerAlpha: 0,
        glowAlpha: 0,
        trackHeightPx: 6,
      };
    case "low":
      return {
        fillAlpha: 0.6,
        shimmerPeriodMs: 2600,
        shimmerAlpha: 0.24,
        glowAlpha: 0.14,
        trackHeightPx: 6,
      };
    case "medium":
      return {
        fillAlpha: 0.78,
        shimmerPeriodMs: 1850,
        shimmerAlpha: 0.38,
        glowAlpha: 0.26,
        trackHeightPx: 6.5,
      };
    case "high":
      return {
        fillAlpha: 0.92,
        shimmerPeriodMs: 1250,
        shimmerAlpha: 0.54,
        glowAlpha: 0.42,
        trackHeightPx: 7.5,
      };
    case "xhigh":
      return {
        fillAlpha: 0.96,
        shimmerPeriodMs: 920,
        shimmerAlpha: 0.66,
        glowAlpha: 0.54,
        trackHeightPx: 8,
      };
    case "max":
      return {
        fillAlpha: 1,
        shimmerPeriodMs: 740,
        shimmerAlpha: 0.76,
        glowAlpha: 0.66,
        trackHeightPx: 8.5,
      };
    case "ultra":
      return {
        fillAlpha: 1,
        shimmerPeriodMs: 580,
        shimmerAlpha: 0.86,
        glowAlpha: 0.78,
        trackHeightPx: 9,
      };
  }
}

export function effortIntensityFactor(effort: ReasoningEffort): number {
  switch (effort) {
    case "none":
      return 0;
    case "low":
      return 0.22;
    case "medium":
      return 0.44;
    case "high":
      return 0.66;
    case "xhigh":
      return 0.8;
    case "max":
      return 0.92;
    case "ultra":
      return 1;
  }
}

/**
 * Horizontal left offset (px) for the luminous shimmer ribbon inside a filled bar:
 * starts off the left edge (`-shimmerWidth`) at `delta = 0` and exits past the right edge
 * (`fillWidth + shimmerWidth`) at `delta = 1`.
 */
export function shimmerOffsetPx(
  fillWidth: number,
  shimmerWidth: number,
  delta: number
): number {
  const t = Math.max(0, Math.min(1, delta));
  const safeFill = Math.max(0, fillWidth);
  const safeShimmer = Math.max(0, shimmerWidth);
  return -safeShimmer + (safeFill + 2 * safeShimmer) * t;
}

/**
 * Normalized stop position (`0..=1`) along any dynamic N-stop rail (3..6 stops).
 */
export function effortNormalizedPosition(
  effort: ReasoningEffort,
  stops: readonly ReasoningEffort[] = DEFAULT_EIGNA_STOPS
): number {
  if (stops.length <= 1) return 0;
  const effective = clampEffortToStops(effort, stops);
  const idx = stops.indexOf(effective);
  if (idx <= 0) return 0;
  return idx / (stops.length - 1);
}

/**
 * Resolves the nearest ReasoningEffort stop for a horizontal touch offset `x`
 * inside a measured rail of width `trackWidth` for the active `stops`.
 */
export function effortFromTrackX(
  x: number,
  trackWidth: number,
  stops: readonly ReasoningEffort[] = DEFAULT_EIGNA_STOPS
): ReasoningEffort {
  if (stops.length === 0) return DEFAULT_REASONING_EFFORT;
  if (!Number.isFinite(trackWidth) || trackWidth <= 0 || stops.length === 1) {
    return stops[0];
  }
  const usable = Math.max(1, trackWidth - EFFORT_THUMB_SIZE);
  const clamped = Math.max(0, Math.min(usable, x - EFFORT_THUMB_SIZE / 2));
  const ratio = clamped / usable;
  const idx = Math.round(ratio * (stops.length - 1));
  return stops[Math.max(0, Math.min(stops.length - 1, idx))];
}

/**
 * Returns the next or previous effort stop for VoiceOver / TalkBack adjustable actions.
 */
export function stepReasoningEffort(
  current: ReasoningEffort,
  direction: "increment" | "decrement",
  stops: readonly ReasoningEffort[] = DEFAULT_EIGNA_STOPS
): ReasoningEffort {
  if (stops.length === 0) return DEFAULT_REASONING_EFFORT;
  const effective = clampEffortToStops(current, stops);
  const idx = Math.max(0, stops.indexOf(effective));
  const nextIdx =
    direction === "increment"
      ? Math.min(stops.length - 1, idx + 1)
      : Math.max(0, idx - 1);
  return stops[nextIdx];
}

/**
 * Pixel left offset of the gliding circular thumb along a measured rail width.
 */
export function effortThumbOffset(position: number, trackWidth: number): number {
  const clamped = Math.max(0, Math.min(1, position));
  const travel = Math.max(0, trackWidth - EFFORT_THUMB_SIZE);
  return clamped * travel;
}

/**
 * Pixel left offset of a stop detent circle centered under the thumb resting at `position`.
 */
export function effortDetentLeft(position: number, trackWidth: number): number {
  const clamped = Math.max(0, Math.min(1, position));
  const travel = Math.max(0, trackWidth - EFFORT_THUMB_SIZE);
  const center = EFFORT_THUMB_SIZE / 2 + clamped * travel;
  return center - EFFORT_DETENT_SIZE / 2;
}

/**
 * Invokes `onSelect` only when `next` differs from `current`.
 */
export function commitEffortSelection(
  current: ReasoningEffort,
  next: ReasoningEffort,
  onSelect: (effort: ReasoningEffort) => void
): boolean {
  if (current === next) return false;
  onSelect(next);
  return true;
}
