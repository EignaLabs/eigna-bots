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

export function paletteForMode(mode: ThemeMode): EignaThemePalette {
  return mode === "dark" ? DARK_PALETTE : LIGHT_PALETTE;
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
