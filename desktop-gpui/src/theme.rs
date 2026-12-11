use crate::api::BrandThemePalette;
use crate::engines::EngineKind;
use gpui::{rgb, rgba, App, AssetSource, Global, RenderImage, Rgba, SharedString};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

const INTER_REGULAR_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const INTER_BOLD_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-Bold.ttf");

const GEIST_REGULAR_TTF: &[u8] = include_bytes!("../assets/fonts/Geist-Regular.ttf");
const GEIST_MEDIUM_TTF: &[u8] = include_bytes!("../assets/fonts/Geist-Medium.ttf");
const GEIST_SEMIBOLD_TTF: &[u8] = include_bytes!("../assets/fonts/Geist-SemiBold.ttf");
const GEIST_BOLD_TTF: &[u8] = include_bytes!("../assets/fonts/Geist-Bold.ttf");

const IBM_PLEX_SANS_REGULAR_TTF: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf");
const IBM_PLEX_SANS_MEDIUM_TTF: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf");
const IBM_PLEX_SANS_SEMIBOLD_TTF: &[u8] =
    include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf");
const IBM_PLEX_SANS_BOLD_TTF: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Bold.ttf");

const ONEST_REGULAR_TTF: &[u8] = include_bytes!("../assets/fonts/Onest-Regular.ttf");
const ONEST_MEDIUM_TTF: &[u8] = include_bytes!("../assets/fonts/Onest-Medium.ttf");
const ONEST_SEMIBOLD_TTF: &[u8] = include_bytes!("../assets/fonts/Onest-SemiBold.ttf");
const ONEST_BOLD_TTF: &[u8] = include_bytes!("../assets/fonts/Onest-Bold.ttf");

const ICON_SETTINGS_SVG: &[u8] = include_bytes!("../assets/icons/settings.svg");
const ICON_LAPTOP_SVG: &[u8] = include_bytes!("../assets/icons/laptop.svg");
const ICON_REFRESH_CW_SVG: &[u8] = include_bytes!("../assets/icons/refresh-cw.svg");
const ICON_SUN_SVG: &[u8] = include_bytes!("../assets/icons/sun.svg");
const ICON_MOON_SVG: &[u8] = include_bytes!("../assets/icons/moon.svg");
const ICON_LOG_OUT_SVG: &[u8] = include_bytes!("../assets/icons/log-out.svg");
const ICON_LOG_IN_SVG: &[u8] = include_bytes!("../assets/icons/log-in.svg");
const ICON_PLUS_SVG: &[u8] = include_bytes!("../assets/icons/plus.svg");
const ICON_USERS_SVG: &[u8] = include_bytes!("../assets/icons/users.svg");
const ICON_BOT_SVG: &[u8] = include_bytes!("../assets/icons/bot.svg");
const ICON_PIN_SVG: &[u8] = include_bytes!("../assets/icons/pin.svg");
const ICON_PANEL_LEFT_SVG: &[u8] = include_bytes!("../assets/icons/panel-left.svg");
const ICON_PANEL_RIGHT_SVG: &[u8] = include_bytes!("../assets/icons/panel-right.svg");
const ICON_GLOBE_SVG: &[u8] = include_bytes!("../assets/icons/globe.svg");
const ICON_MONITOR_SVG: &[u8] = include_bytes!("../assets/icons/monitor.svg");
const ICON_TERMINAL_SVG: &[u8] = include_bytes!("../assets/icons/terminal.svg");
const ICON_FOLDER_SVG: &[u8] = include_bytes!("../assets/icons/folder.svg");
const ICON_MESSAGE_SQUARE_SVG: &[u8] = include_bytes!("../assets/icons/message-square.svg");
const ICON_ARROW_RIGHT_SVG: &[u8] = include_bytes!("../assets/icons/arrow-right.svg");
const ICON_ZAP_SVG: &[u8] = include_bytes!("../assets/icons/zap.svg");
const ICON_IMAGE_SVG: &[u8] = include_bytes!("../assets/icons/image.svg");
const ICON_FILM_SVG: &[u8] = include_bytes!("../assets/icons/film.svg");
const ICON_LOCK_SVG: &[u8] = include_bytes!("../assets/icons/lock.svg");
const ICON_PLAY_SVG: &[u8] = include_bytes!("../assets/icons/play.svg");
const ICON_PAUSE_SVG: &[u8] = include_bytes!("../assets/icons/pause.svg");
const ICON_VOLUME_2_SVG: &[u8] = include_bytes!("../assets/icons/volume-2.svg");
const ICON_VOLUME_X_SVG: &[u8] = include_bytes!("../assets/icons/volume-x.svg");
const ICON_AUDIO_LINES_SVG: &[u8] = include_bytes!("../assets/icons/audio-lines.svg");
const ICON_MIC_SVG: &[u8] = include_bytes!("../assets/icons/mic.svg");
const ICON_PAPERCLIP_SVG: &[u8] = include_bytes!("../assets/icons/paperclip.svg");
const ICON_EXTERNAL_LINK_SVG: &[u8] = include_bytes!("../assets/icons/external-link.svg");
const ICON_PENCIL_SVG: &[u8] = include_bytes!("../assets/icons/pencil.svg");
const ICON_MAXIMIZE_2_SVG: &[u8] = include_bytes!("../assets/icons/maximize-2.svg");
const ICON_MINIMIZE_2_SVG: &[u8] = include_bytes!("../assets/icons/minimize-2.svg");
const ICON_KEY_ROUND_SVG: &[u8] = include_bytes!("../assets/icons/key-round.svg");
const ICON_EYE_SVG: &[u8] = include_bytes!("../assets/icons/eye.svg");
const ICON_EYE_OFF_SVG: &[u8] = include_bytes!("../assets/icons/eye-off.svg");
const ICON_SPARKLES_SVG: &[u8] = include_bytes!("../assets/icons/sparkles.svg");
const ICON_CHEVRON_LEFT_SVG: &[u8] = include_bytes!("../assets/icons/chevron-left.svg");
const ICON_CHEVRON_RIGHT_SVG: &[u8] = include_bytes!("../assets/icons/chevron-right.svg");
const ICON_CHEVRON_DOWN_SVG: &[u8] = include_bytes!("../assets/icons/chevron-down.svg");
const ICON_CHEVRON_UP_SVG: &[u8] = include_bytes!("../assets/icons/chevron-up.svg");
const ICON_TRASH_2_SVG: &[u8] = include_bytes!("../assets/icons/trash-2.svg");
const ICON_CODE_SVG: &[u8] = include_bytes!("../assets/icons/code.svg");
const ICON_X_SVG: &[u8] = include_bytes!("../assets/icons/x.svg");
const ICON_PLUG_SVG: &[u8] = include_bytes!("../assets/icons/plug.svg");
const ICON_PALETTE_SVG: &[u8] = include_bytes!("../assets/icons/palette.svg");
const ICON_SERVER_SVG: &[u8] = include_bytes!("../assets/icons/server.svg");
const ICON_DOWNLOAD_SVG: &[u8] = include_bytes!("../assets/icons/download.svg");
const ICON_EIGNA_MARK_SVG: &[u8] = include_bytes!("../assets/icons/eigna-mark.svg");
const ICON_EIGNA_VOICE_0_SVG: &[u8] = include_bytes!("../assets/icons/eigna-voice-0.svg");
const ICON_EIGNA_VOICE_1_SVG: &[u8] = include_bytes!("../assets/icons/eigna-voice-1.svg");
const ICON_EIGNA_VOICE_2_SVG: &[u8] = include_bytes!("../assets/icons/eigna-voice-2.svg");
const ICON_EIGNA_VOICE_3_SVG: &[u8] = include_bytes!("../assets/icons/eigna-voice-3.svg");
const ICON_EIGNA_VOICE_4_SVG: &[u8] = include_bytes!("../assets/icons/eigna-voice-4.svg");
const ICON_EIGNA_VOICE_5_SVG: &[u8] = include_bytes!("../assets/icons/eigna-voice-5.svg");
const ICON_EIGNA_VOICE_6_SVG: &[u8] = include_bytes!("../assets/icons/eigna-voice-6.svg");
const ICON_EIGNA_VOICE_7_SVG: &[u8] = include_bytes!("../assets/icons/eigna-voice-7.svg");
const ICON_APPLE_STORE_SVG: &[u8] = include_bytes!("../assets/icons/apple-store.svg");
const ICON_GOOGLE_PLAY_SVG: &[u8] = include_bytes!("../assets/icons/google-play.svg");
const ICON_OAUTH_GITHUB_SVG: &[u8] = include_bytes!("../assets/icons/oauth-github.svg");
const ICON_PLUGIN_GOOGLE_WORKSPACE_SVG: &[u8] =
    include_bytes!("../assets/icons/plugin-google-workspace.svg");
