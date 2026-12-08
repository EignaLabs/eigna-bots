import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import {
  activeSpotlightFor,
  FEATURE_SPOTLIGHTS,
  isFeatureRelease,
  RELEASE_CHANGELOG,
  shouldShowFeatureModal,
} from "../src/lib/whatsNew";
import { displayVoiceLabelForBot } from "../src/lib/appState";

describe("whatsNew strict SemVer spotlight gate", () => {
  it("allows Minor/Major feature releases and blocks all patch hotfixes", () => {
    expect(isFeatureRelease("0.16.0")).toBe(true);
    expect(isFeatureRelease("v0.16.0")).toBe(true);
    expect(isFeatureRelease("1.0.0")).toBe(true);

    expect(isFeatureRelease("0.17.1")).toBe(false);
    expect(isFeatureRelease("0.16.1")).toBe(false);
    expect(isFeatureRelease("0.13.2")).toBe(false);
    expect(isFeatureRelease("0.13.1")).toBe(false);
    expect(isFeatureRelease("1.0.1")).toBe(false);
    expect(isFeatureRelease("invalid")).toBe(false);
  });

  it("enforces login, SemVer, spotlight presence, and last-seen version gates", () => {
    expect(shouldShowFeatureModal("0.17.0", null, true, true)).toBe(true);
    expect(shouldShowFeatureModal("0.17.0", "0.16.1", true, true)).toBe(true);
    expect(shouldShowFeatureModal("0.17.0", "0.17.0", true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.16.0", null, true, true)).toBe(true);
    expect(shouldShowFeatureModal("0.16.0", "0.15.0", true, true)).toBe(true);
    expect(shouldShowFeatureModal("0.17.0", null, false, true)).toBe(false);
    expect(shouldShowFeatureModal("0.17.1", null, true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.17.1", "0.17.0", true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.16.1", null, true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.16.1", "0.16.0", true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.13.2", null, true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.16.0", "0.16.0", true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.18.0", null, true, false)).toBe(false);

    // activeSpotlightFor resolves curated Minor/Major spotlight and returns null on Patch hotfixes.
    expect(activeSpotlightFor("0.17.0")?.version).toBe("0.17.0");
    expect(activeSpotlightFor("0.17.0")?.headline).toBe(
      "Bot & Group Routines + 1-Click Browser Plugins"
    );
    expect(activeSpotlightFor("0.17.0")?.highlights.length).toBe(3);
    expect(activeSpotlightFor("0.16.0")?.version).toBe("0.16.0");
    expect(activeSpotlightFor("v0.16.0")?.highlights.length).toBeGreaterThanOrEqual(3);
    expect(activeSpotlightFor("0.17.1")).toBeNull();
    expect(activeSpotlightFor("0.16.1")).toBeNull();
    expect(activeSpotlightFor("0.13.2")).toBeNull();
    expect(RELEASE_CHANGELOG[0].version).toBe("0.17.1");
    expect(RELEASE_CHANGELOG[0].kind).toBe("fix");
    expect(RELEASE_CHANGELOG[1].version).toBe("0.17.0");
    expect(RELEASE_CHANGELOG[1].kind).toBe("feature");

    // Spotlight hero PNG asset exists and is a valid PNG.
    const heroPath = path.resolve(__dirname, "../assets/whats-new-hero.png");
    expect(fs.existsSync(heroPath)).toBe(true);
    const pngHeader = fs.readFileSync(heroPath).subarray(0, 8);
    expect(pngHeader).toEqual(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]));

    // Spotlight copy follows Eigna public copy rules.
    for (const spotlight of FEATURE_SPOTLIGHTS) {
      const texts = [
        spotlight.eyebrow,
        spotlight.headline,
        spotlight.summary,
        spotlight.primaryCtaLabel,
        ...spotlight.highlights.flatMap((h) => [h.title, h.detail]),
      ];
      for (const text of texts) {
        const lc = text.toLowerCase();
        expect(lc).not.toContain("beta");
        expect(lc).not.toContain("coworker");
        expect(lc).not.toContain("connector");
        expect(lc).not.toContain("integration");
        expect(text).not.toContain("--");
      }
    }
  });

  it("formats assigned Bot voice labels cleanly and keeps changelog copy compliant", () => {
    expect(displayVoiceLabelForBot(null)).toBe("Aria");
    expect(displayVoiceLabelForBot("eigna-aria")).toBe("Aria");
    expect(displayVoiceLabelForBot("eigna-atlas")).toBe("Atlas");
    expect(displayVoiceLabelForBot("eigna-org-123456abcdef-omar-ab12cd")).toBe("Omar");

    for (const entry of RELEASE_CHANGELOG) {
      const texts = [entry.title, ...entry.bullets];
      for (const text of texts) {
        const lc = text.toLowerCase();
        expect(lc).not.toContain("beta");
        expect(lc).not.toContain("coworker");
        expect(lc).not.toContain("connector");
        expect(lc).not.toContain("integration");
        expect(text).not.toContain("--");
      }
    }
  });
});
