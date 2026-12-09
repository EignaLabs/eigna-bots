//! Embedded company brand icons (128x128 PNG) for Eigna Bots Plugins.

use gpui::{Image, ImageFormat};
use std::sync::{Arc, OnceLock};

const EMBEDDED_PLUGIN_ICONS: [(&str, &[u8]); 15] = [
    ("github", include_bytes!("../assets/plugins/github.png")),
    ("slack", include_bytes!("../assets/plugins/slack.png")),
    ("linear", include_bytes!("../assets/plugins/linear.png")),
    ("notion", include_bytes!("../assets/plugins/notion.png")),
    ("jira", include_bytes!("../assets/plugins/jira.png")),
    ("hubspot", include_bytes!("../assets/plugins/hubspot.png")),
    ("stripe", include_bytes!("../assets/plugins/stripe.png")),
    (
        "google-drive",
        include_bytes!("../assets/plugins/google-drive.png"),
    ),
    ("gmail", include_bytes!("../assets/plugins/gmail.png")),
    ("figma", include_bytes!("../assets/plugins/figma.png")),
    ("blender", include_bytes!("../assets/plugins/blender.png")),
    ("discord", include_bytes!("../assets/plugins/discord.png")),
    ("postgres", include_bytes!("../assets/plugins/postgres.png")),
    ("eigna", include_bytes!("../assets/plugins/eigna.png")),
    (
        "edel-markets",
        include_bytes!("../assets/plugins/edel-markets.png"),
    ),
];

static CACHED_PLUGIN_ICONS: OnceLock<Vec<(&'static str, Arc<Image>)>> = OnceLock::new();

fn cached_icons() -> &'static [(&'static str, Arc<Image>)] {
    CACHED_PLUGIN_ICONS.get_or_init(|| {
        EMBEDDED_PLUGIN_ICONS
            .iter()
            .map(|(slug, bytes)| {
                (
                    *slug,
                    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())),
                )
            })
            .collect()
    })
}

/// Normalizes a plugin slug or display name into its canonical embedded brand icon key.
pub fn canonical_plugin_icon_key(slug_or_name: &str) -> Option<&'static str> {
    let clean = slug_or_name
        .trim()
        .to_ascii_lowercase()
        .replace(['_', ' '], "-");
    match clean.as_str() {
        "github" | "github-issues" | "plg-github" => Some("github"),
        "slack" | "plg-slack" => Some("slack"),
        "linear" | "plg-linear" => Some("linear"),
        "notion" | "plg-notion" => Some("notion"),
        "jira" | "atlassian-jira" | "plg-jira" => Some("jira"),
        "hubspot" | "plg-hubspot" => Some("hubspot"),
        "stripe" | "plg-stripe" => Some("stripe"),
        "google-drive" | "googledrive" | "gdrive" | "plg-google-drive" => Some("google-drive"),
        "gmail" | "google-mail" | "googlemail" | "plg-gmail" => Some("gmail"),
        "figma" | "plg-figma" | "figma-mcp" => Some("figma"),
        "blender" | "plg-blender" | "blender-mcp" => Some("blender"),
        "discord" | "plg-discord" => Some("discord"),
        "postgres" | "postgresql" | "pg" | "plg-postgres" => Some("postgres"),
        "eigna" | "eigna-markets" => Some("eigna"),
        "edel" | "edel-markets" | "edel-markets-mcp" | "plg-edel-markets" | "markets"
        | "markets-mcp" => Some("edel-markets"),
        _ => None,
    }
}

/// Returns a cached in-memory `Arc<gpui::Image>` for the plugin's real brand icon if bundled,
/// or `None` for custom/third-party plugins that should render a clean monogram fallback.
pub fn plugin_icon_for(slug_or_name: &str) -> Option<Arc<Image>> {
    let key = canonical_plugin_icon_key(slug_or_name)?;
    cached_icons()
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, img)| Arc::clone(img))
}

/// Vector SVG icon specification for built-in plugins backed by embedded SVGs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginVectorIcon {
    pub svg_path: &'static str,
    pub bg_rgb: u32,
    pub fg_rgb: u32,
}

/// Resolves an embedded vector SVG brand icon for plugins shipped as crisp SVGs.
pub fn plugin_vector_icon_for(slug_or_name: &str) -> Option<PluginVectorIcon> {
    let clean = slug_or_name
        .trim()
        .to_ascii_lowercase()
        .replace(['_', ' '], "-");
    match clean.as_str() {
        "google-workspace" | "googleworkspace" | "workspace" | "plg-google-workspace" => {
            Some(PluginVectorIcon {
                svg_path: "icons/plugin-google-workspace.svg",
                bg_rgb: 0x1a73e8,
                fg_rgb: 0xffffff,
            })
        }
        "google-calendar" | "googlecalendar" | "gcal" | "calendar" | "plg-google-calendar" => {
            Some(PluginVectorIcon {
                svg_path: "icons/plugin-google-calendar.svg",
                bg_rgb: 0x1a73e8,
                fg_rgb: 0xffffff,
            })
        }
        "google-sheets" | "googlesheets" | "gsheets" | "sheets" | "plg-google-sheets" => {
            Some(PluginVectorIcon {
                svg_path: "icons/plugin-google-sheets.svg",
                bg_rgb: 0x0f9d58,
                fg_rgb: 0xffffff,
            })
        }
        "whatsapp" | "whatsapp-business" | "whatsapp-business-mcp" | "plg-whatsapp" => {
            Some(PluginVectorIcon {
                svg_path: "icons/plugin-whatsapp.svg",
                bg_rgb: 0x1ea952,
                fg_rgb: 0xffffff,
            })
        }
        "telegram" | "telegram-bot" | "plg-telegram" => Some(PluginVectorIcon {
            svg_path: "icons/plugin-telegram.svg",
            bg_rgb: 0x26a5e4,
            fg_rgb: 0xffffff,
        }),
        "signal" | "signal-cli" | "plg-signal" => Some(PluginVectorIcon {
            svg_path: "icons/plugin-signal.svg",
            bg_rgb: 0x3a76f0,
            fg_rgb: 0xffffff,
        }),
        "zernio" | "plg-zernio" => Some(PluginVectorIcon {
            svg_path: "icons/plugin-zernio.svg",
            bg_rgb: 0x5b5ce6,
            fg_rgb: 0xffffff,
        }),
        "x" | "twitter" | "x-api" | "plg-x" => Some(PluginVectorIcon {
            svg_path: "icons/plugin-x.svg",
            bg_rgb: 0x121418,
            fg_rgb: 0xffffff,
        }),
        "higgsfield" | "plg-higgsfield" => Some(PluginVectorIcon {
            svg_path: "icons/plugin-higgsfield.svg",
            bg_rgb: 0x7c3aed,
            fg_rgb: 0xffffff,
        }),
        "onepassword" | "1password" | "1password-connect" | "op" | "plg-onepassword" => {
            Some(PluginVectorIcon {
                svg_path: "icons/plugin-onepassword.svg",
                bg_rgb: 0x0572ec,
                fg_rgb: 0xffffff,
            })
        }
        _ => None,
    }
}