const ICON_PLUGIN_GOOGLE_CALENDAR_SVG: &[u8] =
    include_bytes!("../assets/icons/plugin-google-calendar.svg");
const ICON_PLUGIN_GOOGLE_SHEETS_SVG: &[u8] =
    include_bytes!("../assets/icons/plugin-google-sheets.svg");
const ICON_PLUGIN_WHATSAPP_SVG: &[u8] = include_bytes!("../assets/icons/plugin-whatsapp.svg");
const ICON_PLUGIN_TELEGRAM_SVG: &[u8] = include_bytes!("../assets/icons/plugin-telegram.svg");
const ICON_PLUGIN_SIGNAL_SVG: &[u8] = include_bytes!("../assets/icons/plugin-signal.svg");
const ICON_PLUGIN_ZERNIO_SVG: &[u8] = include_bytes!("../assets/icons/plugin-zernio.svg");
const ICON_PLUGIN_X_SVG: &[u8] = include_bytes!("../assets/icons/plugin-x.svg");
const ICON_PLUGIN_HIGGSFIELD_SVG: &[u8] = include_bytes!("../assets/icons/plugin-higgsfield.svg");
const ICON_PLUGIN_ONEPASSWORD_SVG: &[u8] = include_bytes!("../assets/icons/plugin-onepassword.svg");
const ICON_MODEL_QWEN_SVG: &[u8] = include_bytes!("../assets/icons/model-qwen.svg");
const ICON_MODEL_GEMMA_SVG: &[u8] = include_bytes!("../assets/icons/model-gemma.svg");
const ICON_MODEL_DEEPSEEK_SVG: &[u8] = include_bytes!("../assets/icons/model-deepseek.svg");
const ICON_MODEL_KIMI_SVG: &[u8] = include_bytes!("../assets/icons/model-kimi.svg");
const ICON_MODEL_AMAZON_SVG: &[u8] = include_bytes!("../assets/icons/model-amazon.svg");
const ICON_MODEL_GLM_SVG: &[u8] = include_bytes!("../assets/icons/model-glm.svg");
const ICON_MODEL_META_SVG: &[u8] = include_bytes!("../assets/icons/model-meta.svg");
const ICON_MODEL_MISTRAL_SVG: &[u8] = include_bytes!("../assets/icons/model-mistral.svg");
const ICON_MODEL_NVIDIA_SVG: &[u8] = include_bytes!("../assets/icons/model-nvidia.svg");
const ICON_MODEL_MICROSOFT_SVG: &[u8] = include_bytes!("../assets/icons/model-microsoft.svg");
const ICON_MODEL_GENERIC_SVG: &[u8] = include_bytes!("../assets/icons/model-generic.svg");

/// Static official 7-crossing Eigna vesica mark path served through `EmbeddedAssets`.
pub const EIGNA_MARK_ICON_PATH: &str = "icons/eigna-mark.svg";

/// Ordered 8-frame animated 7-crossing Eigna voice wave SVG paths for duplex voice models.
pub const EIGNA_VOICE_FRAME_PATHS: [&str; 8] = [
    "icons/eigna-voice-0.svg",
    "icons/eigna-voice-1.svg",
    "icons/eigna-voice-2.svg",
    "icons/eigna-voice-3.svg",
    "icons/eigna-voice-4.svg",
    "icons/eigna-voice-5.svg",
    "icons/eigna-voice-6.svg",
    "icons/eigna-voice-7.svg",
];

/// Embedded What's New feature spotlight hero banner PNGs served through `EmbeddedAssets`.
pub const WHATS_NEW_V0_16_0_HERO_PATH: &str = "whats-new/v0.16.0-hero.png";
const WHATS_NEW_V0_16_0_HERO_PNG: &[u8] = include_bytes!("../assets/whats-new/v0.16.0-hero.png");
pub const WHATS_NEW_V0_17_0_HERO_PATH: &str = "whats-new/v0.17.0-hero.png";
const WHATS_NEW_V0_17_0_HERO_PNG: &[u8] = include_bytes!("../assets/whats-new/v0.17.0-hero.png");
pub const WHATS_NEW_V0_18_0_HERO_PATH: &str = "whats-new/v0.18.0-hero.png";
const WHATS_NEW_V0_18_0_HERO_PNG: &[u8] = include_bytes!("../assets/whats-new/v0.18.0-hero.png");
pub const WHATS_NEW_V0_19_0_HERO_PATH: &str = "whats-new/v0.19.0-hero.png";
const WHATS_NEW_V0_19_0_HERO_PNG: &[u8] = include_bytes!("../assets/whats-new/v0.19.0-hero.png");
pub const WHATS_NEW_V0_20_0_HERO_PATH: &str = "whats-new/v0.20.0-hero.png";
const WHATS_NEW_V0_20_0_HERO_PNG: &[u8] = include_bytes!("../assets/whats-new/v0.20.0-hero.png");
pub const WHATS_NEW_V0_21_0_HERO_PATH: &str = "whats-new/v0210-candles-canvas-hero.jpg";
const WHATS_NEW_V0_21_0_HERO_JPG: &[u8] =
    include_bytes!("../assets/whats-new/v0210-candles-canvas-hero.jpg");
pub const WHATS_NEW_V0_22_0_HERO_PATH: &str = "whats-new/v0220-mobile-bridge-hero.jpg";
const WHATS_NEW_V0_22_0_HERO_JPG: &[u8] =
    include_bytes!("../assets/whats-new/v0220-mobile-bridge-hero.jpg");
pub const WHATS_NEW_V0_23_0_HERO_PATH: &str = "whats-new/v0230-clipboard-assets-hero.jpg";
const WHATS_NEW_V0_23_0_HERO_JPG: &[u8] =
    include_bytes!("../assets/whats-new/v0230-clipboard-assets-hero.jpg");
pub const WHATS_NEW_V0_24_0_HERO_PATH: &str = "whats-new/v0240-secretary-bot-hero.jpg";
const WHATS_NEW_V0_24_0_HERO_JPG: &[u8] =
    include_bytes!("../assets/whats-new/v0240-secretary-bot-hero.jpg");

pub const EMBEDDED_MEDIA_ASSETS: [(&str, &[u8]); 9] = [
    (WHATS_NEW_V0_16_0_HERO_PATH, WHATS_NEW_V0_16_0_HERO_PNG),
    (WHATS_NEW_V0_17_0_HERO_PATH, WHATS_NEW_V0_17_0_HERO_PNG),
    (WHATS_NEW_V0_18_0_HERO_PATH, WHATS_NEW_V0_18_0_HERO_PNG),
    (WHATS_NEW_V0_19_0_HERO_PATH, WHATS_NEW_V0_19_0_HERO_PNG),
    (WHATS_NEW_V0_20_0_HERO_PATH, WHATS_NEW_V0_20_0_HERO_PNG),
    (WHATS_NEW_V0_21_0_HERO_PATH, WHATS_NEW_V0_21_0_HERO_JPG),
    (WHATS_NEW_V0_22_0_HERO_PATH, WHATS_NEW_V0_22_0_HERO_JPG),
    (WHATS_NEW_V0_23_0_HERO_PATH, WHATS_NEW_V0_23_0_HERO_JPG),
    (WHATS_NEW_V0_24_0_HERO_PATH, WHATS_NEW_V0_24_0_HERO_JPG),
];

