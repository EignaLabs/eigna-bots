//! Embedded official harness brand icons (128x128 RGBA PNG) with theme-aware Light & Dark variants.

use crate::engines::EngineKind;
use crate::theme::{EignaBotsTheme, ThemeMode};
use gpui::{div, img, prelude::*, px, AnyElement, Image, ImageFormat, ObjectFit, Rgba};
use std::sync::{Arc, OnceLock};

struct EmbeddedHarnessAsset {
    key: &'static str,
    light_png: &'static [u8],
    dark_png: &'static [u8],
}

const EMBEDDED_HARNESS_ICONS: [EmbeddedHarnessAsset; 12] = [
    EmbeddedHarnessAsset {
        key: "eigna",
        light_png: include_bytes!("../assets/harnesses/eigna.png"),
        dark_png: include_bytes!("../assets/harnesses/eigna.png"),
    },
    EmbeddedHarnessAsset {
        key: "claude",
        light_png: include_bytes!("../assets/harnesses/claude.png"),
        dark_png: include_bytes!("../assets/harnesses/claude.png"),
    },
    EmbeddedHarnessAsset {
        key: "codex",
        light_png: include_bytes!("../assets/harnesses/codex.png"),
        dark_png: include_bytes!("../assets/harnesses/codex-dark.png"),
    },
    EmbeddedHarnessAsset {
        key: "antigravity",
        light_png: include_bytes!("../assets/harnesses/antigravity.png"),
        dark_png: include_bytes!("../assets/harnesses/antigravity.png"),
    },
    EmbeddedHarnessAsset {
        key: "gemini",
        light_png: include_bytes!("../assets/harnesses/gemini.png"),
        dark_png: include_bytes!("../assets/harnesses/gemini.png"),
    },
    EmbeddedHarnessAsset {
        key: "opencode",
        light_png: include_bytes!("../assets/harnesses/opencode.png"),
        dark_png: include_bytes!("../assets/harnesses/opencode-dark.png"),
    },
    EmbeddedHarnessAsset {
        key: "cursor",
        light_png: include_bytes!("../assets/harnesses/cursor.png"),
        dark_png: include_bytes!("../assets/harnesses/cursor-dark.png"),
    },
    EmbeddedHarnessAsset {
        key: "ollama",
        light_png: include_bytes!("../assets/harnesses/ollama.png"),
        dark_png: include_bytes!("../assets/harnesses/ollama-dark.png"),
    },
    EmbeddedHarnessAsset {
        key: "lmstudio",
        light_png: include_bytes!("../assets/harnesses/lmstudio.png"),
        dark_png: include_bytes!("../assets/harnesses/lmstudio-dark.png"),
    },
    EmbeddedHarnessAsset {
        key: "openrouter",
        light_png: include_bytes!("../assets/harnesses/openrouter.png"),
        dark_png: include_bytes!("../assets/harnesses/openrouter-dark.png"),
    },
    EmbeddedHarnessAsset {
        key: "privatemode",
        light_png: include_bytes!("../assets/harnesses/privatemode.png"),
        dark_png: include_bytes!("../assets/harnesses/privatemode-dark.png"),
    },
    EmbeddedHarnessAsset {
        key: "fallback",
        light_png: include_bytes!("../assets/harnesses/fallback.png"),
        dark_png: include_bytes!("../assets/harnesses/fallback-dark.png"),
    },
];

struct CachedHarnessPair {
    key: &'static str,
    light: Arc<Image>,
    dark: Arc<Image>,
}

static CACHED_HARNESS_ICONS: OnceLock<Vec<CachedHarnessPair>> = OnceLock::new();

fn cached_icons() -> &'static [CachedHarnessPair] {
    CACHED_HARNESS_ICONS.get_or_init(|| {
        EMBEDDED_HARNESS_ICONS
            .iter()
            .map(|asset| CachedHarnessPair {
                key: asset.key,
                light: Arc::new(Image::from_bytes(
                    ImageFormat::Png,
                    asset.light_png.to_vec(),
                )),
                dark: Arc::new(Image::from_bytes(ImageFormat::Png, asset.dark_png.to_vec())),
            })
            .collect()
    })
}

