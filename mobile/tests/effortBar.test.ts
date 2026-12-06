import fs from "node:fs";
import path from "node:path";
import { describe, expect, it, vi } from "vitest";
import {
  ALL_EFFORT_ENGINE_KINDS,
  clampEffortFor,
  clampSpeedTierFor,
  commitEffortSelection,
  deduplicateAntigravityModels,
  EFFORT_DETENT_SIZE,
  EFFORT_STOPS,
  EFFORT_THUMB_SIZE,
  effortAnimationProfile,
  effortDetentLeft,
  effortFromTrackX,
  effortNormalizedPosition,
  effortThumbOffset,
  harnessEffortPalette,
  hexWithAlpha,
  resolveEffortEngineKind,
  shimmerOffsetPx,
  stepReasoningEffort,
  supportedEffortsFor,
  supportedSpeedTiersFor,
} from "../src/lib/effortBar";
import type { HarnessItem } from "../src/lib/appState";
import { ReasoningEffort, reasoningEffortShortLabel } from "../src/lib/gatewayApi";

const MOBILE_ROOT = path.resolve(__dirname, "..");

describe("Animated Effort Bar math, per-harness scales, speed tiers, and ModelPickerSheet wiring", () => {
  it("exposes zero Off stops across all harnesses and resolves exact measured CLI effort scales", () => {
    expect(EFFORT_STOPS.map((s) => s.value)).toEqual([
      "low",
      "medium",
      "high",
      "xhigh",
      "max",
      "ultra",
    ]);

    for (const kind of ALL_EFFORT_ENGINE_KINDS) {
      const stops = supportedEffortsFor(kind);
      expect(stops.length).toBeGreaterThanOrEqual(3);
      expect(stops).not.toContain("none");
      expect(stops[0]).toBe("low");
      expect(clampEffortFor("none", kind)).toBe("low");
    }

    // Claude Code: 5 stops Low..Max (no Off, no Ultra).
    expect(supportedEffortsFor("claude-code", "opus")).toEqual([
      "low",
      "medium",
      "high",
      "xhigh",
      "max",
    ]);

    // Codex: 6 stops on flagships vs 5 stops on gpt-6-luna / gpt-reserve.
    expect(supportedEffortsFor("codex", "gpt-6.2-sol")).toEqual([
      "low",
      "medium",
      "high",
      "xhigh",
      "max",
      "ultra",
    ]);
    expect(supportedEffortsFor("codex", "gpt-6-luna")).toEqual([
      "low",
      "medium",
      "high",
      "xhigh",
      "max",
    ]);
    expect(supportedEffortsFor("codex", "gpt-reserve")).toEqual([
      "low",
      "medium",
      "high",
      "xhigh",
      "max",
    ]);

    // Antigravity: 4 stops for neon/hydrogen/orchestrator, 3 stops for carbon/claude.
    expect(supportedEffortsFor("antigravity", "gemini-4-neon")).toEqual([
      "low",
      "medium",
      "high",
      "xhigh",
    ]);
    expect(supportedEffortsFor("antigravity", "gemini-4-hydrogen")).toEqual([
      "low",
      "medium",
      "high",
      "xhigh",
    ]);
    expect(
      supportedEffortsFor("antigravity", "gemini-pro-orchestrator-neon")
    ).toEqual(["low", "medium", "high", "xhigh"]);
    expect(supportedEffortsFor("antigravity", "gemini-4-carbon")).toEqual([
      "low",
      "medium",
      "high",
    ]);
    expect(supportedEffortsFor("antigravity", "claude-opus-5-5")).toEqual([
      "low",
      "medium",
      "high",
    ]);

    // Eigna (3), OpenCode (4), Anthropic (4), OpenAI (4).
    expect(supportedEffortsFor("eigna", "eigna-base")).toEqual([
      "low",
      "medium",
      "high",
    ]);
    expect(supportedEffortsFor("opencode", "opencode/claude-opus-5")).toEqual([
      "low",
      "medium",
      "high",
      "max",
    ]);
    expect(supportedEffortsFor("anthropic", "claude-sonnet-4")).toEqual([
      "low",
      "medium",
      "high",
      "max",
    ]);
    expect(supportedEffortsFor("openai", "gpt-4.1")).toEqual([
      "low",
      "medium",
      "high",
      "xhigh",
    ]);

    // Cross-harness clamping + compact Med label for 5+ stops.
    expect(clampEffortFor("ultra", "antigravity", "gemini-4-neon")).toBe("xhigh");
    expect(clampEffortFor("ultra", "claude-code", "opus")).toBe("max");
    expect(clampEffortFor("ultra", "eigna", "eigna-base")).toBe("high");
    expect(reasoningEffortShortLabel("medium", 3)).toBe("Medium");
    expect(reasoningEffortShortLabel("medium", 4)).toBe("Medium");
    expect(reasoningEffortShortLabel("medium", 5)).toBe("Med");
    expect(reasoningEffortShortLabel("medium", 6)).toBe("Med");
  });

  it("resolves per-model speed tiers and deduplicates Antigravity variants", () => {
    expect(supportedSpeedTiersFor("eigna", "eigna-base")).toEqual({
      kind: "always_ultrafast_dedicated",
    });
    expect(supportedSpeedTiersFor("codex", "gpt-6.2-sol")).toEqual({
      kind: "selectable",
      tiers: ["standard", "fast", "ultrafast"],
    });
    expect(supportedSpeedTiersFor("codex", "gpt-6.2-astra")).toEqual({
      kind: "selectable",
      tiers: ["standard", "fast"],
    });
    expect(supportedSpeedTiersFor("codex", "gpt-6-luna")).toEqual({
      kind: "none",
    });
    expect(supportedSpeedTiersFor("antigravity", "gemini-4-neon")).toEqual({
      kind: "none",
    });

    expect(clampSpeedTierFor("ultrafast", "codex", "gpt-6.2-sol")).toBe("ultrafast");
    expect(clampSpeedTierFor("ultrafast", "codex", "gpt-6.2-astra")).toBe("fast");
    expect(clampSpeedTierFor("fast", "antigravity", "gemini-4-neon")).toBe("standard");
    expect(clampSpeedTierFor("standard", "eigna", "eigna-base")).toBe("ultrafast");

    expect(
      deduplicateAntigravityModels([
        "gemini-4-neon-high",
        "gemini-4-neon-xhigh",
        "gemini-4-neon-low",
        "gemini-4-carbon-medium",
        "gemini-pro-orchestrator-neon",
        "claude-opus-5-5-high",
        "claude-opus-5-5-low",
      ])
    ).toEqual([
      "gemini-4-neon",
      "gemini-4-carbon",
      "gemini-pro-orchestrator-neon",
      "claude-opus-5-5",
    ]);
  });

  it("computes pixel-exact thumb and detent coordinates across 3, 4, 5, and 6 stops", () => {
    const trackWidth = 318; // travel = 318 - 18 = 300px
    const scales: ReasoningEffort[][] = [
      supportedEffortsFor("eigna", "eigna-base"),
      supportedEffortsFor("antigravity", "gemini-4-neon"),
      supportedEffortsFor("claude-code", "opus"),
      supportedEffortsFor("codex", "gpt-6.2-sol"),
    ];

    for (const stops of scales) {
      expect(effortNormalizedPosition(stops[0], stops)).toBe(0);
      expect(effortNormalizedPosition(stops[stops.length - 1], stops)).toBe(1);
      for (const stop of stops) {
        const pos = effortNormalizedPosition(stop, stops);
        const thumbLeft = effortThumbOffset(pos, trackWidth);
        const thumbRight = thumbLeft + EFFORT_THUMB_SIZE;
        const thumbCenter = thumbLeft + EFFORT_THUMB_SIZE / 2;
        const detentCenter =
          effortDetentLeft(pos, trackWidth) + EFFORT_DETENT_SIZE / 2;
        const fillRight = pos * trackWidth;

        expect(thumbLeft).toBeGreaterThanOrEqual(0);
        expect(thumbRight).toBeLessThanOrEqual(trackWidth);
        expect(detentCenter).toBeCloseTo(thumbCenter, 6);
        expect(fillRight).toBeGreaterThanOrEqual(thumbLeft - 1e-6);
        expect(fillRight).toBeLessThanOrEqual(thumbRight + 1e-6);
      }
    }

    expect(effortThumbOffset(0, trackWidth)).toBe(0);
    expect(effortThumbOffset(1, trackWidth)).toBe(trackWidth - EFFORT_THUMB_SIZE);
    expect(effortThumbOffset(-0.5, trackWidth)).toBe(0);
    expect(effortThumbOffset(1.5, trackWidth)).toBe(trackWidth - EFFORT_THUMB_SIZE);
  });

  it("maps horizontal tap and scrub coordinates to the nearest dynamic stop", () => {
    const trackWidth = 318; // travel = 300px
    const eignaStops = supportedEffortsFor("eigna", "eigna-base"); // 3 stops: centers at 9, 159, 309
    expect(effortFromTrackX(-10, trackWidth, eignaStops)).toBe("low");
    expect(effortFromTrackX(9, trackWidth, eignaStops)).toBe("low");
    expect(effortFromTrackX(159, trackWidth, eignaStops)).toBe("medium");
    expect(effortFromTrackX(309, trackWidth, eignaStops)).toBe("high");
    expect(effortFromTrackX(400, trackWidth, eignaStops)).toBe("high");

    const codexStops = supportedEffortsFor("codex", "gpt-6.2-sol"); // 6 stops: centers 9, 69, 129, 189, 249, 309
    expect(effortFromTrackX(9, trackWidth, codexStops)).toBe("low");
    expect(effortFromTrackX(69, trackWidth, codexStops)).toBe("medium");
    expect(effortFromTrackX(129, trackWidth, codexStops)).toBe("high");
    expect(effortFromTrackX(189, trackWidth, codexStops)).toBe("xhigh");
    expect(effortFromTrackX(249, trackWidth, codexStops)).toBe("max");
    expect(effortFromTrackX(309, trackWidth, codexStops)).toBe("ultra");

    // Guard invalid or unmeasured rail widths.
    expect(effortFromTrackX(100, 0, codexStops)).toBe("low");
    expect(effortFromTrackX(100, Number.NaN, codexStops)).toBe("low");
  });

  it("steps cleanly for accessibility adjustable increment/decrement actions", () => {
    const claudeStops = supportedEffortsFor("claude-code", "opus");
    expect(stepReasoningEffort("low", "decrement", claudeStops)).toBe("low");
    expect(stepReasoningEffort("low", "increment", claudeStops)).toBe("medium");
    expect(stepReasoningEffort("medium", "increment", claudeStops)).toBe("high");
    expect(stepReasoningEffort("high", "increment", claudeStops)).toBe("xhigh");
    expect(stepReasoningEffort("xhigh", "increment", claudeStops)).toBe("max");
    expect(stepReasoningEffort("max", "increment", claudeStops)).toBe("max");
    expect(stepReasoningEffort("max", "decrement", claudeStops)).toBe("xhigh");
  });

  it("invokes selection callback only when effort changes", () => {
    const onSelect = vi.fn();

    expect(commitEffortSelection("medium", "medium", onSelect)).toBe(false);
    expect(onSelect).not.toHaveBeenCalled();

    expect(commitEffortSelection("medium", "xhigh", onSelect)).toBe(true);
    expect(onSelect).toHaveBeenCalledTimes(1);
    expect(onSelect).toHaveBeenLastCalledWith("xhigh");

    expect(commitEffortSelection("xhigh", "low", onSelect)).toBe(true);
    expect(onSelect).toHaveBeenCalledTimes(2);
    expect(onSelect).toHaveBeenLastCalledWith("low");
  });

  it("resolves exact updated harness brand palettes in Dark and Light modes", () => {
    const hexRe = /^#[0-9A-F]{6}$/;
    const rgbaRe = /^rgba\(\d+, \d+, \d+, (0(\.\d+)?|1)\)$/;

    for (const isDark of [true, false]) {
      for (const kind of ALL_EFFORT_ENGINE_KINDS) {
        const p = harnessEffortPalette(kind, isDark);
        expect(p.primary).toMatch(hexRe);
        expect(p.highlight).toMatch(hexRe);
        expect(p.glow).toMatch(rgbaRe);
        expect(p.badgeBg).toMatch(rgbaRe);
        expect(p.badgeInk).toMatch(hexRe);
        expect(p.primary).not.toBe(p.highlight);
      }
    }

    const expected: ReadonlyArray<[string, string, string, string, string]> = [
      ["claude-code", "#D97757", "#C96442", "#F5B097", "#F5B097"],
      ["anthropic", "#D97757", "#C96442", "#F5B097", "#F5B097"],
      ["codex", "#10A37F", "#0E8F6F", "#6EE7C8", "#6EE7C8"],
      ["openai", "#10A37F", "#0E8F6F", "#6EE7C8", "#6EE7C8"],
      ["google-gemini", "#4E8CFF", "#2563EB", "#9CC0FF", "#9CC0FF"],
      ["gemini-cli", "#4E8CFF", "#2563EB", "#9CC0FF", "#9CC0FF"],
      ["antigravity", "#3B82F6", "#2563EB", "#93C5FD", "#93C5FD"],
      ["eigna", "#F4F5F7", "#0D0E10", "#FFFFFF", "#6B7280"],
      ["openrouter", "#7C5CFC", "#6441F5", "#B4A2FF", "#B4A2FF"],
      ["cursor", "#1E2026", "#0D0E10", "#D4D7DD", "#D4D7DD"],
      ["opencode", "#F59E0B", "#D97706", "#FCD34D", "#FCD34D"],
      ["ollama", "#38BDF8", "#0284C7", "#93DEFD", "#93DEFD"],
      ["lmstudio", "#38BDF8", "#0284C7", "#93DEFD", "#93DEFD"],
      ["privatemode", "#38BDF8", "#0284C7", "#93DEFD", "#93DEFD"],
      ["openai-compatible", "#38BDF8", "#0284C7", "#93DEFD", "#93DEFD"],
      ["custom", "#38BDF8", "#0284C7", "#93DEFD", "#93DEFD"],
    ];

    for (const [kind, darkPrimary, lightPrimary, darkHighlight, lightHighlight] of expected) {
      const dark = harnessEffortPalette(kind, true);
      const light = harnessEffortPalette(kind, false);
      expect(dark.primary).toBe(darkPrimary);
      expect(light.primary).toBe(lightPrimary);
      expect(dark.highlight).toBe(darkHighlight);
      expect(light.highlight).toBe(lightHighlight);
    }

    // Grok models use the Cursor Black/Graphite palette.
    expect(harnessEffortPalette("openrouter", true, "x-ai/grok-build")).toEqual(
      harnessEffortPalette("cursor", true)
    );
    expect(harnessEffortPalette("openai-compatible", false, "grok-3")).toEqual(
      harnessEffortPalette("cursor", false)
    );

    expect(hexWithAlpha("#D97757", 0.5)).toBe("rgba(217, 119, 87, 0.5)");
    expect(hexWithAlpha("#10A37F", 2)).toBe("rgba(16, 163, 127, 1)");
    expect(hexWithAlpha("#10A37F", -1)).toBe("rgba(16, 163, 127, 0)");
  });

  it("maps mobile model choices and configured harnesses to canonical engine kinds", () => {
    const harnesses: HarnessItem[] = [
      {
        id: "h-provider-anthropic",
        name: "Anthropic",
        detail: "API",
        endpoint: "https://api.anthropic.com/v1",
        status: "connected",
        kind: "bars",
        providerId: "anthropic",
      },
      {
        id: "local-codex",
        name: "Codex",
        detail: "Local CLI",
        endpoint: "",
        status: "connected",
        kind: "burst",
      },
      {
        id: "local-antigravity",
        name: "AGY (Antigravity)",
        detail: "Local CLI",
        endpoint: "",
        status: "connected",
        kind: "star",
      },
      {
        id: "local-cursor",
        name: "Cursor",
        detail: "Local CLI",
        endpoint: "",
        status: "connected",
        kind: "relay",
      },
      {
        id: "local-opencode",
        name: "OpenCode",
        detail: "Local CLI",
        endpoint: "",
        status: "connected",
        kind: "relay",
      },
    ];

    expect(resolveEffortEngineKind({ kind: "eigna", modelId: "eigna-base" }, harnesses)).toBe("eigna");
    expect(resolveEffortEngineKind({ kind: "auto" }, harnesses)).toBe("eigna");
    expect(resolveEffortEngineKind({ kind: "markets_mcp" }, harnesses)).toBe("eigna");
    expect(
      resolveEffortEngineKind(
        { kind: "harness", harnessId: "h-provider-anthropic", label: "Anthropic" },
        harnesses
      )
    ).toBe("anthropic");
    expect(
      resolveEffortEngineKind(
        { kind: "harness", harnessId: "local-codex", label: "Codex" },
        harnesses
      )
    ).toBe("codex");
    expect(
      resolveEffortEngineKind(
        { kind: "harness", harnessId: "local-antigravity", label: "AGY" },
        harnesses
      )
    ).toBe("antigravity");
    expect(
      resolveEffortEngineKind(
        { kind: "harness", harnessId: "local-cursor", label: "Cursor" },
        harnesses
      )
    ).toBe("cursor");
    expect(
      resolveEffortEngineKind(
        { kind: "harness", harnessId: "local-opencode", label: "OpenCode" },
        harnesses
      )
    ).toBe("opencode");
  });

  it("scales 7-level effort animation profile monotonically and sweeps shimmer from left to right", () => {
    const off = effortAnimationProfile("none");
    const low = effortAnimationProfile("low");
    const med = effortAnimationProfile("medium");
    const high = effortAnimationProfile("high");
    const xhigh = effortAnimationProfile("xhigh");
    const max = effortAnimationProfile("max");
    const ultra = effortAnimationProfile("ultra");

    expect(off.shimmerPeriodMs).toBeNull();
    expect(off.fillAlpha).toBe(0);
    expect(off.shimmerAlpha).toBe(0);
    expect(off.glowAlpha).toBe(0);

    expect(low.fillAlpha).toBeGreaterThan(off.fillAlpha);
    expect(med.fillAlpha).toBeGreaterThan(low.fillAlpha);
    expect(high.fillAlpha).toBeGreaterThan(med.fillAlpha);
    expect(xhigh.fillAlpha).toBeGreaterThan(high.fillAlpha);
    expect(max.fillAlpha).toBeGreaterThan(xhigh.fillAlpha);
    expect(max.fillAlpha).toBe(1);
    expect(ultra.fillAlpha).toBe(1);

    expect(low.shimmerAlpha).toBeGreaterThan(off.shimmerAlpha);
    expect(med.shimmerAlpha).toBeGreaterThan(low.shimmerAlpha);
    expect(high.shimmerAlpha).toBeGreaterThan(med.shimmerAlpha);
    expect(xhigh.shimmerAlpha).toBeGreaterThan(high.shimmerAlpha);
    expect(max.shimmerAlpha).toBeGreaterThan(xhigh.shimmerAlpha);
    expect(ultra.shimmerAlpha).toBeGreaterThan(max.shimmerAlpha);

    expect(low.glowAlpha).toBeGreaterThan(off.glowAlpha);
    expect(med.glowAlpha).toBeGreaterThan(low.glowAlpha);
    expect(high.glowAlpha).toBeGreaterThan(med.glowAlpha);
    expect(xhigh.glowAlpha).toBeGreaterThan(high.glowAlpha);
    expect(max.glowAlpha).toBeGreaterThan(xhigh.glowAlpha);
    expect(ultra.glowAlpha).toBeGreaterThan(max.glowAlpha);

    expect([
      low.shimmerPeriodMs,
      med.shimmerPeriodMs,
      high.shimmerPeriodMs,
      xhigh.shimmerPeriodMs,
      max.shimmerPeriodMs,
      ultra.shimmerPeriodMs,
    ]).toEqual([2600, 1850, 1250, 920, 740, 580]);

    expect(low.trackHeightPx).toBeLessThan(med.trackHeightPx);
    expect(med.trackHeightPx).toBeLessThan(high.trackHeightPx);
    expect(high.trackHeightPx).toBeLessThan(xhigh.trackHeightPx);
    expect(xhigh.trackHeightPx).toBeLessThan(max.trackHeightPx);
    expect(max.trackHeightPx).toBeLessThan(ultra.trackHeightPx);

    const start = shimmerOffsetPx(200, 60, 0);
    const mid = shimmerOffsetPx(200, 60, 0.5);
    const end = shimmerOffsetPx(200, 60, 1);
    expect(start).toBe(-60);
    expect(mid).toBeGreaterThan(start);
    expect(end).toBe(260);
    expect(shimmerOffsetPx(200, 60, -0.5)).toBe(start);
    expect(shimmerOffsetPx(200, 60, 1.5)).toBe(end);
  });

  it("keeps Reasoning Effort and Speed exclusively inside ModelPickerSheet with animated rail and accessibility", () => {
    const pickerSrc = fs.readFileSync(
      path.join(MOBILE_ROOT, "src/components/ModelPickerSheet.tsx"),
      "utf8"
    );
    expect(pickerSrc).toContain("Animated.spring");
    expect(pickerSrc).toContain("Animated.loop");
    expect(pickerSrc).toContain("harnessEffortPalette");
    expect(pickerSrc).toContain("effortAnimationProfile");
    expect(pickerSrc).toContain("supportedEffortsFor");
    expect(pickerSrc).toContain("supportedSpeedTiersFor");
    expect(pickerSrc).toContain("ZapBolts");
    expect(pickerSrc).toContain('accessibilityRole="adjustable"');
    expect(pickerSrc).toContain("accessibilityValue={{ text: activeEffortLabel }}");
    expect(pickerSrc).not.toContain("effortPill");

    const composerSrc = fs.readFileSync(
      path.join(MOBILE_ROOT, "src/components/Composer.tsx"),
      "utf8"
    );
    expect(composerSrc.toLowerCase()).not.toContain("reasoning effort");

    const chatSrc = fs.readFileSync(
      path.join(MOBILE_ROOT, "src/screens/ChatScreen.tsx"),
      "utf8"
    );
    expect(chatSrc.toLowerCase()).not.toContain("reasoning effort");
  });
});
