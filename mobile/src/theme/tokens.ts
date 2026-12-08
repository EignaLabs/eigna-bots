export type ThemeMode = "light" | "dark";

export type UiFontFamily =
  | "system"
  | "inter"
  | "geist"
  | "ibm-plex-sans"
  | "onest"
  | "mono";

export interface UiFontOption {
  id: UiFontFamily;
  label: string;
  subtitle: string;
  sample: string;
}

export interface FontWeightSet {
  regular?: string;
  medium?: string;
  semibold?: string;
  bold?: string;
}

export const DEFAULT_UI_FONT: UiFontFamily = "system";

export const UI_FONT_OPTIONS: readonly UiFontOption[] = [
  {
    id: "system",
    label: "System",
    subtitle: "Native OS UI",
    sample: "Aa · Clean workspace",
  },
  {
    id: "inter",
    label: "Inter",
    subtitle: "Crisp modern sans",
    sample: "Aa · Clean workspace",
  },
  {
    id: "geist",
    label: "Geist",
    subtitle: "Sharp neo-grotesque",
    sample: "Aa · Clean workspace",
  },
  {
    id: "ibm-plex-sans",
    label: "IBM Plex Sans",
    subtitle: "Swiss technical",
    sample: "Aa · Clean workspace",
  },
  {
    id: "onest",
    label: "Onest",
    subtitle: "Geometric humanist",
    sample: "Aa · Clean workspace",
  },
  {
    id: "mono",
    label: "Mono",
    subtitle: "Tabular monospace",
    sample: "Aa · Clean workspace",
  },
] as const;

export function isUiFontFamily(value: unknown): value is UiFontFamily {
  return (
    value === "system" ||
    value === "inter" ||
    value === "geist" ||
    value === "ibm-plex-sans" ||
    value === "onest" ||
    value === "mono"
  );
}

export function uiFontOptionFor(id: UiFontFamily): UiFontOption {
  return UI_FONT_OPTIONS.find((item) => item.id === id) ?? UI_FONT_OPTIONS[0];
}

export function fontSetForFamily(
  family: UiFontFamily,
  platformOs = "ios"
): FontWeightSet {
  switch (family) {
    case "system":
      return {};
    case "inter":
      return {
        regular: "Inter-Regular",
        medium: "Inter-Medium",
        semibold: "Inter-SemiBold",
        bold: "Inter-Bold",
      };
    case "geist":
      return {
        regular: "Geist-Regular",
        medium: "Geist-Medium",
        semibold: "Geist-SemiBold",
        bold: "Geist-Bold",
      };
    case "ibm-plex-sans":
      return {
        regular: "IBMPlexSans-Regular",
        medium: "IBMPlexSans-Medium",
        semibold: "IBMPlexSans-SemiBold",
        bold: "IBMPlexSans-Bold",
      };
    case "onest":
      return {
        regular: "Onest-Regular",
        medium: "Onest-Medium",
        semibold: "Onest-SemiBold",
        bold: "Onest-Bold",
      };
    case "mono": {
      const mono = platformOs === "ios" ? "Menlo" : "monospace";
      return {
        regular: mono,
        medium: mono,
        semibold: mono,
        bold: mono,
      };
    }
  }
}

export interface EignaThemePalette {
  mode: ThemeMode;
  // 4-step surface elevation ladder (DESIGN.md Interference v1.0)
  canvas: string;
  surface1: string;
  surface2: string;
  surface3: string;
  // Semantic aliases matching desktop-gpui/src/theme.rs
  rail: string;
  surface: string;
  raised: string;
  sunk: string;
  // 4-tier ink hierarchy
  ink: string;
  soft: string;
  muted: string;
  inkFaint: string;
  // 3-step 1px hairline border tokens
  hairlineSubtle: string;
  line: string;
  lineStrong: string;
  // Monochrome primary accent
  accent: string;
  accentInk: string;
  // Interference status tokens (Ice / Mineral / Sand / Oxide)
  infoBg: string;
  infoInk: string;
  okBg: string;
  okInk: string;
  warnBg: string;
  warnInk: string;
  dangerBg: string;
  dangerInk: string;
  unreadDot: string;
  amberDot: string;
  backdrop: string;
}