/// Embedded vector SVG icons served to GPUI `svg().path(...)` without filesystem dependencies.
pub const EMBEDDED_SVG_ICONS: [(&str, &[u8]); 82] = [
    ("icons/settings.svg", ICON_SETTINGS_SVG),
    ("icons/laptop.svg", ICON_LAPTOP_SVG),
    ("icons/refresh-cw.svg", ICON_REFRESH_CW_SVG),
    ("icons/sun.svg", ICON_SUN_SVG),
    ("icons/moon.svg", ICON_MOON_SVG),
    ("icons/log-out.svg", ICON_LOG_OUT_SVG),
    ("icons/log-in.svg", ICON_LOG_IN_SVG),
    ("icons/plus.svg", ICON_PLUS_SVG),
    ("icons/users.svg", ICON_USERS_SVG),
    ("icons/bot.svg", ICON_BOT_SVG),
    ("icons/pin.svg", ICON_PIN_SVG),
    ("icons/panel-left.svg", ICON_PANEL_LEFT_SVG),
    ("icons/panel-right.svg", ICON_PANEL_RIGHT_SVG),
    ("icons/globe.svg", ICON_GLOBE_SVG),
    ("icons/monitor.svg", ICON_MONITOR_SVG),
    ("icons/terminal.svg", ICON_TERMINAL_SVG),
    ("icons/folder.svg", ICON_FOLDER_SVG),
    ("icons/message-square.svg", ICON_MESSAGE_SQUARE_SVG),
    ("icons/arrow-right.svg", ICON_ARROW_RIGHT_SVG),
    ("icons/zap.svg", ICON_ZAP_SVG),
    ("icons/image.svg", ICON_IMAGE_SVG),
    ("icons/film.svg", ICON_FILM_SVG),
    ("icons/lock.svg", ICON_LOCK_SVG),
    ("icons/play.svg", ICON_PLAY_SVG),
    ("icons/pause.svg", ICON_PAUSE_SVG),
    ("icons/volume-2.svg", ICON_VOLUME_2_SVG),
    ("icons/volume-x.svg", ICON_VOLUME_X_SVG),
    ("icons/audio-lines.svg", ICON_AUDIO_LINES_SVG),
    ("icons/mic.svg", ICON_MIC_SVG),
    ("icons/paperclip.svg", ICON_PAPERCLIP_SVG),
    ("icons/external-link.svg", ICON_EXTERNAL_LINK_SVG),
    ("icons/pencil.svg", ICON_PENCIL_SVG),
    ("icons/maximize-2.svg", ICON_MAXIMIZE_2_SVG),
    ("icons/minimize-2.svg", ICON_MINIMIZE_2_SVG),
    ("icons/key-round.svg", ICON_KEY_ROUND_SVG),
    ("icons/eye.svg", ICON_EYE_SVG),
    ("icons/eye-off.svg", ICON_EYE_OFF_SVG),
    ("icons/sparkles.svg", ICON_SPARKLES_SVG),
    ("icons/chevron-left.svg", ICON_CHEVRON_LEFT_SVG),
    ("icons/chevron-right.svg", ICON_CHEVRON_RIGHT_SVG),
    ("icons/chevron-down.svg", ICON_CHEVRON_DOWN_SVG),
    ("icons/chevron-up.svg", ICON_CHEVRON_UP_SVG),
    ("icons/trash-2.svg", ICON_TRASH_2_SVG),
    ("icons/code.svg", ICON_CODE_SVG),
    ("icons/x.svg", ICON_X_SVG),
    ("icons/plug.svg", ICON_PLUG_SVG),
    ("icons/palette.svg", ICON_PALETTE_SVG),
    ("icons/server.svg", ICON_SERVER_SVG),
    ("icons/download.svg", ICON_DOWNLOAD_SVG),
    ("icons/eigna-mark.svg", ICON_EIGNA_MARK_SVG),
    ("icons/eigna-voice-0.svg", ICON_EIGNA_VOICE_0_SVG),
    ("icons/eigna-voice-1.svg", ICON_EIGNA_VOICE_1_SVG),
    ("icons/eigna-voice-2.svg", ICON_EIGNA_VOICE_2_SVG),
    ("icons/eigna-voice-3.svg", ICON_EIGNA_VOICE_3_SVG),
    ("icons/eigna-voice-4.svg", ICON_EIGNA_VOICE_4_SVG),
    ("icons/eigna-voice-5.svg", ICON_EIGNA_VOICE_5_SVG),
    ("icons/eigna-voice-6.svg", ICON_EIGNA_VOICE_6_SVG),
    ("icons/eigna-voice-7.svg", ICON_EIGNA_VOICE_7_SVG),
    ("icons/apple-store.svg", ICON_APPLE_STORE_SVG),
    ("icons/google-play.svg", ICON_GOOGLE_PLAY_SVG),
    ("icons/oauth-github.svg", ICON_OAUTH_GITHUB_SVG),
    (
        "icons/plugin-google-workspace.svg",
        ICON_PLUGIN_GOOGLE_WORKSPACE_SVG,
    ),
    (
        "icons/plugin-google-calendar.svg",
        ICON_PLUGIN_GOOGLE_CALENDAR_SVG,
    ),
    (
        "icons/plugin-google-sheets.svg",
        ICON_PLUGIN_GOOGLE_SHEETS_SVG,
    ),
    ("icons/plugin-whatsapp.svg", ICON_PLUGIN_WHATSAPP_SVG),
    ("icons/plugin-telegram.svg", ICON_PLUGIN_TELEGRAM_SVG),
    ("icons/plugin-signal.svg", ICON_PLUGIN_SIGNAL_SVG),
    ("icons/plugin-zernio.svg", ICON_PLUGIN_ZERNIO_SVG),
    ("icons/plugin-x.svg", ICON_PLUGIN_X_SVG),
    ("icons/plugin-higgsfield.svg", ICON_PLUGIN_HIGGSFIELD_SVG),
    ("icons/plugin-onepassword.svg", ICON_PLUGIN_ONEPASSWORD_SVG),
    ("icons/model-qwen.svg", ICON_MODEL_QWEN_SVG),
    ("icons/model-gemma.svg", ICON_MODEL_GEMMA_SVG),
    ("icons/model-deepseek.svg", ICON_MODEL_DEEPSEEK_SVG),
    ("icons/model-kimi.svg", ICON_MODEL_KIMI_SVG),
    ("icons/model-amazon.svg", ICON_MODEL_AMAZON_SVG),
    ("icons/model-glm.svg", ICON_MODEL_GLM_SVG),
    ("icons/model-meta.svg", ICON_MODEL_META_SVG),
    ("icons/model-mistral.svg", ICON_MODEL_MISTRAL_SVG),
    ("icons/model-nvidia.svg", ICON_MODEL_NVIDIA_SVG),
    ("icons/model-microsoft.svg", ICON_MODEL_MICROSOFT_SVG),
    ("icons/model-generic.svg", ICON_MODEL_GENERIC_SVG),
];

/// Zero-dependency GPUI `AssetSource` serving embedded vector SVG icons for `svg().path(...)`.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmbeddedAssets;

impl AssetSource for EmbeddedAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(EMBEDDED_SVG_ICONS
            .iter()
            .chain(EMBEDDED_MEDIA_ASSETS.iter())
            .find(|(asset_path, _)| *asset_path == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let prefix = path.trim_end_matches('/');
        Ok(EMBEDDED_SVG_ICONS
            .iter()
            .chain(EMBEDDED_MEDIA_ASSETS.iter())
            .filter_map(|(asset_path, _)| {
                if prefix.is_empty()
                    || asset_path.starts_with(&format!("{prefix}/"))
                    || *asset_path == prefix
                {
                    Some(SharedString::from(*asset_path))
                } else {
                    None
                }
            })
            .collect())
    }
}

