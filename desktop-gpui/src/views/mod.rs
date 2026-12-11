use std::path::{Path, PathBuf};

use gpui::{div, img, prelude::*, px, svg, AnyElement, ObjectFit, Rgba};

use crate::theme::EIGNA_MARK_ICON_PATH;

pub mod approvals;
pub mod bot_panel;
pub mod canvas;
pub mod chat;
pub mod computer;
pub mod coworkers;
pub mod devices;
pub mod engines;
pub mod forge;
pub mod home;
pub mod imports;
pub mod models;
pub mod onboarding;
pub mod plan_badge;
pub mod plugins;
pub mod routines;
pub mod settings;
pub mod shell;

/// Resolves an organization logo source string to a verified local image file path.
/// Returns `None` for empty strings, non-existent paths, or remote URLs (which fall back to
/// the official Eigna mark until cached locally).
// ponytail: local cached file paths render directly via gpui::img; add disk cache fetch when org logo uploads ship.
pub fn resolve_local_org_logo_path(logo_source: Option<&str>) -> Option<PathBuf> {
    let trimmed = logo_source?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lowered = trimmed.to_ascii_lowercase();
    if lowered.starts_with("http://")
        || lowered.starts_with("https://")
        || lowered.starts_with("data:")
    {
        return None;
    }
    let raw_path = trimmed.strip_prefix("file://").unwrap_or(trimmed);
    let candidate = Path::new(raw_path);
    if candidate.is_file() {
        Some(candidate.to_path_buf())
    } else {
        None
    }
}

/// Renders a crisp rounded-square (`4px` radius) company/organization logo slot.
/// Uses the org's cached local brand logo when available, and always defaults to the
/// official embedded Eigna mark (`icons/eigna-mark.svg`) — never a blank box or initials.
pub fn render_org_logo_badge(
    logo_source: Option<&str>,
    size_px: f32,
    tint: Rgba,
    bg: Rgba,
    border: Rgba,
) -> AnyElement {
    if let Some(path) = resolve_local_org_logo_path(logo_source) {
        return div()
            .size(px(size_px))
            .rounded(px(4.0))
            .bg(bg)
            .border_1()
            .border_color(border)
            .flex_shrink_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(
                img(path)
                    .size(px(size_px))
                    .rounded(px(4.0))
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element();
    }

    let mark_size = (size_px - 4.0).max(10.0);
    div()
        .size(px(size_px))
        .rounded(px(4.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            svg()
                .path(EIGNA_MARK_ICON_PATH)
                .size(px(mark_size))
                .text_color(tint),
        )
        .into_any_element()
}

#[cfg(test)]
mod org_logo_tests {
    use super::*;

    #[test]
    fn resolve_local_org_logo_path_accepts_existing_local_file_and_rejects_missing_or_remote() {
        assert_eq!(resolve_local_org_logo_path(None), None);
        assert_eq!(resolve_local_org_logo_path(Some("")), None);
        assert_eq!(resolve_local_org_logo_path(Some("   ")), None);
        assert_eq!(
            resolve_local_org_logo_path(Some("https://cdn.eigna.ai/logo.png")),
            None
        );
        assert_eq!(
            resolve_local_org_logo_path(Some("data:image/png;base64,AAAA")),
            None
        );
        assert_eq!(
            resolve_local_org_logo_path(Some("/nonexistent/eigna-org-logo-12345.png")),
            None
        );

        let dir = std::env::temp_dir().join(format!("eigna-org-logo-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("acme.png");
        std::fs::write(&file, b"png").expect("write temp logo");

        let plain = file.to_string_lossy().to_string();
        assert_eq!(
            resolve_local_org_logo_path(Some(&plain)),
            Some(file.clone())
        );
        let file_uri = format!("file://{plain}");
        assert_eq!(
            resolve_local_org_logo_path(Some(&file_uri)),
            Some(file.clone())
        );

        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir(&dir);
    }
}