/// Normalizes a harness identifier, CLI name, or provider label into its canonical icon key.
pub fn canonical_harness_icon_key(kind_or_name: &str) -> &'static str {
    let clean = kind_or_name
        .trim()
        .to_ascii_lowercase()
        .replace(['_', ' '], "-");
    match clean.as_str() {
        "eigna" | "eigna-local" | "eigna-local-node" | "local-node" | "eigna-api"
        | "eigna-gateway" | "markets" | "markets-mcp" => "eigna",
        "claude" | "claude-code" | "anthropic" | "local-claude-code" => "claude",
        "codex" | "openai" | "openai-compatible" | "local-codex" => "codex",
        "agy" | "antigravity" | "agy-(antigravity)" | "local-antigravity" => "antigravity",
        "gemini" | "gemini-cli" | "google-gemini" | "local-gemini-cli" => "gemini",
        "opencode" | "open-code" | "local-opencode" => "opencode",
        "cursor" | "cursor-agent" | "local-cursor" => "cursor",
        "ollama" | "local-ollama" => "ollama",
        "lmstudio" | "lm-studio" | "lms" | "local-lm-studio" => "lmstudio",
        "openrouter" | "open-router" => "openrouter",
        "privatemode" | "private-mode" => "privatemode",
        _ => "fallback",
    }
}

/// Maps a typed [`EngineKind`] directly to its canonical embedded brand icon key.
pub fn harness_icon_key_for_kind(kind: EngineKind) -> &'static str {
    match kind {
        EngineKind::Eigna | EngineKind::EignaLocal => "eigna",
        EngineKind::ClaudeCode | EngineKind::Anthropic => "claude",
        EngineKind::Codex | EngineKind::OpenAi | EngineKind::OpenAiCompatible => "codex",
        EngineKind::Antigravity => "antigravity",
        EngineKind::GeminiCli | EngineKind::GoogleGemini => "gemini",
        EngineKind::OpenCode => "opencode",
        EngineKind::Cursor => "cursor",
        EngineKind::Ollama => "ollama",
        EngineKind::LmStudio => "lmstudio",
        EngineKind::OpenRouter => "openrouter",
        EngineKind::Privatemode => "privatemode",
        EngineKind::Custom => "fallback",
    }
}

/// Returns the cached, theme-aware `Arc<gpui::Image>` for any harness identifier or alias.
pub fn harness_icon_for(kind_or_name: &str, mode: ThemeMode) -> Arc<Image> {
    let key = canonical_harness_icon_key(kind_or_name);
    let pair = cached_icons()
        .iter()
        .find(|item| item.key == key)
        .unwrap_or_else(|| {
            cached_icons()
                .last()
                .expect("fallback harness icon is always embedded")
        });
    match mode {
        ThemeMode::Light => Arc::clone(&pair.light),
        ThemeMode::Dark => Arc::clone(&pair.dark),
    }
}

/// Returns the cached, theme-aware `Arc<gpui::Image>` for an [`EngineKind`].
pub fn harness_icon_for_kind(kind: EngineKind, mode: ThemeMode) -> Arc<Image> {
    harness_icon_for(harness_icon_key_for_kind(kind), mode)
}