static DECODED_EMBEDDED_MEDIA: OnceLock<Vec<(&'static str, Arc<RenderImage>)>> = OnceLock::new();

fn decoded_embedded_media() -> &'static [(&'static str, Arc<RenderImage>)] {
    DECODED_EMBEDDED_MEDIA.get_or_init(|| {
        EMBEDDED_MEDIA_ASSETS
            .iter()
            .filter_map(|(asset_path, bytes)| {
                let mut rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
                for px_c in rgba.pixels_mut() {
                    px_c.0.swap(0, 2);
                }
                let frame = image::Frame::new(rgba);
                Some((*asset_path, Arc::new(RenderImage::new(vec![frame]))))
            })
            .collect()
    })
}

/// Returns a cached synchronously decoded `Arc<gpui::RenderImage>` for an embedded
/// What's New hero PNG asset path so frame 1 paints with zero black placeholder flash.
pub fn embedded_media_image(path: &str) -> Option<Arc<RenderImage>> {
    decoded_embedded_media()
        .iter()
        .find(|(asset_path, _)| *asset_path == path)
        .map(|(_, img)| Arc::clone(img))
}

/// User-selectable UI typography preference persisted in `state.json`.
///
/// Every bundled typeface ships as four static TrueType weights (400, 500, 600, 700)
/// so CoreText, DirectWrite, and cosmic-text never collapse variable-font weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiFontFamily {
    #[default]
    System,
    Inter,
    Geist,
    IbmPlexSans,
    Onest,
    Mono,
}

impl UiFontFamily {
    pub const ALL: [UiFontFamily; 6] = [
        Self::System,
        Self::Inter,
        Self::Geist,
        Self::IbmPlexSans,
        Self::Onest,
        Self::Mono,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Inter => "inter",
            Self::Geist => "geist",
            Self::IbmPlexSans => "ibm-plex-sans",
            Self::Onest => "onest",
            Self::Mono => "mono",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Inter => "Inter",
            Self::Geist => "Geist",
            Self::IbmPlexSans => "IBM Plex Sans",
            Self::Onest => "Onest",
            Self::Mono => "Mono",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::System => "Native OS UI",
            Self::Inter => "Crisp modern sans",
            Self::Geist => "Sharp neo-grotesque",
            Self::IbmPlexSans => "Swiss technical",
            Self::Onest => "Geometric humanist",
            Self::Mono => "Tabular monospace",
        }
    }

    /// Resolves the exact GPUI `font_family(...)` string:
    /// - `".SystemUIFont"` maps natively inside GPUI to `.AppleSystemUIFont` (SF Pro) on macOS,
    ///   the platform UI font (Segoe UI) on Windows, and `IBM Plex Sans` on Linux.
    /// - Bundled families match their OpenType typographic family name (ID 16 / ID 1) verbatim.
    pub fn gpui_family(self) -> &'static str {
        match self {
            Self::System => ".SystemUIFont",
            Self::Inter => "Inter",
            Self::Geist => "Geist",
            Self::IbmPlexSans => "IBM Plex Sans",
            Self::Onest => "Onest",
            Self::Mono => ui_mono_font_family(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
}

impl Global for ThemeMode {}

/// Active organization brand palette mirrored into GPUI global context so reusable widgets
/// (including [`crate::text_input::TextInput`]) stay automatically synchronized with org theming.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActiveBrandTheme(pub Option<BrandThemePalette>);

impl Global for ActiveBrandTheme {}

/// Parses `#RRGGBB` or `RRGGBB` into `(r, g, b)` bytes.
pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let raw = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if raw.len() != 6 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
    let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
    let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
    Some((r, g, b))
}