/**
 * Exact Interference v1.0 Light & Dark design tokens matching DESIGN.md
 * and desktop-gpui/src/theme.rs.
 */
export const LIGHT_PALETTE: EignaThemePalette = {
  mode: "light",
  canvas: "#ffffff",
  surface1: "#f7f8fa",
  surface2: "#f2f3f5",
  surface3: "#e8eaee",
  rail: "#f7f8fa",
  surface: "#f2f3f5",
  raised: "#ffffff",
  sunk: "#e8eaee",
  ink: "#0d0e10",
  soft: "#3a3e45",
  muted: "#6b7079",
  inkFaint: "#8c919b",
  hairlineSubtle: "rgba(13,14,16,0.08)",
  line: "rgba(13,14,16,0.12)",
  lineStrong: "rgba(13,14,16,0.22)",
  accent: "#0d0e10",
  accentInk: "#ffffff",
  infoBg: "#eaf1f7",
  infoInk: "#3e5a73",
  okBg: "#e7efec",
  okInk: "#3f5a52",
  warnBg: "#f2ece3",
  warnInk: "#6b5a43",
  dangerBg: "#f4e9e6",
  dangerInk: "#7a3f35",
  unreadDot: "#3e5a73",
  amberDot: "#6b5a43",
  backdrop: "rgba(13,14,16,0.36)",
};

export const DARK_PALETTE: EignaThemePalette = {
  mode: "dark",
  canvas: "#0d0e10",
  surface1: "#14161a",
  surface2: "#1b1d21",
  surface3: "#23262b",
  rail: "#14161a",
  surface: "#1b1d21",
  raised: "#1b1d21",
  sunk: "#23262b",
  ink: "#ffffff",
  soft: "#d5d8dc",
  muted: "#8e939c",
  inkFaint: "#636871",
  hairlineSubtle: "rgba(255,255,255,0.08)",
  line: "rgba(255,255,255,0.12)",
  lineStrong: "rgba(255,255,255,0.20)",
  accent: "#ffffff",
  accentInk: "#0d0e10",
  infoBg: "#1c232a",
  infoInk: "#9db6cc",
  okBg: "#1b2421",
  okInk: "#93ada4",
  warnBg: "#24201b",
  warnInk: "#b9a68c",
  dangerBg: "#271d1b",
  dangerInk: "#c08e85",
  unreadDot: "#9db6cc",
  amberDot: "#b9a68c",
  backdrop: "rgba(0,0,0,0.62)",
};

export interface BrandThemePalette {
  primary: string;
  accent: string;
  bg: string;
}

export const EIGNA_DEFAULT_BRAND_PALETTE: BrandThemePalette = {
  primary: "#101114",
  accent: "#fafafa",
  bg: "#ffffff",
};

export type RgbTuple = readonly [number, number, number];

export function normalizeHexColor(raw: string): string | null {
  const trimmed = raw.trim();
  const hex = trimmed.startsWith("#") ? trimmed.slice(1) : trimmed;
  if (!/^[0-9a-fA-F]{6}$/.test(hex)) {
    return null;
  }
  return `#${hex.toLowerCase()}`;
}

export function validateBrandThemePalette(
  palette: BrandThemePalette
): { ok: true; value: BrandThemePalette } | { ok: false; error: string } {
  const primary = normalizeHexColor(palette.primary);
  if (!primary) {
    return {
      ok: false,
      error: `Invalid primary hex color "${palette.primary.trim()}" (expected #RRGGBB).`,
    };
  }
  const accent = normalizeHexColor(palette.accent);
  if (!accent) {
    return {
      ok: false,
      error: `Invalid accent hex color "${palette.accent.trim()}" (expected #RRGGBB).`,
    };
  }
  const bg = normalizeHexColor(palette.bg);
  if (!bg) {
    return {
      ok: false,
      error: `Invalid background hex color "${palette.bg.trim()}" (expected #RRGGBB).`,
    };
  }
  return { ok: true, value: { primary, accent, bg } };
}

