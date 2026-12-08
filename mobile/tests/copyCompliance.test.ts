import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { DARK_PALETTE, LIGHT_PALETTE } from "../src/theme/tokens";
import { AVATAR_CATALOG } from "../src/data/avatarCatalog";
import { DEFAULT_COWORKERS, INITIAL_SHARED_VM } from "../src/data/defaults";
import {
  createInitialAppState,
  DRAWER_NAV_ITEMS,
  SETTINGS_TABS,
  setCoworkerRuntimeMode,
} from "../src/lib/appState";

const MOBILE_ROOT = path.resolve(__dirname, "..");

function collectSourceFiles(dir: string): string[] {
  const results: string[] = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...collectSourceFiles(full));
    } else if (entry.name.endsWith(".ts") || entry.name.endsWith(".tsx")) {
      results.push(full);
    }
  }
  return results;
}

describe("Design tokens, assets, and Eigna public copy compliance", () => {
  it("matches exact desktop-gpui/src/theme.rs Light & Dark design tokens", () => {
    expect(LIGHT_PALETTE.canvas).toBe("#ffffff");
    expect(LIGHT_PALETTE.surface1).toBe("#f7f8fa");
    expect(LIGHT_PALETTE.surface2).toBe("#f2f3f5");
    expect(LIGHT_PALETTE.surface3).toBe("#e8eaee");
    expect(LIGHT_PALETTE.rail).toBe("#f7f8fa");
    expect(LIGHT_PALETTE.surface).toBe("#f2f3f5");
    expect(LIGHT_PALETTE.sunk).toBe("#e8eaee");
    expect(LIGHT_PALETTE.ink).toBe("#0d0e10");
    expect(LIGHT_PALETTE.soft).toBe("#3a3e45");
    expect(LIGHT_PALETTE.muted).toBe("#6b7079");
    expect(LIGHT_PALETTE.inkFaint).toBe("#8c919b");
    expect(LIGHT_PALETTE.hairlineSubtle).toBe("rgba(13,14,16,0.08)");
    expect(LIGHT_PALETTE.line).toBe("rgba(13,14,16,0.12)");
    expect(LIGHT_PALETTE.lineStrong).toBe("rgba(13,14,16,0.22)");
    expect(LIGHT_PALETTE.accent).toBe("#0d0e10");
    expect(LIGHT_PALETTE.accentInk).toBe("#ffffff");
    expect(LIGHT_PALETTE.infoBg).toBe("#eaf1f7");
    expect(LIGHT_PALETTE.infoInk).toBe("#3e5a73");
    expect(LIGHT_PALETTE.okBg).toBe("#e7efec");
    expect(LIGHT_PALETTE.okInk).toBe("#3f5a52");
    expect(LIGHT_PALETTE.warnBg).toBe("#f2ece3");
    expect(LIGHT_PALETTE.warnInk).toBe("#6b5a43");
    expect(LIGHT_PALETTE.dangerBg).toBe("#f4e9e6");
    expect(LIGHT_PALETTE.dangerInk).toBe("#7a3f35");

    expect(DARK_PALETTE.canvas).toBe("#0d0e10");
    expect(DARK_PALETTE.surface1).toBe("#14161a");
    expect(DARK_PALETTE.surface2).toBe("#1b1d21");
    expect(DARK_PALETTE.surface3).toBe("#23262b");
    expect(DARK_PALETTE.rail).toBe("#14161a");
    expect(DARK_PALETTE.surface).toBe("#1b1d21");
    expect(DARK_PALETTE.sunk).toBe("#23262b");
    expect(DARK_PALETTE.ink).toBe("#ffffff");
    expect(DARK_PALETTE.soft).toBe("#d5d8dc");
    expect(DARK_PALETTE.muted).toBe("#8e939c");
    expect(DARK_PALETTE.inkFaint).toBe("#636871");
    expect(DARK_PALETTE.hairlineSubtle).toBe("rgba(255,255,255,0.08)");
    expect(DARK_PALETTE.line).toBe("rgba(255,255,255,0.12)");
    expect(DARK_PALETTE.lineStrong).toBe("rgba(255,255,255,0.20)");
    expect(DARK_PALETTE.accent).toBe("#ffffff");
    expect(DARK_PALETTE.accentInk).toBe("#0d0e10");
    expect(DARK_PALETTE.infoInk).toBe("#9db6cc");
    expect(DARK_PALETTE.okInk).toBe("#93ada4");
    expect(DARK_PALETTE.warnInk).toBe("#b9a68c");
    expect(DARK_PALETTE.dangerInk).toBe("#c08e85");
  });

  it("bundles all 16 static UI TTF fonts (Inter, Geist, IBM Plex Sans, Onest) and all 10 Roman 3D graphite avatars", () => {
    const fonts = [
      "Inter-Regular.ttf",
      "Inter-Medium.ttf",
      "Inter-SemiBold.ttf",
      "Inter-Bold.ttf",
      "Geist-Regular.ttf",
      "Geist-Medium.ttf",
      "Geist-SemiBold.ttf",
      "Geist-Bold.ttf",
      "IBMPlexSans-Regular.ttf",
      "IBMPlexSans-Medium.ttf",
      "IBMPlexSans-SemiBold.ttf",
      "IBMPlexSans-Bold.ttf",
      "Onest-Regular.ttf",
      "Onest-Medium.ttf",
      "Onest-SemiBold.ttf",
      "Onest-Bold.ttf",
    ];
    for (const file of fonts) {
      const buf = fs.readFileSync(path.join(MOBILE_ROOT, "assets/fonts", file));
      expect(buf.byteLength).toBeGreaterThan(10_000);
      expect(buf.subarray(0, 4)).toEqual(Buffer.from([0x00, 0x01, 0x00, 0x00]));
    }

    expect(AVATAR_CATALOG).toHaveLength(10);
    expect(AVATAR_CATALOG.map((a) => a.name)).toEqual([
      "Figure",
      "Monolith",
      "Orbit",
      "Spindle",
      "Plate",
      "Prism",
      "Shield",
      "Blade",
      "Halo",
      "Twin",
    ]);
    for (const item of AVATAR_CATALOG) {
      const avatarPath = path.join(MOBILE_ROOT, "assets/avatars", `${item.id}.webp`);
      expect(fs.existsSync(avatarPath)).toBe(true);
      const buf = fs.readFileSync(avatarPath);
      expect(buf.subarray(0, 4).toString("ascii")).toBe("RIFF");
    }
  });

  it("enforces zero beta, zero em/double dash prose, zero connector/integration, zero base model/GPU leaks", () => {
    const uiFiles = [
      ...collectSourceFiles(path.join(MOBILE_ROOT, "src/screens")),
      ...collectSourceFiles(path.join(MOBILE_ROOT, "src/components")),
      ...collectSourceFiles(path.join(MOBILE_ROOT, "src/data")),
      path.join(MOBILE_ROOT, "src/App.tsx"),
    ];

    const forbiddenPatterns: Array<[RegExp, string]> = [
      [/\bbeta\b/i, "forbidden word 'beta'"],
      [/\u2014/, "forbidden em-dash '—'"],
      [/\bconnector(s)?\b/i, "forbidden product term 'connector' (use 'plugin')"],
      [/\bintegration(s)?\b/i, "forbidden product term 'integration' (use 'plugin')"],
      [/\b(claude|anthropic|openai|gpt-4|gemini|qwen|llama|deepseek|mistral)\b/i, "base model or maker leak"],
      [/\b(runpod|coreweave|lambda labs|vast\.ai|modal\.com|h100)\b/i, "GPU provider leak"],
      [/\bneeds you\b/i, "forbidden standalone 'Needs you' nav item"],
    ];

    for (const file of uiFiles) {
      const src = fs.readFileSync(file, "utf8");
      for (const [pattern, reason] of forbiddenPatterns) {
        expect(src, `${path.relative(MOBILE_ROOT, file)} violated: ${reason}`).not.toMatch(
          pattern
        );
      }

      // Check quoted UI string literals for double-dash prose ("--")
      const stringMatches = src.match(/(["'`])(?:\\.|(?!\1)[^\\])*\1/g) ?? [];
      for (const literal of stringMatches) {
        expect(
          literal,
          `${path.relative(MOBILE_ROOT, file)} has '--' in string literal: ${literal}`
        ).not.toContain("--");
      }
    }
  });

  it("enforces 'Bot' / 'Bots' product copy and forbids user-facing 'CoWorker' / 'CoWorkers'", () => {
    const forbidden = /\bcoworker(s)?\b/i;

    const navLabels = DRAWER_NAV_ITEMS.map((item) => item.label);
    expect(navLabels).toEqual(["Models"]);
    expect(navLabels).not.toContain("Routines");
    for (const label of navLabels) {
      expect(label).not.toMatch(forbidden);
    }

    const settingsLabels = SETTINGS_TABS.map((tab) => tab.label);
    expect(settingsLabels).toEqual([
      "General",
      "Devices",
      "Plugins",
      "Vault",
      "Theming",
      "Voices",
      "Shared VM",
      "Imports",
    ]);
    expect(settingsLabels.map((l) => l.toLowerCase())).not.toContain(
      "transcribe"
    );
    for (const label of settingsLabels) {
      expect(label).not.toMatch(forbidden);
    }

    expect(DEFAULT_COWORKERS).toHaveLength(1);
    expect(DEFAULT_COWORKERS[0].id).toBe("cw-general");
    expect(DEFAULT_COWORKERS[0].name).toBe("Orchestrator Bot");
    expect(DEFAULT_COWORKERS[0].isOrchestrator).toBe(true);
    expect(DEFAULT_COWORKERS[0].pinned).toBe(true);
    for (const bot of DEFAULT_COWORKERS) {
      expect(bot.name).not.toMatch(forbidden);
      expect(bot.role).not.toMatch(forbidden);
      expect(bot.summary).not.toMatch(forbidden);
      expect(bot.systemPrompt).not.toMatch(forbidden);
    }
    expect(INITIAL_SHARED_VM.detail).toContain("Bots");
    expect(INITIAL_SHARED_VM.detail).not.toMatch(forbidden);

    const state = createInitialAppState();
    const freeErr = setCoworkerRuntimeMode(state, "cw-general", "eigna_cloud").error ?? "";
    expect(freeErr).toContain("Local Bots");
    expect(freeErr).not.toMatch(forbidden);
    const missingErr = setCoworkerRuntimeMode(state, "cw-missing", "local_free").error ?? "";
    expect(missingErr).toBe("Bot not found.");

    const uiFiles = [
      ...collectSourceFiles(path.join(MOBILE_ROOT, "src/screens")),
      ...collectSourceFiles(path.join(MOBILE_ROOT, "src/components")),
      ...collectSourceFiles(path.join(MOBILE_ROOT, "src/data")),
      path.join(MOBILE_ROOT, "src/App.tsx"),
      path.join(MOBILE_ROOT, "src/lib/appState.ts"),
    ];
    const allowedInternalLiterals = new Set([
      '"coworkers"',
      '"coworker_llm_prefs_v1"',
      '"./screens/CoWorkersScreen"',
    ]);

    for (const file of uiFiles) {
      const src = fs.readFileSync(file, "utf8");
      const rel = path.relative(MOBILE_ROOT, file);

      // 1. Forbid user-facing JSX <Text> content containing CoWorker / CoWorkers.
      const textNodeMatches = src.matchAll(/<Text\b[^>]*>([\s\S]*?)<\/Text>/g);
      for (const match of textNodeMatches) {
        const staticText = (match[1] ?? "").replace(/\{[^{}]*\}/g, " ");
        expect(
          staticText,
          `${rel} leaked forbidden copy in <Text>: ${staticText.trim()}`
        ).not.toMatch(forbidden);
      }

      // 2. Forbid user-facing quoted string literals containing CoWorker / CoWorkers.
      const stringMatches = src.match(/(["'`])(?:\\.|(?!\1)[^\\])*\1/g) ?? [];
      for (const literal of stringMatches) {
        if (allowedInternalLiterals.has(literal)) continue;
        const staticLiteral = literal.startsWith("`")
          ? literal.replace(/\$\{[^{}]*\}/g, "")
          : literal;
        expect(
          staticLiteral,
          `${rel} leaked forbidden copy in string literal: ${literal}`
        ).not.toMatch(forbidden);
      }
    }

    // 3. Enforce DESIGN.md uses Bots rather than CoWorkers.
    const designDoc = fs.readFileSync(path.resolve(MOBILE_ROOT, "..", "DESIGN.md"), "utf8");
    expect(designDoc).toContain("Eigna Bots");
    expect(designDoc).not.toMatch(forbidden);
  });

  it("removes 'Private · Eigna models only' / 'Private · Eigna' UI clutter across mobile screens", () => {
    const screens = [
      "src/screens/HomeScreen.tsx",
      "src/screens/ChatScreen.tsx",
      "src/screens/SettingsScreen.tsx",
      "src/screens/ForgeScreen.tsx",
    ];
    const forbiddenClutter = [
      "Private · Eigna models only",
      "Private · Eigna",
      "Only your Eigna models run",
      "Hybrid · Sensitive data masked",
      "Hybrid · Private in Eigna",
    ];
    for (const rel of screens) {
      const src = fs.readFileSync(path.join(MOBILE_ROOT, rel), "utf8");
      for (const phrase of forbiddenClutter) {
        expect(src, `${rel} must not render '${phrase}'`).not.toContain(phrase);
      }
    }
  });
});