/// Renders a Zed / OpenBot-style 34x34 rounded bordered surface tile with the crisp 20x20
/// brand mark centered inside (or full-bleed rounded mark for Eigna).
pub fn render_harness_logo_tile(
    kind: EngineKind,
    theme: &EignaBotsTheme,
    mode: ThemeMode,
) -> AnyElement {
    let icon = harness_icon_for_kind(kind, mode);
    if matches!(kind, EngineKind::Eigna | EngineKind::EignaLocal) {
        return div()
            .size(px(34.0))
            .flex_shrink_0()
            .rounded(px(9.0))
            .overflow_hidden()
            .border_1()
            .border_color(theme.line)
            .child(
                img(icon)
                    .size_full()
                    .rounded(px(8.0))
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element();
    }

    div()
        .size(px(34.0))
        .flex_shrink_0()
        .rounded(px(9.0))
        .bg(theme.surface_2)
        .border_1()
        .border_color(theme.line)
        .flex()
        .items_center()
        .justify_center()
        .child(img(icon).size(px(20.0)).object_fit(ObjectFit::Contain))
        .into_any_element()
}

/// Renders a compact inline harness logo (for composer pickers, Bot cards, and chat header pills).
pub fn render_harness_inline_icon(kind: EngineKind, mode: ThemeMode, size_px: f32) -> AnyElement {
    let icon = harness_icon_for_kind(kind, mode);
    let mut el = img(icon).size(px(size_px));
    if matches!(kind, EngineKind::Eigna | EngineKind::EignaLocal) {
        el = el.rounded(px((size_px * 0.25).max(3.0)));
        el.object_fit(ObjectFit::Cover).into_any_element()
    } else {
        el.object_fit(ObjectFit::Contain).into_any_element()
    }
}

/// Renders a crisp 18px circular harness-logo badge positioned at the bottom-right corner of a
/// Bot avatar with a 2px cutout ring matching the surrounding surface.
pub fn render_harness_avatar_badge(
    kind: EngineKind,
    theme: &EignaBotsTheme,
    mode: ThemeMode,
    cutout_ring_bg: Rgba,
) -> AnyElement {
    let icon = harness_icon_for_kind(kind, mode);
    let base = div()
        .absolute()
        .right(px(-3.0))
        .bottom(px(-2.0))
        .size(px(18.0))
        .rounded_full()
        .overflow_hidden()
        .bg(theme.surface_2)
        .border_2()
        .border_color(cutout_ring_bg)
        .flex()
        .items_center()
        .justify_center();

    if matches!(kind, EngineKind::Eigna | EngineKind::EignaLocal) {
        base.child(
            img(icon)
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Cover),
        )
        .into_any_element()
    } else {
        base.child(img(icon).size(px(10.0)).object_fit(ObjectFit::Contain))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_embedded_harness_brand_logos_are_valid_cached_pngs_in_light_and_dark() {
        let mut light_ids = HashSet::new();
        for asset in EMBEDDED_HARNESS_ICONS {
            for (label, bytes) in [("light", asset.light_png), ("dark", asset.dark_png)] {
                assert!(
                    bytes.len() > 400,
                    "harness icon {} ({label}) looks truncated ({} bytes)",
                    asset.key,
                    bytes.len()
                );
                assert_eq!(
                    &bytes[0..8],
                    &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a],
                    "harness icon {} ({label}) must have valid PNG header",
                    asset.key
                );
            }

            let light_a = harness_icon_for(asset.key, ThemeMode::Light);
            let light_b = harness_icon_for(asset.key, ThemeMode::Light);
            assert!(Arc::ptr_eq(&light_a, &light_b));
            assert_eq!(light_a.format, ImageFormat::Png);
            assert!(light_ids.insert(light_a.id()));

            let dark = harness_icon_for(asset.key, ThemeMode::Dark);
            assert_eq!(dark.format, ImageFormat::Png);
        }
        assert_eq!(light_ids.len(), 12);
    }

    #[test]
    fn every_known_harness_kind_and_alias_resolves_to_expected_brand_asset() {
        let required_aliases = [
            ("eigna", "eigna"),
            ("claude", "claude"),
            ("claude-code", "claude"),
            ("codex", "codex"),
            ("agy", "antigravity"),
            ("antigravity", "antigravity"),
            ("gemini", "gemini"),
            ("gemini-cli", "gemini"),
            ("opencode", "opencode"),
            ("cursor", "cursor"),
            ("ollama", "ollama"),
            ("lmstudio", "lmstudio"),
            ("openrouter", "openrouter"),
            ("privatemode", "privatemode"),
            ("windsurf", "fallback"),
            ("aider", "fallback"),
        ];
        for (alias, expected_key) in required_aliases {
            assert_eq!(canonical_harness_icon_key(alias), expected_key);
            let light = harness_icon_for(alias, ThemeMode::Light);
            let dark = harness_icon_for(alias, ThemeMode::Dark);
            assert_eq!(light.format, ImageFormat::Png);
            assert_eq!(dark.format, ImageFormat::Png);
        }

        // Monochrome logos must differ between Light & Dark so they never vanish on dark surfaces.
        for key in [
            "codex", "opencode", "cursor", "ollama", "lmstudio", "fallback",
        ] {
            let light = harness_icon_for(key, ThemeMode::Light);
            let dark = harness_icon_for(key, ThemeMode::Dark);
            assert_ne!(
                light.id(),
                dark.id(),
                "monochrome harness logo {key} must have distinct Light and Dark variants"
            );
        }

        // Typed EngineKind mapping covers every variant cleanly.
        assert_eq!(harness_icon_key_for_kind(EngineKind::Eigna), "eigna");
        assert_eq!(harness_icon_key_for_kind(EngineKind::ClaudeCode), "claude");
        assert_eq!(harness_icon_key_for_kind(EngineKind::Codex), "codex");
        assert_eq!(
            harness_icon_key_for_kind(EngineKind::Antigravity),
            "antigravity"
        );
        assert_eq!(harness_icon_key_for_kind(EngineKind::GeminiCli), "gemini");
        assert_eq!(harness_icon_key_for_kind(EngineKind::OpenCode), "opencode");
        assert_eq!(harness_icon_key_for_kind(EngineKind::Cursor), "cursor");
        assert_eq!(harness_icon_key_for_kind(EngineKind::Custom), "fallback");
    }
}
