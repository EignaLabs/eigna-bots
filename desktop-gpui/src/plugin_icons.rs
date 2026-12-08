//! Embedded company brand icons (128x128 PNG) for Eigna Bots Plugins.

use gpui::{Image, ImageFormat};
use std::sync::{Arc, OnceLock};

const EMBEDDED_PLUGIN_ICONS: [(&str, &[u8]); 13] = [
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
    ("discord", include_bytes!("../assets/plugins/discord.png")),
    ("postgres", include_bytes!("../assets/plugins/postgres.png")),
    ("eigna", include_bytes!("../assets/plugins/eigna.png")),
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
        "figma" | "plg-figma" => Some("figma"),
        "discord" | "plg-discord" => Some("discord"),
        "postgres" | "postgresql" | "pg" | "plg-postgres" => Some("postgres"),
        "eigna" | "markets" | "markets-mcp" | "eigna-markets" | "edel-markets-mcp"
        | "edel-markets" => Some("eigna"),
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
    fn all_thirteen_embedded_plugin_brand_icons_are_valid_cached_pngs() {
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
        assert_eq!(seen.len(), 13);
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
        assert_eq!(canonical_plugin_icon_key("Markets MCP"), Some("eigna"));
        assert_eq!(canonical_plugin_icon_key("Edel Markets MCP"), Some("eigna"));
        assert_eq!(canonical_plugin_icon_key("unknown-custom-tool"), None);
        assert!(plugin_icon_for("unknown-custom-tool").is_none());

        assert_eq!(plugin_fallback_monogram("Custom Webhook"), "CW");
        assert_eq!(plugin_fallback_monogram("Datadog"), "DA");
        assert_eq!(plugin_fallback_monogram(""), "PL");
    }
}