export function parseHexRgb(hex: string): RgbTuple | null {
  const norm = normalizeHexColor(hex);
  if (!norm) return null;
  const r = Number.parseInt(norm.slice(1, 3), 16);
  const g = Number.parseInt(norm.slice(3, 5), 16);
  const b = Number.parseInt(norm.slice(5, 7), 16);
  return [r, g, b];
}

export function rgbToHex(rgb: RgbTuple): string {
  const toByte = (v: number) =>
    Math.max(0, Math.min(255, Math.round(v)))
      .toString(16)
      .padStart(2, "0");
  return `#${toByte(rgb[0])}${toByte(rgb[1])}${toByte(rgb[2])}`;
}

function srgbChannelToLinear(channel: number): number {
  const c = channel / 255;
  return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
}

/** WCAG 2.1 relative luminance in `[0.0, 1.0]`. */
export function relativeLuminance(rgb: RgbTuple): number {
  return (
    0.2126 * srgbChannelToLinear(rgb[0]) +
    0.7152 * srgbChannelToLinear(rgb[1]) +
    0.0722 * srgbChannelToLinear(rgb[2])
  );
}

/** WCAG 2.1 contrast ratio in `[1.0, 21.0]`. */
export function wcagContrastRatio(a: RgbTuple, b: RgbTuple): number {
  const la = relativeLuminance(a);
  const lb = relativeLuminance(b);
  const hi = Math.max(la, lb);
  const lo = Math.min(la, lb);
  return (hi + 0.05) / (lo + 0.05);
}

/** Picks `#050505` or `#ffffff` ink maximizing WCAG contrast (`>= 4.5:1`). */
export function bestContrastInk(bg: RgbTuple): RgbTuple {
  const darkInk: RgbTuple = [0x05, 0x05, 0x05];
  const lightInk: RgbTuple = [0xff, 0xff, 0xff];
  return wcagContrastRatio(bg, darkInk) >= wcagContrastRatio(bg, lightInk)
    ? darkInk
    : lightInk;
}

function mixRgb(a: RgbTuple, b: RgbTuple, t: number): RgbTuple {
  const clamped = Math.max(0, Math.min(1, t));
  const mix = (ca: number, cb: number) =>
    Math.max(0, Math.min(255, Math.round(ca * (1 - clamped) + cb * clamped)));
  return [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])];
}

function scaleRgbToDarkCanvas(primary: RgbTuple): RgbTuple {
  const lum = relativeLuminance(primary);
  if (lum <= 0.035) {
    // Deep signature brand dark (for example Edel Finance #041914): preserve signature tone.
    return mixRgb(primary, [0x07, 0x09, 0x0b], 0.12);
  }
  const targetScale = Math.max(0.12, Math.min(0.42, Math.sqrt(0.018 / lum)));
  const scaled: RgbTuple = [
    Math.max(4, Math.min(38, Math.round(primary[0] * targetScale))),
    Math.max(4, Math.min(38, Math.round(primary[1] * targetScale))),
    Math.max(4, Math.min(38, Math.round(primary[2] * targetScale))),
  ];
  return mixRgb([0x0b, 0x0d, 0x10], scaled, 0.65);
}

function ensureDarkModeAccent(accent: RgbTuple): RgbTuple {
  const lum = relativeLuminance(accent);
  if (lum >= 0.2) {
    return accent;
  }
  return mixRgb(accent, [0xf2, 0xf5, 0xf8], 0.55);
}

function ensureLightModePrimary(primary: RgbTuple): RgbTuple {
  const lum = relativeLuminance(primary);
  if (lum <= 0.35) {
    return primary;
  }
  return mixRgb(primary, [0x0d, 0x0e, 0x10], 0.62);
}

export function paletteForMode(mode: ThemeMode): EignaThemePalette {
  return mode === "dark" ? DARK_PALETTE : LIGHT_PALETTE;
}