/// Computes a 1-2 character uppercase fallback monogram for unknown custom plugins.
pub fn plugin_fallback_monogram(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return "PL".into();
    }
    if words.len() == 1 {
        return words[0].chars().take(2).collect::<String>().to_uppercase();
    }
    let a = words[0].chars().next().unwrap_or('P');
    let b = words[1].chars().next().unwrap_or('L');
    format!("{a}{b}").to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_fifteen_embedded_plugin_brand_icons_are_valid_cached_pngs() {
        let mut seen = HashSet::new();
        for (slug, bytes) in EMBEDDED_PLUGIN_ICONS {
            assert!(bytes.len() > 500, "icon {slug} looks truncated");
            assert_eq!(
                &bytes[0..8],
                &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a],
                "icon {slug} must have valid PNG header"
            );
            let a = plugin_icon_for(slug).expect("icon must resolve");
            let b = plugin_icon_for(slug).expect("icon must resolve");
            assert!(Arc::ptr_eq(&a, &b));
            assert_eq!(a.format, ImageFormat::Png);
            assert!(seen.insert(a.id()));
        }
        assert_eq!(seen.len(), 15);
    }

    #[test]
    fn resolves_plugin_slug_aliases_and_custom_fallback_monograms() {
        assert_eq!(
            canonical_plugin_icon_key("Google Drive"),
            Some("google-drive")
        );
        assert_eq!(
            canonical_plugin_icon_key("googledrive"),
            Some("google-drive")
        );
        assert_eq!(canonical_plugin_icon_key("postgresql"), Some("postgres"));
        assert_eq!(canonical_plugin_icon_key("Eigna"), Some("eigna"));
        assert_eq!(
            canonical_plugin_icon_key("Markets MCP"),
            Some("edel-markets")
        );
        assert_eq!(
            canonical_plugin_icon_key("Edel Markets"),
            Some("edel-markets")
        );
        assert_eq!(
            canonical_plugin_icon_key("edel-markets"),
            Some("edel-markets")
        );
        assert!(plugin_icon_for("edel-markets").is_some());
        assert_ne!(
            plugin_icon_for("edel-markets").unwrap().id(),
            plugin_icon_for("eigna").unwrap().id()
        );
        assert_eq!(canonical_plugin_icon_key("figma"), Some("figma"));
        assert_eq!(canonical_plugin_icon_key("Figma MCP"), Some("figma"));
        assert_eq!(canonical_plugin_icon_key("blender"), Some("blender"));
        assert_eq!(canonical_plugin_icon_key("plg-blender"), Some("blender"));
        assert_eq!(canonical_plugin_icon_key("Blender MCP"), Some("blender"));
        assert!(plugin_icon_for("figma").is_some());
        assert!(plugin_icon_for("blender").is_some());
        assert_eq!(canonical_plugin_icon_key("unknown-custom-tool"), None);
        assert!(plugin_icon_for("unknown-custom-tool").is_none());

        assert_eq!(plugin_fallback_monogram("Custom Webhook"), "CW");
        assert_eq!(plugin_fallback_monogram("Datadog"), "DA");
        assert_eq!(plugin_fallback_monogram(""), "PL");
    }

    #[test]
    fn resolves_all_v0180_vector_plugin_icons_from_embedded_assets() {
        use crate::theme::EmbeddedAssets;
        use gpui::AssetSource;

        let assets = EmbeddedAssets;
        let slugs = [
            "google-workspace",
            "google-calendar",
            "google-sheets",
            "whatsapp",
            "telegram",
            "signal",
            "zernio",
            "x",
            "higgsfield",
            "onepassword",
        ];
        for slug in slugs {
            let icon = plugin_vector_icon_for(slug)
                .unwrap_or_else(|| panic!("expected vector icon for {slug}"));
            let bytes = assets
                .load(icon.svg_path)
                .expect("asset source error")
                .unwrap_or_else(|| panic!("missing embedded svg {}", icon.svg_path));
            let svg = std::str::from_utf8(&bytes).unwrap();
            assert!(svg.contains("<svg ") && svg.contains("</svg>"));
        }
        assert!(plugin_vector_icon_for("1Password").is_some());
        assert!(plugin_vector_icon_for("WhatsApp Business").is_some());
    }
}
