use gpui::{rgb, rgba, App, Global, Rgba};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

const ONEST_REGULAR_TTF: &[u8] = include_bytes!("../assets/fonts/Onest-Regular.ttf");
const ONEST_MEDIUM_TTF: &[u8] = include_bytes!("../assets/fonts/Onest-Medium.ttf");
const ONEST_SEMIBOLD_TTF: &[u8] = include_bytes!("../assets/fonts/Onest-SemiBold.ttf");
const ONEST_BOLD_TTF: &[u8] = include_bytes!("../assets/fonts/Onest-Bold.ttf");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
}

impl Global for ThemeMode {}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Eigna Interference v1.0 theme tokens synchronized with `DESIGN.md` and `mobile/src/theme/tokens.ts`.
///
/// 4-step surface ladder (`canvas` -> `surface_1` -> `surface_2` -> `surface_3`),
/// 4-tier ink hierarchy (`ink`, `soft`, `muted`, `ink_faint`),
/// 3-step 1 px hairline borders (`hairline_subtle`, `line`, `line_strong`),
/// and Interference status chips (`Ice`, `Mineral`, `Sand`, `Oxide`) always paired with words.
#[derive(Debug, Clone, Copy)]
pub struct EignaBotsTheme {
    pub mode: ThemeMode,
    // 4-step surface elevation ladder
    pub canvas: Rgba,
    pub surface_1: Rgba,
    pub surface_2: Rgba,
    pub surface_3: Rgba,
    // Semantic surface aliases used across views
    pub rail: Rgba,
    pub surface: Rgba,
    pub raised: Rgba,
    pub sunk: Rgba,
    // 4-tier ink hierarchy
    pub ink: Rgba,
    pub soft: Rgba,
    pub muted: Rgba,
    pub ink_faint: Rgba,
    // 3-step 1px hairlines
    pub hairline_subtle: Rgba,
    pub line: Rgba,
    pub line_strong: Rgba,
    // Monochrome primary accent
    pub accent: Rgba,
    pub accent_ink: Rgba,
    // Interference status tokens (Ice / Mineral / Sand / Oxide)
    pub info_bg: Rgba,
    pub info_ink: Rgba,
    pub ok_bg: Rgba,
    pub ok_ink: Rgba,
    pub warn_bg: Rgba,
    pub warn_ink: Rgba,
    pub danger_bg: Rgba,
    pub danger_ink: Rgba,
}

/// Bundled Eigna brand font family (Onest, OFL 1.1) registered into GPUI across macOS,
/// Windows, and Linux as four static weights (400, 500, 600, 700) so CoreText, DirectWrite,
/// and cosmic-text never collapse variable-font weights into a single face.
pub fn ui_font_family() -> &'static str {
    "Onest"
}

/// Tabular monospace font family for timers, transcript timestamps, SHA-256 fingerprints,
/// and protocol URIs (`IBM Plex Mono` in `DESIGN.md` with guaranteed macOS `Menlo` fallback).
pub fn ui_mono_font_family() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "Menlo"
    }
    #[cfg(not(target_os = "macos"))]
    {
        "IBM Plex Mono"
    }
}

/// Static Onest font slices embedded in the binary for zero-filesystem-dependency loading.
pub fn embedded_brand_fonts() -> Vec<Cow<'static, [u8]>> {
    vec![
        Cow::Borrowed(ONEST_REGULAR_TTF),
        Cow::Borrowed(ONEST_MEDIUM_TTF),
        Cow::Borrowed(ONEST_SEMIBOLD_TTF),
        Cow::Borrowed(ONEST_BOLD_TTF),
    ]
}

/// Registers the bundled Onest font family with GPUI's platform text system before opening windows.
pub fn load_brand_fonts(cx: &App) {
    let _ = cx.text_system().add_fonts(embedded_brand_fonts());
}

impl EignaBotsTheme {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    pub fn light() -> Self {
        let canvas = rgb(0xffffff);
        let surface_1 = rgb(0xf7f8fa);
        let surface_2 = rgb(0xf2f3f5);
        let surface_3 = rgb(0xe8eaee);

