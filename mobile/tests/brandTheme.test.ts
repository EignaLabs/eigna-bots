import { describe, expect, it } from "vitest";
import {
  bestContrastInk,
  DARK_PALETTE,
  EIGNA_DEFAULT_BRAND_PALETTE,
  LIGHT_PALETTE,
  normalizeHexColor,
  paletteForModeAndBrand,
  parseHexRgb,
  rgbToHex,
  validateBrandThemePalette,
  wcagContrastRatio,
  type BrandThemePalette,
} from "../src/theme/tokens";
import {
  DEFAULT_EIGNA_GATEWAY_URL,
  fetchOrgBrandTheme,
  OrgThemeApiError,
  putOrgBrandTheme,
} from "../src/lib/gatewayApi";

function mockJson(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

describe("Organization Brand Theming (palette derivation, WCAG AA, and /v1/settings/theme)", () => {
  it("normalizes and validates #RRGGBB hex palettes cleanly", () => {
    expect(normalizeHexColor("#A8FAD1")).toBe("#a8fad1");
    expect(normalizeHexColor("041914")).toBe("#041914");
    expect(normalizeHexColor("#fff")).toBeNull();
    expect(normalizeHexColor("not-a-color")).toBeNull();

    const valid = validateBrandThemePalette({
      primary: "#041914",
      accent: "#A8FAD1",
      bg: "#FFFFFF",
    });
    expect(valid).toEqual({
      ok: true,
      value: { primary: "#041914", accent: "#a8fad1", bg: "#ffffff" },
    });

    const invalid = validateBrandThemePalette({
      primary: "#041914",
      accent: "mint",
      bg: "#ffffff",
    });
    expect(invalid.ok).toBe(false);
  });

  it("returns exact default Light and Dark palettes when brand is null", () => {
    expect(paletteForModeAndBrand("light", null)).toEqual(LIGHT_PALETTE);
    expect(paletteForModeAndBrand("dark", null)).toEqual(DARK_PALETTE);
    expect(EIGNA_DEFAULT_BRAND_PALETTE).toEqual({
      primary: "#101114",
      accent: "#fafafa",
      bg: "#ffffff",
    });
  });

  it("derives Edel Finance (#041914 + #a8fad1) and diverse brand palettes with WCAG AA >= 4.5:1 contrast", () => {
    const brands: BrandThemePalette[] = [
      { primary: "#041914", accent: "#a8fad1", bg: "#ffffff" }, // Edel Finance
      { primary: "#0052ff", accent: "#74b9ff", bg: "#f9fbff" }, // Bright Cobalt
      { primary: "#ffd166", accent: "#06d6a0", bg: "#fffdf7" }, // Bright Yellow Primary
      { primary: "#1b1024", accent: "#ff6ec7", bg: "#0d0812" }, // Dark Violet Brand
    ];

    for (const brand of brands) {
      for (const mode of ["light", "dark"] as const) {
        const pal = paletteForModeAndBrand(mode, brand);
        const ctaRatio = wcagContrastRatio(
          parseHexRgb(pal.accent)!,
          parseHexRgb(pal.accentInk)!
        );
        expect(
          ctaRatio,
          `CTA contrast failed for ${brand.primary}/${brand.accent} in ${mode}`
        ).toBeGreaterThanOrEqual(4.5);

        const bodyRatio = wcagContrastRatio(
          parseHexRgb(pal.canvas)!,
          parseHexRgb(pal.ink)!
        );
        expect(bodyRatio).toBeGreaterThanOrEqual(4.5);

        const infoRatio = wcagContrastRatio(
          parseHexRgb(pal.infoBg)!,
          parseHexRgb(pal.infoInk)!
        );
        expect(infoRatio).toBeGreaterThanOrEqual(4.5);
      }
    }

    // Edel Finance light mode uses deep emerald primary with white ink; dark mode lifts bright mint accent with dark ink.
    const edelLight = paletteForModeAndBrand("light", brands[0]);
    expect(edelLight.accent).toBe("#041914");
    expect(edelLight.accentInk).toBe("#ffffff");

    const edelDark = paletteForModeAndBrand("dark", brands[0]);
    expect(edelDark.accent).toBe("#a8fad1");
    expect(rgbToHex(bestContrastInk(parseHexRgb(edelDark.accent)!))).toBe("#050505");
    expect(edelDark.accentInk).toBe("#050505");
  });

  it("fetches, saves, resets, and surfaces 401/403/409 errors on /v1/settings/theme", async () => {
    const calls: Array<{ method: string; url: string; body?: string }> = [];
    const edelTheme: BrandThemePalette = {
      primary: "#041914",
      accent: "#a8fad1",
      bg: "#ffffff",
    };

    const responses: Response[] = [
      mockJson(200, { org_id: "org-edel", theme: edelTheme }),
      mockJson(200, { org_id: "org-edel", theme: edelTheme }),
      mockJson(200, { org_id: "org-edel", theme: null }),
      mockJson(403, { error: { code: "forbidden" } }),
      mockJson(409, { error: { code: "theme_conflict" } }),
      mockJson(401, { error: { code: "unauthorized" } }),
    ];

    const mockFetch: typeof fetch = async (input, init) => {
      calls.push({
        method: init?.method ?? "GET",
        url: String(input),
        body: typeof init?.body === "string" ? init.body : undefined,
      });
      return responses.shift()!;
    };

    const fetched = await fetchOrgBrandTheme(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok",
      mockFetch
    );
    expect(fetched).toEqual({ org_id: "org-edel", theme: edelTheme });

    const saved = await putOrgBrandTheme(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok",
      edelTheme,
      null,
      mockFetch
    );
    expect(saved.theme).toEqual(edelTheme);
    expect(JSON.parse(calls[1].body!)).toEqual({
      theme: edelTheme,
      expected: null,
    });

    const reset = await putOrgBrandTheme(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok",
      null,
      edelTheme,
      mockFetch
    );
    expect(reset).toEqual({ org_id: "org-edel", theme: null });
    expect(JSON.parse(calls[2].body!)).toEqual({
      theme: null,
      expected: edelTheme,
    });

    await expect(
      putOrgBrandTheme(
        DEFAULT_EIGNA_GATEWAY_URL,
        "__Host-eigna=tok",
        edelTheme,
        null,
        mockFetch
      )
    ).rejects.toMatchObject({ status: 403, kind: "forbidden" });

    await expect(
      putOrgBrandTheme(
        DEFAULT_EIGNA_GATEWAY_URL,
        "__Host-eigna=tok",
        edelTheme,
        null,
        mockFetch
      )
    ).rejects.toMatchObject({ status: 409, kind: "conflict" });

    try {
      await fetchOrgBrandTheme(
        DEFAULT_EIGNA_GATEWAY_URL,
        "__Host-eigna=tok",
        mockFetch
      );
      expect.unreachable("should have thrown 401");
    } catch (err) {
      expect(err).toBeInstanceOf(OrgThemeApiError);
      expect((err as OrgThemeApiError).kind).toBe("unauthorized");
    }
  });
});