/**
 * Resolves the active palette for `mode`, dynamically applying an organization's
 * live brand palette (`primary`, `accent`, `bg`) with luminance-clamped surfaces
 * and strict WCAG AA (`>= 4.5:1`) contrast-safe CTA and info inks.
 * Matches `desktop-gpui/src/theme.rs::EignaBotsTheme::for_mode_and_brand` 1:1.
 */
export function paletteForModeAndBrand(
  mode: ThemeMode,
  brand?: BrandThemePalette | null
): EignaThemePalette {
  const base = paletteForMode(mode);
  if (!brand) return base;
  const primaryRgb = parseHexRgb(brand.primary);
  const accentRgb = parseHexRgb(brand.accent);
  const bgRgb = parseHexRgb(brand.bg);
  if (!primaryRgb || !accentRgb || !bgRgb) return base;

  if (mode === "dark") {
    const c0 = scaleRgbToDarkCanvas(primaryRgb);
    const c1 = mixRgb(c0, [0xff, 0xff, 0xff], 0.032);
    const c2 = mixRgb(c0, [0xff, 0xff, 0xff], 0.068);
    const c3 = mixRgb(c0, [0xff, 0xff, 0xff], 0.112);

    const accentFill = ensureDarkModeAccent(accentRgb);
    const accentInkRgb = bestContrastInk(accentFill);
    const infoBgRgb = mixRgb(c2, accentFill, 0.18);
    const infoInkRgb =
      wcagContrastRatio(infoBgRgb, accentFill) >= 4.5
        ? accentFill
        : mixRgb(accentFill, [0xff, 0xff, 0xff], 0.55);

    const canvas = rgbToHex(c0);
    const surface1 = rgbToHex(c1);
    const surface2 = rgbToHex(c2);
    const surface3 = rgbToHex(c3);

    return {
      ...base,
      canvas,
      surface1,
      surface2,
      surface3,
      rail: surface1,
      surface: surface2,
      raised: surface2,
      sunk: surface3,
      accent: rgbToHex(accentFill),
      accentInk: rgbToHex(accentInkRgb),
      infoBg: rgbToHex(infoBgRgb),
      infoInk: rgbToHex(infoInkRgb),
    };
  }

  const c0 =
    relativeLuminance(bgRgb) >= 0.82
      ? bgRgb
      : mixRgb([0xff, 0xff, 0xff], bgRgb, 0.16);
  const tintAnchor = mixRgb(primaryRgb, [0x6b, 0x70, 0x79], 0.55);
  const c1 = mixRgb(c0, tintAnchor, 0.04);
  const c2 = mixRgb(c0, tintAnchor, 0.075);
  const c3 = mixRgb(c0, tintAnchor, 0.12);

  const ctaFill = ensureLightModePrimary(primaryRgb);
  const ctaInk = bestContrastInk(ctaFill);
  const infoBgRgb = mixRgb(c0, accentRgb, 0.28);
  const infoInkRgb =
    wcagContrastRatio(infoBgRgb, ctaFill) >= 4.5
      ? ctaFill
      : bestContrastInk(infoBgRgb);

  const canvas = rgbToHex(c0);
  const surface1 = rgbToHex(c1);
  const surface2 = rgbToHex(c2);
  const surface3 = rgbToHex(c3);

  return {
    ...base,
    canvas,
    surface1,
    surface2,
    surface3,
    rail: surface1,
    surface: surface2,
    raised: canvas,
    sunk: surface3,
    accent: rgbToHex(ctaFill),
    accentInk: rgbToHex(ctaInk),
    infoBg: rgbToHex(infoBgRgb),
    infoInk: rgbToHex(infoInkRgb),
  };
}

export const FONTS = {
  regular: "Onest-Regular",
  medium: "Onest-Medium",
  semibold: "Onest-SemiBold",
  bold: "Onest-Bold",
} as const;

export const RADII = {
  sm: 8,
  md: 12,
  lg: 16,
  xl: 20,
  pill: 999,
} as const;