        Self {
            mode: ThemeMode::Light,
            canvas,
            surface_1,
            surface_2,
            surface_3,
            rail: surface_1,
            surface: surface_2,
            raised: canvas,
            sunk: surface_3,
            ink: rgb(0x0d0e10),
            soft: rgb(0x3a3e45),
            muted: rgb(0x6b7079),
            ink_faint: rgb(0x8c919b),
            hairline_subtle: rgba(0x0d0e1014),
            line: rgba(0x0d0e101f),
            line_strong: rgba(0x0d0e1038),
            accent: rgb(0x0d0e10),
            accent_ink: rgb(0xffffff),
            info_bg: rgb(0xeaf1f7),
            info_ink: rgb(0x3e5a73),
            ok_bg: rgb(0xe7efec),
            ok_ink: rgb(0x3f5a52),
            warn_bg: rgb(0xf2ece3),
            warn_ink: rgb(0x6b5a43),
            danger_bg: rgb(0xf4e9e6),
            danger_ink: rgb(0x7a3f35),
        }
    }

    pub fn dark() -> Self {
        let canvas = rgb(0x0d0e10);
        let surface_1 = rgb(0x14161a);
        let surface_2 = rgb(0x1b1d21);
        let surface_3 = rgb(0x23262b);

        Self {
            mode: ThemeMode::Dark,
            canvas,
            surface_1,
            surface_2,
            surface_3,
            rail: surface_1,
            surface: surface_2,
            raised: surface_2,
            sunk: surface_3,
            ink: rgb(0xffffff),
            soft: rgb(0xd5d8dc),
            muted: rgb(0x8e939c),
            ink_faint: rgb(0x636871),
            hairline_subtle: rgba(0xffffff14),
            line: rgba(0xffffff1f),
            line_strong: rgba(0xffffff33),
            accent: rgb(0xffffff),
            accent_ink: rgb(0x0d0e10),
            info_bg: rgba(0x9db6cc24),
            info_ink: rgb(0x9db6cc),
            ok_bg: rgba(0x93ada426),
            ok_ink: rgb(0x93ada4),
            warn_bg: rgba(0xb9a68c26),
            warn_ink: rgb(0xb9a68c),
            danger_bg: rgba(0xc08e8529),
            danger_ink: rgb(0xc08e85),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_toggle_and_interference_surface_ladder_match_design_md() {
        assert_eq!(ThemeMode::Light.toggle(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.toggle(), ThemeMode::Light);

        let light = EignaBotsTheme::for_mode(ThemeMode::Light);
        assert_eq!(light.canvas, rgb(0xffffff));
        assert_eq!(light.surface_1, rgb(0xf7f8fa));
        assert_eq!(light.surface_2, rgb(0xf2f3f5));
        assert_eq!(light.surface_3, rgb(0xe8eaee));
        assert_eq!(light.ink, rgb(0x0d0e10));
        assert_eq!(light.soft, rgb(0x3a3e45));
        assert_eq!(light.muted, rgb(0x6b7079));
        assert_eq!(light.ink_faint, rgb(0x8c919b));
        assert_eq!(light.ok_ink, rgb(0x3f5a52));
        assert_eq!(light.warn_ink, rgb(0x6b5a43));
        assert_eq!(light.danger_ink, rgb(0x7a3f35));

        let dark = EignaBotsTheme::for_mode(ThemeMode::Dark);
        assert_eq!(dark.canvas, rgb(0x0d0e10));
        assert_eq!(dark.surface_1, rgb(0x14161a));
        assert_eq!(dark.surface_2, rgb(0x1b1d21));
        assert_eq!(dark.surface_3, rgb(0x23262b));
        assert_eq!(dark.ink, rgb(0xffffff));
        assert_eq!(dark.soft, rgb(0xd5d8dc));
        assert_eq!(dark.muted, rgb(0x8e939c));
        assert_eq!(dark.ink_faint, rgb(0x636871));
        assert_eq!(dark.info_ink, rgb(0x9db6cc));
        assert_eq!(dark.ok_ink, rgb(0x93ada4));
        assert_eq!(dark.warn_ink, rgb(0xb9a68c));
        assert_eq!(dark.danger_ink, rgb(0xc08e85));
    }

    #[test]
    fn brand_font_is_onest_with_four_valid_truetype_weights() {
        assert_eq!(ui_font_family(), "Onest");
        assert!(!ui_mono_font_family().is_empty());
        let fonts = embedded_brand_fonts();
        assert_eq!(fonts.len(), 4);
        for font in fonts {
            assert!(font.len() > 10_000, "embedded Onest font looks truncated");
            assert_eq!(
                &font[..4],
                &[0x00, 0x01, 0x00, 0x00],
                "expected valid TrueType sfnt header"
            );
        }
    }
}
