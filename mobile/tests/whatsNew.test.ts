import { describe, expect, it } from "vitest";
import {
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

    expect(isFeatureRelease("0.16.1")).toBe(false);
    expect(isFeatureRelease("0.13.2")).toBe(false);
    expect(isFeatureRelease("0.13.1")).toBe(false);
    expect(isFeatureRelease("1.0.1")).toBe(false);
    expect(isFeatureRelease("invalid")).toBe(false);
  });

  it("enforces login, SemVer, spotlight presence, and last-seen version gates", () => {
    expect(shouldShowFeatureModal("0.16.0", null, true, true)).toBe(true);
    expect(shouldShowFeatureModal("0.16.0", "0.15.0", true, true)).toBe(true);
    expect(shouldShowFeatureModal("0.16.0", null, false, true)).toBe(false);
    expect(shouldShowFeatureModal("0.16.1", null, true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.16.1", "0.16.0", true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.13.2", null, true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.16.0", "0.16.0", true, true)).toBe(false);
    expect(shouldShowFeatureModal("0.17.0", null, true, false)).toBe(false);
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