pub fn rgb_u8_to_u32(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

pub fn rgba_from_u8(r: u8, g: u8, b: u8) -> Rgba {
    rgb(rgb_u8_to_u32(r, g, b))
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let c = channel as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2.1 relative luminance in `[0.0, 1.0]`.
pub fn relative_luminance(rgb_color: (u8, u8, u8)) -> f64 {
    0.2126 * srgb_channel_to_linear(rgb_color.0)
        + 0.7152 * srgb_channel_to_linear(rgb_color.1)
        + 0.0722 * srgb_channel_to_linear(rgb_color.2)
}

/// WCAG 2.1 contrast ratio in `[1.0, 21.0]`.
pub fn wcag_contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Picks `#050505` or `#FFFFFF` ink for `bg` maximizing WCAG contrast (`>= 4.5:1` always holds).
pub fn best_contrast_ink(bg: (u8, u8, u8)) -> (u8, u8, u8) {
    let dark_ink = (0x05, 0x05, 0x05);
    let light_ink = (0xFF, 0xFF, 0xFF);
    if wcag_contrast_ratio(bg, dark_ink) >= wcag_contrast_ratio(bg, light_ink) {
        dark_ink
    } else {
        light_ink
    }
}

fn mix_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: f64) -> (u8, u8, u8) {
    let t = t.clamp(0.0, 1.0);
    let mix = |ca: u8, cb: u8| -> u8 {
        ((ca as f64) * (1.0 - t) + (cb as f64) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

fn scale_rgb_to_dark_canvas(primary: (u8, u8, u8)) -> (u8, u8, u8) {
    let lum = relative_luminance(primary);
    if lum <= 0.035 {
        // Already deep obsidian/brand dark (e.g. Edel #041914, BSNS #050505): preserve signature tone.
        mix_rgb(primary, (0x07, 0x09, 0x0B), 0.12)
    } else {
        // Clamp bright/medium brand primaries into a dark, rich tinted charcoal canvas.
        let target_scale = (0.018 / lum).sqrt().clamp(0.12, 0.42);
        let scaled = (
            ((primary.0 as f64) * target_scale).round().clamp(4.0, 38.0) as u8,
            ((primary.1 as f64) * target_scale).round().clamp(4.0, 38.0) as u8,
            ((primary.2 as f64) * target_scale).round().clamp(4.0, 38.0) as u8,
        );
        mix_rgb((0x0B, 0x0D, 0x10), scaled, 0.65)
    }
}

fn ensure_dark_mode_accent(accent: (u8, u8, u8)) -> (u8, u8, u8) {
    let lum = relative_luminance(accent);
    if lum >= 0.20 {
        accent
    } else {
        // Gently brighten overly dark accent colors so buttons & active highlights stay crisp on dark surfaces.
        mix_rgb(accent, (0xF2, 0xF5, 0xF8), 0.55)
    }
}

fn ensure_light_mode_primary(primary: (u8, u8, u8)) -> (u8, u8, u8) {
    let lum = relative_luminance(primary);
    if lum <= 0.35 {
        primary
    } else {
        // Deepen overly bright primaries on light canvases so primary CTAs keep strong contrast.
        mix_rgb(primary, (0x0D, 0x0E, 0x10), 0.62)
    }
}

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

/// Eigna Interference v1.0 theme tokens synchronized across Desktop, iOS (`mobile-ios`), and Android (`mobile-android`).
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

/// Default UI font family for fresh workspaces (`UiFontFamily::System`).
pub fn ui_font_family() -> &'static str {
    UiFontFamily::default().gpui_family()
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

/// Static OFL 1.1 font slices (Inter, Geist, IBM Plex Sans, Onest — 4 weights each)
/// embedded in the binary for zero-filesystem-dependency loading.
pub fn embedded_brand_fonts() -> Vec<Cow<'static, [u8]>> {
    vec![
        Cow::Borrowed(INTER_REGULAR_TTF),
        Cow::Borrowed(INTER_MEDIUM_TTF),
        Cow::Borrowed(INTER_SEMIBOLD_TTF),
        Cow::Borrowed(INTER_BOLD_TTF),
        Cow::Borrowed(GEIST_REGULAR_TTF),
        Cow::Borrowed(GEIST_MEDIUM_TTF),
        Cow::Borrowed(GEIST_SEMIBOLD_TTF),
        Cow::Borrowed(GEIST_BOLD_TTF),
        Cow::Borrowed(IBM_PLEX_SANS_REGULAR_TTF),
        Cow::Borrowed(IBM_PLEX_SANS_MEDIUM_TTF),
        Cow::Borrowed(IBM_PLEX_SANS_SEMIBOLD_TTF),
        Cow::Borrowed(IBM_PLEX_SANS_BOLD_TTF),
        Cow::Borrowed(ONEST_REGULAR_TTF),
        Cow::Borrowed(ONEST_MEDIUM_TTF),
        Cow::Borrowed(ONEST_SEMIBOLD_TTF),
        Cow::Borrowed(ONEST_BOLD_TTF),
    ]
}

/// Registers all bundled static UI font families with GPUI's platform text system before opening windows.
pub fn load_brand_fonts(cx: &App) {
    let _ = cx.text_system().add_fonts(embedded_brand_fonts());
}

impl EignaBotsTheme {
    pub fn for_mode(mode: ThemeMode) -> Self {
        Self::for_mode_and_brand(mode, None)
    }

    /// Resolves the active theme for `mode`, applying an organization's live brand palette
    /// (`primary`, `accent`, `bg`) with luminance-clamped surfaces and guaranteed WCAG AA
    /// (`>= 4.5:1`) contrast on buttons and text.
    pub fn for_mode_and_brand(mode: ThemeMode, brand: Option<&BrandThemePalette>) -> Self {
        let base = match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        };
        let Some(palette) = brand else {
            return base;
        };
        let (Some(primary_rgb), Some(accent_rgb), Some(bg_rgb)) = (
            parse_hex_rgb(&palette.primary),
            parse_hex_rgb(&palette.accent),
            parse_hex_rgb(&palette.bg),
        ) else {
            return base;
        };

        match mode {
            ThemeMode::Dark => {
                let c0 = scale_rgb_to_dark_canvas(primary_rgb);
                let c1 = mix_rgb(c0, (0xFF, 0xFF, 0xFF), 0.032);
                let c2 = mix_rgb(c0, (0xFF, 0xFF, 0xFF), 0.068);
                let c3 = mix_rgb(c0, (0xFF, 0xFF, 0xFF), 0.112);

                let accent_fill = ensure_dark_mode_accent(accent_rgb);
                let accent_ink_rgb = best_contrast_ink(accent_fill);
                let info_bg_rgb = mix_rgb(c2, accent_fill, 0.18);
                let info_ink_rgb = if wcag_contrast_ratio(info_bg_rgb, accent_fill) >= 4.5 {
                    accent_fill
                } else {
                    mix_rgb(accent_fill, (0xFF, 0xFF, 0xFF), 0.55)
                };

                let canvas = rgba_from_u8(c0.0, c0.1, c0.2);
                let surface_1 = rgba_from_u8(c1.0, c1.1, c1.2);
                let surface_2 = rgba_from_u8(c2.0, c2.1, c2.2);
                let surface_3 = rgba_from_u8(c3.0, c3.1, c3.2);

                Self {
                    canvas,
                    surface_1,
                    surface_2,
                    surface_3,
                    rail: surface_1,
                    surface: surface_2,
                    raised: surface_2,
                    sunk: surface_3,
                    accent: rgba_from_u8(accent_fill.0, accent_fill.1, accent_fill.2),
                    accent_ink: rgba_from_u8(accent_ink_rgb.0, accent_ink_rgb.1, accent_ink_rgb.2),
                    info_bg: rgba_from_u8(info_bg_rgb.0, info_bg_rgb.1, info_bg_rgb.2),
                    info_ink: rgba_from_u8(info_ink_rgb.0, info_ink_rgb.1, info_ink_rgb.2),
                    ..base
                }
            }
            ThemeMode::Light => {
                let c0 = if relative_luminance(bg_rgb) >= 0.82 {
                    bg_rgb
                } else {
                    mix_rgb((0xFF, 0xFF, 0xFF), bg_rgb, 0.16)
                };
                let tint_anchor = mix_rgb(primary_rgb, (0x6B, 0x70, 0x79), 0.55);
                let c1 = mix_rgb(c0, tint_anchor, 0.04);
                let c2 = mix_rgb(c0, tint_anchor, 0.075);
                let c3 = mix_rgb(c0, tint_anchor, 0.12);

                let cta_fill = ensure_light_mode_primary(primary_rgb);
                let cta_ink = best_contrast_ink(cta_fill);
                let info_bg_rgb = mix_rgb(c0, accent_rgb, 0.28);
                let info_ink_rgb = if wcag_contrast_ratio(info_bg_rgb, cta_fill) >= 4.5 {
                    cta_fill
                } else {
                    best_contrast_ink(info_bg_rgb)
                };

                let canvas = rgba_from_u8(c0.0, c0.1, c0.2);
                let surface_1 = rgba_from_u8(c1.0, c1.1, c1.2);
                let surface_2 = rgba_from_u8(c2.0, c2.1, c2.2);
                let surface_3 = rgba_from_u8(c3.0, c3.1, c3.2);

                Self {
                    canvas,
                    surface_1,
                    surface_2,
                    surface_3,
                    rail: surface_1,
                    surface: surface_2,
                    raised: canvas,
                    sunk: surface_3,
                    accent: rgba_from_u8(cta_fill.0, cta_fill.1, cta_fill.2),
                    accent_ink: rgba_from_u8(cta_ink.0, cta_ink.1, cta_ink.2),
                    info_bg: rgba_from_u8(info_bg_rgb.0, info_bg_rgb.1, info_bg_rgb.2),
                    info_ink: rgba_from_u8(info_ink_rgb.0, info_ink_rgb.1, info_ink_rgb.2),
                    ..base
                }
            }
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

/// Active harness brand palette driving the Reasoning Effort Bar fill, shimmer sheen,
/// ambient glow halo, and header pill styling across Light and Dark modes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarnessEffortPalette {
    pub primary: Rgba,
    pub highlight: Rgba,
    pub glow: Rgba,
    pub badge_bg: Rgba,
    pub badge_ink: Rgba,
}

fn blend_theme_rgba(from: Rgba, to: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: from.r + (to.r - from.r) * t,
        g: from.g + (to.g - from.g) * t,
        b: from.b + (to.b - from.b) * t,
        a: from.a + (to.a - from.a) * t,
    }
}

/// Resolves the canonical brand color palette for every `EngineKind` in Light or Dark mode.
pub fn harness_effort_palette(kind: EngineKind, mode: ThemeMode) -> HarnessEffortPalette {
    let is_dark = mode == ThemeMode::Dark;

    // Eigna & Eigna Local Node: Pure Black & White (crisp white in Dark mode, pure ink black in Light mode).
    if matches!(kind, EngineKind::Eigna | EngineKind::EignaLocal) {
        return if is_dark {
            HarnessEffortPalette {
                primary: rgb(0xF4F5F7),
                highlight: rgb(0xFFFFFF),
                glow: Rgba {
                    a: 0.36,
                    ..rgb(0xFFFFFF)
                },
                badge_bg: Rgba {
                    a: 0.14,
                    ..rgb(0xF4F5F7)
                },
                badge_ink: rgb(0xFFFFFF),
            }
        } else {
            HarnessEffortPalette {
                primary: rgb(0x0D0E10),
                highlight: rgb(0x6B7280),
                glow: Rgba {
                    a: 0.28,
                    ..rgb(0x0D0E10)
                },
                badge_bg: Rgba {
                    a: 0.10,
                    ..rgb(0x0D0E10)
                },
                badge_ink: rgb(0x0D0E10),
            }
        };
    }

    // Cursor / Grok: Pure Black in Light mode, sleek Obsidian Graphite + crisp silver-white
    // highlight shimmer in Dark mode so it stays unmistakably black yet legible on `#17191C`.
    if kind == EngineKind::Cursor {
        return if is_dark {
            HarnessEffortPalette {
                primary: rgb(0x1E2026),
                highlight: rgb(0xD4D7DD),
                glow: Rgba {
                    a: 0.30,
                    ..rgb(0xD4D7DD)
                },
                badge_bg: Rgba {
                    a: 0.12,
                    ..rgb(0xD4D7DD)
                },
                badge_ink: rgb(0xE5E7EB),
            }
        } else {
            HarnessEffortPalette {
                primary: rgb(0x0D0E10),
                highlight: rgb(0xD4D7DD),
                glow: Rgba {
                    a: 0.28,
                    ..rgb(0x0D0E10)
                },
                badge_bg: Rgba {
                    a: 0.10,
                    ..rgb(0x0D0E10)
                },
                badge_ink: rgb(0x0D0E10),
            }
        };
    }

    let (dark_hex, light_hex, highlight_hex): (u32, u32, u32) = match kind {
        EngineKind::ClaudeCode | EngineKind::Anthropic => (0xD97757, 0xC96442, 0xF5B097),
        EngineKind::Codex | EngineKind::OpenAi => (0x10A37F, 0x0E8F6F, 0x6EE7C8),
        EngineKind::GoogleGemini | EngineKind::GeminiCli => (0x4E8CFF, 0x2563EB, 0x9CC0FF),
        EngineKind::Antigravity => (0x3B82F6, 0x2563EB, 0x93C5FD),
        EngineKind::OpenRouter => (0x7C5CFC, 0x6441F5, 0xB4A2FF),
        EngineKind::OpenCode => (0xF59E0B, 0xD97706, 0xFCD34D),
        EngineKind::Ollama
        | EngineKind::LmStudio
        | EngineKind::Privatemode
        | EngineKind::OpenAiCompatible
        | EngineKind::Custom => (0x38BDF8, 0x0284C7, 0x93DEFD),
        EngineKind::Eigna | EngineKind::EignaLocal | EngineKind::Cursor => unreachable!(),
    };

    let primary = rgb(if is_dark { dark_hex } else { light_hex });
    let highlight = rgb(highlight_hex);
    let glow = Rgba {
        a: if is_dark { 0.45 } else { 0.30 },
        ..primary
    };
    let badge_bg = Rgba {
        a: if is_dark { 0.16 } else { 0.12 },
        ..primary
    };
    let badge_ink = if is_dark {
        blend_theme_rgba(primary, highlight, 0.28)
    } else {
        blend_theme_rgba(primary, rgb(0x0d0e10), 0.14)
    };

    HarnessEffortPalette {
        primary,
        highlight,
        glow,
        badge_bg,
        badge_ink,
    }
}

/// Resolves the active effort palette taking model-specific brand overrides into account
/// (for example `grok` / `grok-build` models use the Black / Graphite palette).
pub fn harness_effort_palette_for_model(
    kind: EngineKind,
    model_id: &str,
    mode: ThemeMode,
) -> HarnessEffortPalette {
    if model_id.to_ascii_lowercase().contains("grok") {
        return harness_effort_palette(EngineKind::Cursor, mode);
    }
    harness_effort_palette(kind, mode)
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

    fn parse_sfnt_metadata(data: &[u8]) -> (bool, u16, String) {
        assert!(data.len() > 10_000, "embedded font looks truncated");
        assert_eq!(
            &data[..4],
            &[0x00, 0x01, 0x00, 0x00],
            "expected valid TrueType sfnt header"
        );
        let num_tables = u16::from_be_bytes([data[4], data[5]]) as usize;
        let mut has_fvar = false;
        let mut os2_off = None;
        let mut name_off = None;

        for i in 0..num_tables {
            let rec = 12 + i * 16;
            let tag = &data[rec..rec + 4];
            let offset =
                u32::from_be_bytes([data[rec + 8], data[rec + 9], data[rec + 10], data[rec + 11]])
                    as usize;
            match tag {
                b"fvar" => has_fvar = true,
                b"OS/2" => os2_off = Some(offset),
                b"name" => name_off = Some(offset),
                _ => {}
            }
        }

        let os2 = os2_off.expect("font missing OS/2 table");
        let weight = u16::from_be_bytes([data[os2 + 4], data[os2 + 5]]);

        let name = name_off.expect("font missing name table");
        let count = u16::from_be_bytes([data[name + 2], data[name + 3]]) as usize;
        let storage_off = u16::from_be_bytes([data[name + 4], data[name + 5]]) as usize;

        let mut family_id1: Option<String> = None;
        let mut family_id16: Option<String> = None;

        for i in 0..count {
            let rec = name + 6 + i * 12;
            let pid = u16::from_be_bytes([data[rec], data[rec + 1]]);
            let nid = u16::from_be_bytes([data[rec + 6], data[rec + 7]]);
            if nid != 1 && nid != 16 {
                continue;
            }
            let len = u16::from_be_bytes([data[rec + 8], data[rec + 9]]) as usize;
            let off = u16::from_be_bytes([data[rec + 10], data[rec + 11]]) as usize;
            let slice = &data[name + storage_off + off..name + storage_off + off + len];
            let decoded = if pid == 0 || pid == 3 {
                let units: Vec<u16> = slice
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_be_bytes(*c))
                    .collect();
                String::from_utf16(&units).ok()
            } else if pid == 1 {
                Some(String::from_utf8_lossy(slice).into_owned())
            } else {
                None
            };
            if let Some(val) = decoded {
                if nid == 16 && (family_id16.is_none() || pid == 3) {
                    family_id16 = Some(val);
                } else if nid == 1 && (family_id1.is_none() || pid == 3) {
                    family_id1 = Some(val);
                }
            }
        }

        let family = family_id16
            .or(family_id1)
            .expect("font missing name ID 1 / ID 16 family string");
        (has_fvar, weight, family)
    }

    #[test]
    fn embedded_font_pack_has_sixteen_valid_static_truetype_weights_matching_family_names() {
        assert_eq!(ui_font_family(), ".SystemUIFont");
        assert!(!ui_mono_font_family().is_empty());

        let fonts = embedded_brand_fonts();
        assert_eq!(fonts.len(), 16);

        let expected: [(&str, u16); 16] = [
            ("Inter", 400),
            ("Inter", 500),
            ("Inter", 600),
            ("Inter", 700),
            ("Geist", 400),
            ("Geist", 500),
            ("Geist", 600),
            ("Geist", 700),
            ("IBM Plex Sans", 400),
            ("IBM Plex Sans", 500),
            ("IBM Plex Sans", 600),
            ("IBM Plex Sans", 700),
            ("Onest", 400),
            ("Onest", 500),
            ("Onest", 600),
            ("Onest", 700),
        ];

        for (font_bytes, (expected_family, expected_weight)) in fonts.iter().zip(expected.iter()) {
            let (has_fvar, weight, family) = parse_sfnt_metadata(font_bytes);
            assert!(
                !has_fvar,
                "embedded font {expected_family} {expected_weight} must be static (no fvar table)"
            );
            assert_eq!(
                weight, *expected_weight,
                "unexpected OS/2 weight for {expected_family}"
            );
            assert_eq!(
                family, *expected_family,
                "embedded TTF internal family must match GPUI family string verbatim"
            );
        }
    }

    #[test]
    fn ui_font_family_metadata_and_serde_round_trip() {
        assert_eq!(UiFontFamily::default(), UiFontFamily::System);
        assert_eq!(
            UiFontFamily::ALL,
            [
                UiFontFamily::System,
                UiFontFamily::Inter,
                UiFontFamily::Geist,
                UiFontFamily::IbmPlexSans,
                UiFontFamily::Onest,
                UiFontFamily::Mono,
            ]
        );

        let expected_wire = [
            (UiFontFamily::System, "system", "System", ".SystemUIFont"),
            (UiFontFamily::Inter, "inter", "Inter", "Inter"),
            (UiFontFamily::Geist, "geist", "Geist", "Geist"),
            (
                UiFontFamily::IbmPlexSans,
                "ibm-plex-sans",
                "IBM Plex Sans",
                "IBM Plex Sans",
            ),
            (UiFontFamily::Onest, "onest", "Onest", "Onest"),
            (UiFontFamily::Mono, "mono", "Mono", ui_mono_font_family()),
        ];

        for (variant, id, label, family) in expected_wire {
            assert_eq!(variant.id(), id);
            assert_eq!(variant.label(), label);
            assert!(!variant.subtitle().is_empty());
            assert_eq!(variant.gpui_family(), family);
            let encoded = serde_json::to_string(&variant).unwrap();
            assert_eq!(encoded, format!("\"{id}\""));
            let decoded: UiFontFamily = serde_json::from_str(&encoded).unwrap();
            assert_eq!(decoded, variant);
        }

        #[derive(Deserialize)]
        struct LegacyPayload {
            #[serde(default)]
            ui_font: UiFontFamily,
        }
        let legacy: LegacyPayload = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.ui_font, UiFontFamily::System);
    }

    #[test]
    fn harness_effort_palette_covers_every_engine_kind_in_light_and_dark_modes() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            for kind in EngineKind::ALL {
                let p = harness_effort_palette(kind, mode);
                assert!(p.primary.a > 0.99, "{kind:?} primary must be opaque");
                assert!(p.highlight.a > 0.99, "{kind:?} highlight must be opaque");
                assert!(
                    p.glow.a > 0.0 && p.glow.a < 1.0,
                    "{kind:?} glow alpha must be translucent"
                );
                assert!(
                    p.badge_bg.a > 0.0 && p.badge_bg.a < 0.5,
                    "{kind:?} badge_bg must be a subtle tint"
                );
                assert!(p.badge_ink.a > 0.99, "{kind:?} badge_ink must be opaque");
                assert!(
                    p.primary.r + p.primary.g + p.primary.b > 0.0,
                    "{kind:?} primary must be non-zero color"
                );
                assert_ne!(
                    p.primary, p.highlight,
                    "{kind:?} highlight shimmer must contrast with primary fill"
                );
            }
        }

        // Exact brand hex verification across all brand families.
        let expected: [(EngineKind, u32, u32, u32, u32); 17] = [
            (
                EngineKind::ClaudeCode,
                0xD97757,
                0xC96442,
                0xF5B097,
                0xF5B097,
            ),
            (
                EngineKind::Anthropic,
                0xD97757,
                0xC96442,
                0xF5B097,
                0xF5B097,
            ),
            (EngineKind::Codex, 0x10A37F, 0x0E8F6F, 0x6EE7C8, 0x6EE7C8),
            (EngineKind::OpenAi, 0x10A37F, 0x0E8F6F, 0x6EE7C8, 0x6EE7C8),
            (
                EngineKind::GoogleGemini,
                0x4E8CFF,
                0x2563EB,
                0x9CC0FF,
                0x9CC0FF,
            ),
            (
                EngineKind::GeminiCli,
                0x4E8CFF,
                0x2563EB,
                0x9CC0FF,
                0x9CC0FF,
            ),
            (
                EngineKind::Antigravity,
                0x3B82F6,
                0x2563EB,
                0x93C5FD,
                0x93C5FD,
            ),
            (EngineKind::Eigna, 0xF4F5F7, 0x0D0E10, 0xFFFFFF, 0x6B7280),
            (
                EngineKind::EignaLocal,
                0xF4F5F7,
                0x0D0E10,
                0xFFFFFF,
                0x6B7280,
            ),
            (
                EngineKind::OpenRouter,
                0x7C5CFC,
                0x6441F5,
                0xB4A2FF,
                0xB4A2FF,
            ),
            (EngineKind::Cursor, 0x1E2026, 0x0D0E10, 0xD4D7DD, 0xD4D7DD),
            (EngineKind::OpenCode, 0xF59E0B, 0xD97706, 0xFCD34D, 0xFCD34D),
            (EngineKind::Ollama, 0x38BDF8, 0x0284C7, 0x93DEFD, 0x93DEFD),
            (EngineKind::LmStudio, 0x38BDF8, 0x0284C7, 0x93DEFD, 0x93DEFD),
            (
                EngineKind::Privatemode,
                0x38BDF8,
                0x0284C7,
                0x93DEFD,
                0x93DEFD,
            ),
            (
                EngineKind::OpenAiCompatible,
                0x38BDF8,
                0x0284C7,
                0x93DEFD,
                0x93DEFD,
            ),
            (EngineKind::Custom, 0x38BDF8, 0x0284C7, 0x93DEFD, 0x93DEFD),
        ];

        for (kind, dark_hex, light_hex, dark_hi_hex, light_hi_hex) in expected {
            let dark = harness_effort_palette(kind, ThemeMode::Dark);
            let light = harness_effort_palette(kind, ThemeMode::Light);
            assert_eq!(dark.primary, rgb(dark_hex), "dark primary for {kind:?}");
            assert_eq!(light.primary, rgb(light_hex), "light primary for {kind:?}");
            assert_eq!(
                dark.highlight,
                rgb(dark_hi_hex),
                "dark highlight for {kind:?}"
            );
            assert_eq!(
                light.highlight,
                rgb(light_hi_hex),
                "light highlight for {kind:?}"
            );
        }

        // Grok models use the Cursor Black/Graphite palette regardless of host engine.
        assert_eq!(
            harness_effort_palette_for_model(
                EngineKind::OpenRouter,
                "x-ai/grok-build",
                ThemeMode::Dark
            ),
            harness_effort_palette(EngineKind::Cursor, ThemeMode::Dark)
        );
        assert_eq!(
            harness_effort_palette_for_model(
                EngineKind::OpenAiCompatible,
                "grok-3",
                ThemeMode::Light
            ),
            harness_effort_palette(EngineKind::Cursor, ThemeMode::Light)
        );

        // Distinct major harnesses produce distinct primary hues.
        let claude = harness_effort_palette(EngineKind::ClaudeCode, ThemeMode::Dark);
        let codex = harness_effort_palette(EngineKind::Codex, ThemeMode::Dark);
        let gemini = harness_effort_palette(EngineKind::GoogleGemini, ThemeMode::Dark);
        let agy = harness_effort_palette(EngineKind::Antigravity, ThemeMode::Dark);
        let eigna = harness_effort_palette(EngineKind::Eigna, ThemeMode::Dark);
        let cursor = harness_effort_palette(EngineKind::Cursor, ThemeMode::Dark);
        let opencode = harness_effort_palette(EngineKind::OpenCode, ThemeMode::Dark);
        assert_ne!(claude.primary, codex.primary);
        assert_ne!(codex.primary, gemini.primary);
        assert_ne!(gemini.primary, agy.primary);
        assert_ne!(agy.primary, eigna.primary);
        assert_ne!(eigna.primary, cursor.primary);
        assert_ne!(eigna.primary, opencode.primary);
    }

    #[test]
    fn embedded_assets_serves_valid_svg_bytes_for_every_ui_icon() {
        let assets = EmbeddedAssets;
        let expected_paths = [
            "icons/settings.svg",
            "icons/laptop.svg",
            "icons/refresh-cw.svg",
            "icons/sun.svg",
            "icons/moon.svg",
            "icons/log-out.svg",
            "icons/log-in.svg",
            "icons/plus.svg",
            "icons/users.svg",
            "icons/bot.svg",
            "icons/pin.svg",
            "icons/panel-right.svg",
            "icons/monitor.svg",
            "icons/terminal.svg",
            "icons/folder.svg",
            "icons/message-square.svg",
            "icons/arrow-right.svg",
            "icons/zap.svg",
            "icons/image.svg",
            "icons/film.svg",
            "icons/lock.svg",
            "icons/play.svg",
            "icons/pause.svg",
            "icons/volume-2.svg",
            "icons/volume-x.svg",
            "icons/audio-lines.svg",
            "icons/mic.svg",
            "icons/paperclip.svg",
            "icons/external-link.svg",
            "icons/pencil.svg",
            "icons/maximize-2.svg",
            "icons/minimize-2.svg",
            "icons/key-round.svg",
            "icons/eye.svg",
            "icons/eye-off.svg",
            "icons/sparkles.svg",
            "icons/chevron-left.svg",
            "icons/chevron-right.svg",
            "icons/chevron-down.svg",
            "icons/chevron-up.svg",
            "icons/trash-2.svg",
            "icons/code.svg",
            "icons/x.svg",
            "icons/panel-left.svg",
            "icons/globe.svg",
            "icons/plug.svg",
            "icons/palette.svg",
            "icons/server.svg",
            "icons/download.svg",
        ];

        for path in expected_paths {
            let bytes = assets
                .load(path)
                .expect("asset load should not fail")
                .unwrap_or_else(|| panic!("missing embedded svg asset: {path}"));
            let text = std::str::from_utf8(&bytes).expect("svg must be valid utf-8");
            assert!(
                text.contains("<svg ") && text.contains("</svg>"),
                "{path} must be a complete <svg> document"
            );
            assert!(
                text.contains("viewBox=\"0 0 24 24\""),
                "{path} must use 24x24 viewBox"
            );
            assert!(
                text.contains("stroke=\"currentColor\""),
                "{path} must inherit stroke currentColor"
            );
            assert!(
                text.contains("stroke-width=\"1.75\""),
                "{path} must use 1.75 stroke width"
            );
        }

        let mut settings_tab_icons = std::collections::HashSet::new();
        for tab in crate::state::SettingsTab::ALL {
            let path = tab.icon_path();
            assert!(
                settings_tab_icons.insert(path),
                "duplicate icon path {path} for SettingsTab::{tab:?}"
            );
            assert!(
                assets
                    .load(path)
                    .expect("asset load should not fail")
                    .is_some(),
                "missing embedded svg asset for SettingsTab::{tab:?}: {path}"
            );
        }
        assert_eq!(
            settings_tab_icons.len(),
            crate::state::SettingsTab::ALL.len()
        );

        // Verify official 7-crossing Eigna mark and all 8 animated voice wave frames.
        let mut eigna_svg_paths = vec![EIGNA_MARK_ICON_PATH];
        eigna_svg_paths.extend(EIGNA_VOICE_FRAME_PATHS);
        let mut frame_bodies: Vec<String> = Vec::new();
        for path in &eigna_svg_paths {
            let bytes = assets
                .load(path)
                .expect("asset load should not fail")
                .unwrap_or_else(|| panic!("missing embedded Eigna svg asset: {path}"));
            let text = std::str::from_utf8(&bytes).expect("svg must be valid utf-8");
            assert!(
                text.contains("<svg ") && text.contains("</svg>"),
                "{path} must be a complete <svg> document"
            );
            assert!(
                text.contains("viewBox=\"0 0 433.01 651.8\""),
                "{path} must preserve the official Eigna viewBox"
            );
            assert!(
                text.contains("fill=\"currentColor\""),
                "{path} must inherit fill currentColor"
            );
            let crossing_count = text.matches("<path d=\"M").count();
            assert_eq!(
                crossing_count, 7,
                "{path} must contain all 7 official Eigna crossings"
            );
            if *path != EIGNA_MARK_ICON_PATH {
                frame_bodies.push(text.to_string());
            }
        }
        assert_eq!(frame_bodies.len(), EIGNA_VOICE_FRAME_PATHS.len());
        for pair in frame_bodies.windows(2) {
            assert_ne!(
                pair[0], pair[1],
                "consecutive Eigna voice animation frames must animate"
            );
        }

        let brand_vector_paths = [
            "icons/apple-store.svg",
            "icons/google-play.svg",
            "icons/oauth-github.svg",
            "icons/plugin-google-workspace.svg",
            "icons/plugin-google-calendar.svg",
            "icons/plugin-google-sheets.svg",
            "icons/plugin-whatsapp.svg",
            "icons/plugin-telegram.svg",
            "icons/plugin-signal.svg",
            "icons/plugin-zernio.svg",
            "icons/plugin-x.svg",
            "icons/plugin-higgsfield.svg",
            "icons/plugin-onepassword.svg",
            "icons/model-qwen.svg",
            "icons/model-gemma.svg",
            "icons/model-deepseek.svg",
            "icons/model-kimi.svg",
            "icons/model-amazon.svg",
            "icons/model-glm.svg",
            "icons/model-meta.svg",
            "icons/model-mistral.svg",
            "icons/model-nvidia.svg",
            "icons/model-microsoft.svg",
            "icons/model-generic.svg",
        ];
        for path in brand_vector_paths {
            let bytes = assets
                .load(path)
                .expect("asset load should not fail")
                .unwrap_or_else(|| panic!("missing embedded brand vector svg asset: {path}"));
            let text = std::str::from_utf8(&bytes).expect("svg must be valid utf-8");
            assert!(
                text.contains("<svg ") && text.contains("</svg>"),
                "{path} must be a complete <svg> document"
            );
            assert!(
                text.contains("viewBox=\"0 0 24 24\""),
                "{path} must use 24x24 viewBox"
            );
            assert!(
                text.contains("currentColor"),
                "{path} must inherit currentColor"
            );
        }

        assert!(assets.load("icons/does-not-exist.svg").unwrap().is_none());
        let listed = assets.list("icons").unwrap();
        assert_eq!(
            listed.len(),
            expected_paths.len() + eigna_svg_paths.len() + brand_vector_paths.len()
        );
    }

    #[test]
    fn org_brand_theme_derives_edel_and_bsns_dark_and_light_with_wcag_aa_contrast() {
        let rgba_to_u8 = |c: Rgba| -> (u8, u8, u8) {
            (
                (c.r * 255.0).round() as u8,
                (c.g * 255.0).round() as u8,
                (c.b * 255.0).round() as u8,
            )
        };

        let edel = BrandThemePalette {
            primary: "#041914".into(),
            accent: "#a8fad1".into(),
            bg: "#ffffff".into(),
        };
        let bsns = BrandThemePalette {
            primary: "#050505".into(),
            accent: "#dfe3e6".into(),
            bg: "#f5f6f7".into(),
        };
        let bright = BrandThemePalette {
            primary: "#2563eb".into(),
            accent: "#0b1120".into(),
            bg: "#101828".into(),
        };

        for palette in [&edel, &bsns, &bright] {
            for mode in [ThemeMode::Dark, ThemeMode::Light] {
                let t = EignaBotsTheme::for_mode_and_brand(mode, Some(palette));
                let cta_ratio = wcag_contrast_ratio(rgba_to_u8(t.accent), rgba_to_u8(t.accent_ink));
                assert!(
                    cta_ratio >= 4.5,
                    "CTA contrast {cta_ratio:.2} must meet WCAG AA >= 4.5 for {palette:?} in {mode:?}"
                );
                let text_ratio = wcag_contrast_ratio(rgba_to_u8(t.canvas), rgba_to_u8(t.ink));
                assert!(
                    text_ratio >= 7.0,
                    "Canvas ink contrast {text_ratio:.2} must stay >= 7.0 for {palette:?} in {mode:?}"
                );
            }
        }

        // Edel dark mode preserves signature deep forest-obsidian tint + mint accent (#a8fad1).
        let edel_dark = EignaBotsTheme::for_mode_and_brand(ThemeMode::Dark, Some(&edel));
        let edel_canvas = rgba_to_u8(edel_dark.canvas);
        assert!(edel_canvas.1 > edel_canvas.0 && edel_canvas.1 >= edel_canvas.2);
        assert_eq!(rgba_to_u8(edel_dark.accent), (0xa8, 0xfa, 0xd1));
        assert_eq!(rgba_to_u8(edel_dark.accent_ink), (0x05, 0x05, 0x05));

        // Edel light mode uses crisp white canvas and #041914 primary buttons with white ink.
        let edel_light = EignaBotsTheme::for_mode_and_brand(ThemeMode::Light, Some(&edel));
        assert_eq!(rgba_to_u8(edel_light.canvas), (0xff, 0xff, 0xff));
        assert_eq!(rgba_to_u8(edel_light.accent), (0x04, 0x19, 0x14));
        assert_eq!(rgba_to_u8(edel_light.accent_ink), (0xff, 0xff, 0xff));

        // BSNS dark mode uses Swiss silver accent (#dfe3e6) with dark ink, light uses #f5f6f7 canvas.
        let bsns_dark = EignaBotsTheme::for_mode_and_brand(ThemeMode::Dark, Some(&bsns));
        assert_eq!(rgba_to_u8(bsns_dark.accent), (0xdf, 0xe3, 0xe6));
        assert_eq!(rgba_to_u8(bsns_dark.accent_ink), (0x05, 0x05, 0x05));
        let bsns_light = EignaBotsTheme::for_mode_and_brand(ThemeMode::Light, Some(&bsns));
        assert_eq!(rgba_to_u8(bsns_light.canvas), (0xf5, 0xf6, 0xf7));
        assert_eq!(rgba_to_u8(bsns_light.accent), (0x05, 0x05, 0x05));
    }
}
