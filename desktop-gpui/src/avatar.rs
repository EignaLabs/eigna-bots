use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use gpui::{rgb, Image, ImageFormat, Rgba};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const EIGNA_BOT_ART_MANIFEST_JSON: &str = include_str!("../../shared/eigna-bot-art.json");

const EMBEDDED_WEBP: [(&str, &[u8]); 10] = [
    (
        "b01",
        include_bytes!("../../mobile/assets/avatars/b01.webp"),
    ),
    (
        "b02",
        include_bytes!("../../mobile/assets/avatars/b02.webp"),
    ),
    (
        "b03",
        include_bytes!("../../mobile/assets/avatars/b03.webp"),
    ),
    (
        "b04",
        include_bytes!("../../mobile/assets/avatars/b04.webp"),
    ),
    (
        "b05",
        include_bytes!("../../mobile/assets/avatars/b05.webp"),
    ),
    (
        "b06",
        include_bytes!("../../mobile/assets/avatars/b06.webp"),
    ),
    (
        "b07",
        include_bytes!("../../mobile/assets/avatars/b07.webp"),
    ),
    (
        "b08",
        include_bytes!("../../mobile/assets/avatars/b08.webp"),
    ),
    (
        "b09",
        include_bytes!("../../mobile/assets/avatars/b09.webp"),
    ),
    (
        "b10",
        include_bytes!("../../mobile/assets/avatars/b10.webp"),
    ),
];

static EMBEDDED_IMAGES: OnceLock<Vec<(&'static str, Arc<Image>)>> = OnceLock::new();

fn embedded_images() -> &'static [(&'static str, Arc<Image>)] {
    EMBEDDED_IMAGES.get_or_init(|| {
        EMBEDDED_WEBP
            .iter()
            .map(|(id, bytes)| {
                (
                    *id,
                    Arc::new(Image::from_bytes(ImageFormat::Webp, bytes.to_vec())),
                )
            })
            .collect()
    })
}

/// Returns the raw embedded WebP bytes for an Eigna Bot outfit id (`b01`..`b10`),
/// defaulting to `b01` when unknown.
pub fn embedded_bytes_for(id: &str) -> &'static [u8] {
    let outfit = outfit_by_id(id);
    EMBEDDED_WEBP
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(&outfit.id))
        .map(|(_, bytes)| *bytes)
        .unwrap_or(EMBEDDED_WEBP[0].1)
}

/// Returns a cached in-memory `Arc<gpui::Image>` for the Eigna Bot outfit id (`b01`..`b10`).
/// Works identically from any `.app` bundle or standalone binary with zero filesystem dependency.
pub fn embedded_image_for(id: &str) -> Arc<Image> {
    let outfit = outfit_by_id(id);
    let images = embedded_images();
    images
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(&outfit.id))
        .map(|(_, img)| Arc::clone(img))
        .unwrap_or_else(|| Arc::clone(&images[0].1))
}

const MAX_CACHED_CUSTOM_AVATARS: usize = 64;
const MAX_CUSTOM_AVATAR_B64_LEN: usize = 700_000;
const MAX_CUSTOM_AVATAR_DIM_PX: u32 = 256;

static CUSTOM_AVATAR_IMAGES: OnceLock<Mutex<HashMap<[u8; 32], Arc<Image>>>> = OnceLock::new();

/// Strips an optional `data:<mime>;base64,` prefix and trims whitespace.
pub fn strip_base64_data_uri(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some((_, rest)) = trimmed.split_once(";base64,") {
        rest.trim()
    } else {
        trimmed
    }
}

fn detect_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        Some(ImageFormat::Png)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageFormat::Webp)
    } else if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        Some(ImageFormat::Jpeg)
    } else if bytes.len() >= 6 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        Some(ImageFormat::Gif)
    } else {
        None
    }
}

/// Decodes a custom Bot avatar base64 string (raw base64 or `data:image/...;base64,...`)
/// into verified image bytes and GPUI [`ImageFormat`].
pub fn decode_custom_avatar_bytes(raw_b64: &str) -> Result<(Vec<u8>, ImageFormat), String> {
    let clean = strip_base64_data_uri(raw_b64);
    if clean.is_empty() {
        return Err("Custom avatar image payload is empty.".into());
    }
    if clean.len() > MAX_CUSTOM_AVATAR_B64_LEN {
        return Err("Custom avatar image exceeds maximum supported size.".into());
    }
    let bytes = B64
        .decode(clean)
        .map_err(|e| format!("Invalid custom avatar base64: {e}"))?;
    let format = detect_image_format(&bytes).ok_or_else(|| {
        "Unsupported custom avatar image format (expected PNG, WebP, or JPEG).".to_string()
    })?;
    // Verify image header & pixels decode cleanly before accepting into UI or disk cache.
    image::load_from_memory(&bytes)
        .map_err(|e| format!("Failed decoding custom avatar image: {e}"))?;
    Ok((bytes, format))
}

/// Directory storing generated custom Bot avatar PNGs (`<config_dir>/avatars`).
pub fn avatars_dir_in(config_dir: &Path) -> PathBuf {
    config_dir.join("avatars")
}

/// Persists a generated Bot avatar as a compact PNG under `<config_dir>/avatars/<id>.png`
/// (downscaling large outputs to <=256x256 so state & EGS1 sync stay fast and compact)
/// and returns `(saved_png_path, canonical_png_base64)`.
pub fn persist_custom_avatar_png(
    config_dir: &Path,
    image_b64: &str,
) -> Result<(PathBuf, String), String> {
    let clean = strip_base64_data_uri(image_b64);
    if clean.is_empty() {
        return Err("Generated avatar payload was empty.".into());
    }
    let raw_bytes = B64
        .decode(clean)
        .map_err(|e| format!("Invalid generated avatar base64: {e}"))?;
    let decoded = image::load_from_memory(&raw_bytes)
        .map_err(|e| format!("Could not decode generated avatar PNG: {e}"))?;

    let resized = if decoded.width() > MAX_CUSTOM_AVATAR_DIM_PX
        || decoded.height() > MAX_CUSTOM_AVATAR_DIM_PX
    {
        decoded.resize(
            MAX_CUSTOM_AVATAR_DIM_PX,
            MAX_CUSTOM_AVATAR_DIM_PX,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        decoded
    };

    let mut png_bytes = Vec::new();
    resized
        .write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
        .map_err(|e| format!("Failed encoding custom avatar PNG: {e}"))?;

    let digest = Sha256::digest(&png_bytes);
    let mut hex_prefix = String::with_capacity(16);
    for b in &digest[..8] {
        use std::fmt::Write;
        let _ = write!(&mut hex_prefix, "{b:02x}");
    }
    let ts_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let dir = avatars_dir_in(config_dir);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed creating avatars directory {}: {e}", dir.display()))?;
    let path = dir.join(format!("avatar-{ts_ms}-{hex_prefix}.png"));
    std::fs::write(&path, &png_bytes)
        .map_err(|e| format!("Failed writing custom avatar {}: {e}", path.display()))?;

    Ok((path, B64.encode(&png_bytes)))
}

/// Decodes and caches an in-memory `Arc<gpui::Image>` for a custom generated Bot avatar.
/// Returns `None` if `custom_avatar_b64` is empty or malformed so callers gracefully fall back
/// to the built-in outfit image.
pub fn custom_avatar_image(custom_avatar_b64: &str) -> Option<Arc<Image>> {
    let clean = strip_base64_data_uri(custom_avatar_b64);
    if clean.is_empty() || clean.len() > MAX_CUSTOM_AVATAR_B64_LEN {
        return None;
    }
    let key: [u8; 32] = Sha256::digest(clean.as_bytes()).into();
    let cache = CUSTOM_AVATAR_IMAGES.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(existing) = guard.get(&key) {
            return Some(Arc::clone(existing));
        }
    }
    let (bytes, format) = decode_custom_avatar_bytes(clean).ok()?;
    let img = Arc::new(Image::from_bytes(format, bytes));
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= MAX_CACHED_CUSTOM_AVATARS {
            guard.clear();
        }
        guard.insert(key, Arc::clone(&img));
    }
    Some(img)
}

/// Resolves the rendered `Arc<gpui::Image>` for a custom avatar override or built-in outfit id.
pub fn image_for_custom_or_outfit(outfit_id: &str, custom_avatar_b64: Option<&str>) -> Arc<Image> {
    if let Some(b64) = custom_avatar_b64 {
        if let Some(img) = custom_avatar_image(b64) {
            return img;
        }
    }
    embedded_image_for(outfit_id)
}

/// Resolves the rendered `Arc<gpui::Image>` for a Bot, preferring its custom generated PNG avatar
/// (`custom_avatar_b64`) when present and falling back to its deterministic/selected built-in look.
pub fn image_for_coworker(company: &str, cw: &crate::api::CoWorker) -> Arc<Image> {
    if let Some(b64) = cw.custom_avatar_b64.as_deref() {
        if let Some(img) = custom_avatar_image(b64) {
            return img;
        }
    }
    derive_coworker_bot_dna(company, &cw.id, cw.outfit_id.as_deref()).image()
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EignaBotOutfit {
    pub id: String,
    pub name: String,
    pub role: String,
    pub outfit: String,
    pub file: String,
    pub face_file: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EignaBotArtManifest {
    pub version: String,
    pub web_base_path: String,
    pub repo_asset_dir: String,
    pub default_id: String,
    pub outfits: Vec<EignaBotOutfit>,
}

static MANIFEST: OnceLock<EignaBotArtManifest> = OnceLock::new();

pub fn manifest() -> &'static EignaBotArtManifest {
    MANIFEST.get_or_init(|| {
        serde_json::from_str(EIGNA_BOT_ART_MANIFEST_JSON)
            .expect("shared/eigna-bot-art.json must be valid EignaBotArtManifest JSON")
    })
}

pub fn outfits() -> &'static [EignaBotOutfit] {
    &manifest().outfits
}

pub fn default_outfit() -> &'static EignaBotOutfit {
    let m = manifest();
    m.outfits
        .iter()
        .find(|o| o.id == m.default_id)
        .unwrap_or(&m.outfits[0])
}

fn legacy_outfit_alias(needle: &str) -> Option<&'static str> {
    match needle.to_ascii_lowercase().as_str() {
        "executive" => Some("b01"),
        "developer" => Some("b02"),
        "astronaut" => Some("b03"),
        "botanist" => Some("b04"),
        "chef" => Some("b05"),
        "scout" => Some("b06"),
        "wizard" => Some("b07"),
        "musician" => Some("b08"),
        "artist" => Some("b09"),
        "raincoat" => Some("b10"),
        _ => None,
    }
}

pub fn outfit_by_id(id: &str) -> &'static EignaBotOutfit {
    let needle = id.trim();
    if needle.is_empty() {
        return default_outfit();
    }
    let resolved = legacy_outfit_alias(needle).unwrap_or(needle);
    outfits()
        .iter()
        .find(|o| o.id.eq_ignore_ascii_case(resolved) || o.name.eq_ignore_ascii_case(needle))
        .unwrap_or_else(default_outfit)
}

/// Resolves an on-disk path for an outfit asset: prefers the macOS `.app` bundle
/// `Contents/Resources/characters/eigna-bots/<file>` next to `current_exe()`,
/// falling back to the repository asset folder during local development.
/// Note: UI views should prefer [`embedded_image_for`] so rendering never depends on disk paths.
pub fn asset_path_for(id: &str, face_only: bool) -> PathBuf {
    let m = manifest();
    let outfit = outfit_by_id(id);
    let file = if face_only {
        &outfit.face_file
    } else {
        &outfit.file
    };
    if let Ok(exe) = std::env::current_exe() {
        if let Some(macos_dir) = exe.parent() {
            let bundled = macos_dir
                .join("..")
                .join("Resources")
                .join("characters")
                .join("eigna-bots")
                .join(file);
            if bundled.exists() {
                return bundled;
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(&m.repo_asset_dir)
        .join(file)
}

const ACCENT_HEX: [u32; 12] = [
    0x3b82f6, 0x0ea5e9, 0x06b6d4, 0x10b981, 0x22c55e, 0xeab308, 0xf97316, 0xf43f5e, 0xec4899,
    0x8b5cf6, 0x6366f1, 0x0d9488,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EignaBotRarity {
    Common,
    Rare,
    Epic,
    Mythic,
}

impl EignaBotRarity {
    /// Weighted tier thresholds out of 1000:
    /// Common 65.0%, Rare 23.0%, Epic 9.5%, Mythic 2.5%.
    pub fn from_roll(roll_permille: u16) -> Self {
        match roll_permille % 1000 {
            0..=649 => Self::Common,
            650..=879 => Self::Rare,
            880..=974 => Self::Epic,
            _ => Self::Mythic,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Rare => "Rare",
            Self::Epic => "Epic",
            Self::Mythic => "Mythic",
        }
    }

    pub fn weight_permille(self) -> u16 {
        match self {
            Self::Common => 650,
            Self::Rare => 230,
            Self::Epic => 95,
            Self::Mythic => 25,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EignaBotGlaze {
    WarmCeramic,
    SatinStone,
    ObsidianMatte,
    IvoryBrass,
    IridescentPearl,
    SolarGold,
}

impl EignaBotGlaze {
    pub const ALL: [EignaBotGlaze; 6] = [
        Self::WarmCeramic,
        Self::SatinStone,
        Self::ObsidianMatte,
        Self::IvoryBrass,
        Self::IridescentPearl,
        Self::SolarGold,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::WarmCeramic => "warm-ceramic",
            Self::SatinStone => "satin-stone",
            Self::ObsidianMatte => "obsidian-matte",
            Self::IvoryBrass => "ivory-brass",
            Self::IridescentPearl => "iridescent-pearl",
            Self::SolarGold => "solar-gold",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EignaBotOverrides {
    pub outfit_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EignaBotDna {
    /// Full 256-bit SHA-256 DNA digest.
    pub dna_bytes: [u8; 32],
    /// Lowercase 64-character hex encoding of the 256-bit DNA.
    pub dna_hex: String,
    /// First 8 hex characters for compact display.
    pub dna_short: String,
    pub outfit: EignaBotOutfit,
    pub rarity: EignaBotRarity,
    pub glaze: EignaBotGlaze,
    pub accent_hex: u32,
    pub overrides: EignaBotOverrides,
}

impl EignaBotDna {
    pub fn accent_color(&self) -> Rgba {
        rgb(self.accent_hex)
    }

    /// Path to the full-body studio 3D Eigna Bot render bundled in the repository.
    pub fn asset_path(&self) -> PathBuf {
        asset_path_for(&self.outfit.id, false)
    }

    /// Path to the face avatar asset for thumbnails and compact views.
    pub fn face_asset_path(&self) -> PathBuf {
        asset_path_for(&self.outfit.id, true)
    }

    /// Cached embedded 3D Eigna Bot image ready for `gpui::img(...)`.
    pub fn image(&self) -> Arc<Image> {
        embedded_image_for(&self.outfit.id)
    }

    pub fn to_resolved(&self) -> ResolvedEignaBot {
        ResolvedEignaBot {
            dna_short: self.dna_short.clone(),
            outfit: self.outfit.clone(),
            accent_hex: self.accent_hex,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedEignaBot {
    pub dna_short: String,
    pub outfit: EignaBotOutfit,
    pub accent_hex: u32,
}

impl ResolvedEignaBot {
    pub fn accent_color(&self) -> Rgba {
        rgb(self.accent_hex)
    }

    /// Cached embedded 3D Eigna Bot image ready for `gpui::img(...)`.
    pub fn image(&self) -> Arc<Image> {
        embedded_image_for(&self.outfit.id)
    }

    /// Path to the full-body studio 3D Eigna Bot render bundled in the repository.
    pub fn asset_path(&self) -> PathBuf {
        asset_path_for(&self.outfit.id, false)
    }

    /// Path to the face avatar asset for thumbnails and compact views.
    pub fn face_asset_path(&self) -> PathBuf {
        asset_path_for(&self.outfit.id, true)
    }
}

fn canonical_seed(company: &str, coworker_id: &str) -> String {
    format!(
        "eigna:{}:{}",
        company.trim().to_lowercase(),
        coworker_id.trim().to_lowercase()
    )
}

fn find_outfit_override(raw: &str) -> Option<&'static EignaBotOutfit> {
    let needle = raw.trim().to_lowercase();
    if needle.is_empty() {
        return None;
    }
    let resolved = legacy_outfit_alias(&needle).unwrap_or(needle.as_str());
    outfits()
        .iter()
        .find(|o| o.id.eq_ignore_ascii_case(resolved) || o.name.eq_ignore_ascii_case(&needle))
}

/// Apply cosmetic compatibility rules between outfit, rarity tier, and glaze material:
/// - Common bots use studio base glazes (never IridescentPearl or SolarGold).
/// - Mythic bots always receive a signature glaze (IridescentPearl or SolarGold).
/// - Orbit (`b03`) and Twin (`b10`) disallow `ObsidianMatte` so metallic bezel/twin
///   surfaces stay legible, upgrading to `SatinStone` or `IvoryBrass`.
fn resolve_compatible_glaze(
    outfit: &EignaBotOutfit,
    rarity: EignaBotRarity,
    glaze_seed: u8,
) -> EignaBotGlaze {
    let base_pool: &[EignaBotGlaze] = match rarity {
        EignaBotRarity::Common => &[
            EignaBotGlaze::WarmCeramic,
            EignaBotGlaze::SatinStone,
            EignaBotGlaze::ObsidianMatte,
        ],
        EignaBotRarity::Rare => &[
            EignaBotGlaze::WarmCeramic,
            EignaBotGlaze::SatinStone,
            EignaBotGlaze::ObsidianMatte,
            EignaBotGlaze::IvoryBrass,
        ],
        EignaBotRarity::Epic => &[
            EignaBotGlaze::ObsidianMatte,
            EignaBotGlaze::IvoryBrass,
            EignaBotGlaze::IridescentPearl,
        ],
        EignaBotRarity::Mythic => &[EignaBotGlaze::IridescentPearl, EignaBotGlaze::SolarGold],
    };

    let candidate = base_pool[(glaze_seed as usize) % base_pool.len()];

    if matches!(outfit.id.as_str(), "b03" | "b10") && candidate == EignaBotGlaze::ObsidianMatte {
        return match rarity {
            EignaBotRarity::Epic => EignaBotGlaze::IvoryBrass,
            _ => EignaBotGlaze::SatinStone,
        };
    }

    candidate
}

/// Deterministic 256-bit Eigna Bots DNA derivation with weighted rarity,
/// glaze material compatibility rules, and optional outfit override.
pub fn derive_eigna_bot_dna(
    company: &str,
    coworker_id: &str,
    outfit_override: Option<&str>,
) -> EignaBotDna {
    let seed = canonical_seed(company, coworker_id);
    let digest = Sha256::digest(seed.as_bytes());
    let mut dna_bytes = [0u8; 32];
    dna_bytes.copy_from_slice(&digest);

    let mut dna_hex = String::with_capacity(64);
    for byte in &dna_bytes {
        use std::fmt::Write;
        let _ = write!(&mut dna_hex, "{:02x}", byte);
    }
    let dna_short = dna_hex[..8].to_string();

    let all_outfits = outfits();
    let default_choice = &all_outfits[(dna_bytes[4] as usize) % all_outfits.len()];
    let (outfit, applied_override) = match outfit_override.and_then(find_outfit_override) {
        Some(overridden) => (overridden.clone(), Some(overridden.id.clone())),
        None => (default_choice.clone(), None),
    };

    let accent_hex = ACCENT_HEX[(dna_bytes[5] as usize) % ACCENT_HEX.len()];
    let rarity_roll = u16::from_be_bytes([dna_bytes[6], dna_bytes[7]]) % 1000;
    let rarity = EignaBotRarity::from_roll(rarity_roll);
    let glaze = resolve_compatible_glaze(&outfit, rarity, dna_bytes[8]);

    EignaBotDna {
        dna_bytes,
        dna_hex,
        dna_short,
        outfit,
        rarity,
        glaze,
        accent_hex,
        overrides: EignaBotOverrides {
            outfit_id: applied_override,
        },
    }
}

/// Deterministic SHA-256 Eigna Bot derivation using the shared art manifest.
pub fn derive_eigna_bot(company: &str, coworker_id: &str) -> ResolvedEignaBot {
    derive_eigna_bot_dna(company, coworker_id, None).to_resolved()
}

/// Derives DNA for a Bot while honoring any custom outfit override chosen in the Forge.
pub fn derive_coworker_bot_dna(
    company: &str,
    coworker_id: &str,
    outfit_override: Option<&str>,
) -> EignaBotDna {
    derive_eigna_bot_dna(company, coworker_id, outfit_override)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn manifest_loads_all_outfits_and_assets_exist_on_disk() {
        let m = manifest();
        assert_eq!(m.version, "graphite-figure-v1");
        assert_eq!(m.default_id, "b01");
        assert_eq!(outfits().len(), 10);
        assert_eq!(outfit_by_id("unknown").id, m.default_id);
        assert_eq!(outfit_by_id("Orbit").id, "b03");
        assert_eq!(outfit_by_id("Astronaut").id, "b03");

        for outfit in outfits() {
            let full = asset_path_for(&outfit.id, false);
            let face = asset_path_for(&outfit.id, true);
            assert!(full.exists(), "missing Eigna Bot full asset {:?}", full);
            assert!(face.exists(), "missing Eigna Bot face asset {:?}", face);
        }
    }

    #[test]
    fn derivation_is_deterministic_and_distinct() {
        let a1 = derive_eigna_bot("Acme Corp", "finance-ops");
        let a2 = derive_eigna_bot("acme corp", "finance-ops");
        let b = derive_eigna_bot("Acme Corp", "legal-counsel");
        assert_eq!(a1, a2);
        assert_ne!(a1.dna_short, b.dna_short);
        assert!(a1.outfit.id.starts_with('b'));
    }

    #[test]
    fn all_ten_eigna_bot_assets_exist_on_disk() {
        for outfit in outfits() {
            let bot = ResolvedEignaBot {
                dna_short: "00000000".into(),
                outfit: outfit.clone(),
                accent_hex: ACCENT_HEX[0],
            };
            assert!(
                bot.asset_path().exists(),
                "missing Eigna Bot asset {:?}",
                bot.asset_path()
            );
            assert!(
                bot.face_asset_path().exists(),
                "missing Eigna Bot face asset {:?}",
                bot.face_asset_path()
            );
        }
    }

    #[test]
    fn thousand_coworkers_in_same_company_produce_unique_256bit_dna() {
        let mut seen_hex = HashSet::with_capacity(1000);
        let mut seen_bytes = HashSet::with_capacity(1000);
        let mut common = 0usize;
        let mut rare = 0usize;
        let mut epic = 0usize;
        let mut mythic = 0usize;

        for i in 0..1000 {
            let coworker_id = format!("coworker-{:04}", i);
            let dna = derive_eigna_bot_dna("Acme Corp", &coworker_id, None);
            assert_eq!(dna.dna_hex.len(), 64);
            assert_eq!(dna.dna_short, dna.dna_hex[..8]);
            assert!(seen_hex.insert(dna.dna_hex.clone()));
            assert!(seen_bytes.insert(dna.dna_bytes));

            // Compatibility invariants must hold for every generated bot.
            if dna.rarity == EignaBotRarity::Common {
                assert!(!matches!(
                    dna.glaze,
                    EignaBotGlaze::IridescentPearl | EignaBotGlaze::SolarGold
                ));
            }
            if dna.rarity == EignaBotRarity::Mythic {
                assert!(matches!(
                    dna.glaze,
                    EignaBotGlaze::IridescentPearl | EignaBotGlaze::SolarGold
                ));
            }
            if matches!(dna.outfit.id.as_str(), "b03" | "b10") {
                assert_ne!(dna.glaze, EignaBotGlaze::ObsidianMatte);
            }

            match dna.rarity {
                EignaBotRarity::Common => common += 1,
                EignaBotRarity::Rare => rare += 1,
                EignaBotRarity::Epic => epic += 1,
                EignaBotRarity::Mythic => mythic += 1,
            }
        }

        assert_eq!(seen_hex.len(), 1000);
        assert_eq!(seen_bytes.len(), 1000);
        assert!(common > rare && rare > epic && epic > mythic && mythic > 0);
    }

    #[test]
    fn outfit_override_takes_precedence_and_preserves_dna() {
        let base = derive_eigna_bot_dna("Acme Corp", "finance-ops", None);
        let target_id = if base.outfit.id == "b07" {
            "b03"
        } else {
            "b07"
        };

        let by_id = derive_eigna_bot_dna("Acme Corp", "finance-ops", Some(target_id));
        assert_eq!(by_id.dna_hex, base.dna_hex);
        assert_eq!(by_id.dna_bytes, base.dna_bytes);
        assert_eq!(by_id.outfit.id, target_id);
        assert_eq!(by_id.overrides.outfit_id.as_deref(), Some(target_id));

        let by_name = derive_eigna_bot_dna("Acme Corp", "finance-ops", Some("Orbit"));
        assert_eq!(by_name.outfit.id, "b03");
        assert_eq!(by_name.overrides.outfit_id.as_deref(), Some("b03"));
        assert_ne!(by_name.glaze, EignaBotGlaze::ObsidianMatte);

        // Legacy outfit names stay resolvable for previously saved workspaces.
        let by_legacy = derive_eigna_bot_dna("Acme Corp", "finance-ops", Some("Astronaut"));
        assert_eq!(by_legacy.outfit.id, "b03");
        assert_eq!(by_legacy.overrides.outfit_id.as_deref(), Some("b03"));

        let unknown = derive_eigna_bot_dna("Acme Corp", "finance-ops", Some("nonexistent"));
        assert_eq!(unknown.outfit, base.outfit);
        assert_eq!(unknown.overrides.outfit_id, None);
    }

    #[test]
    fn all_ten_embedded_webp_images_are_valid_and_cached() {
        let mut seen_ids = HashSet::new();
        for outfit in outfits() {
            let bytes = embedded_bytes_for(&outfit.id);
            assert!(bytes.len() > 1000, "embedded {} bytes too small", outfit.id);
            assert_eq!(
                &bytes[0..4],
                b"RIFF",
                "expected RIFF header for {}",
                outfit.id
            );
            assert_eq!(
                &bytes[8..12],
                b"WEBP",
                "expected WEBP header for {}",
                outfit.id
            );

            let img_a = embedded_image_for(&outfit.id);
            let img_b = embedded_image_for(&outfit.id);
            assert!(
                Arc::ptr_eq(&img_a, &img_b),
                "image should be OnceLock-cached"
            );
            assert_eq!(img_a.format, ImageFormat::Webp);
            assert!(
                seen_ids.insert(img_a.id()),
                "each outfit must have unique image bytes"
            );
        }
        assert_eq!(seen_ids.len(), 10);
        // Unknown id falls back cleanly to default outfit b01.
        assert!(Arc::ptr_eq(
            &embedded_image_for("missing"),
            &embedded_image_for("b01")
        ));
    }

    #[test]
    fn custom_avatar_persists_png_caches_image_and_falls_back_when_invalid() {
        let mut rgba = image::RgbaImage::new(8, 8);
        for p in rgba.pixels_mut() {
            *p = image::Rgba([0x18, 0x77, 0xF2, 0xFF]);
        }
        let mut raw_png = Vec::new();
        image::DynamicImage::ImageRgba8(rgba)
            .write_to(&mut Cursor::new(&mut raw_png), image::ImageFormat::Png)
            .unwrap();
        let data_uri = format!("data:image/png;base64,{}", B64.encode(&raw_png));

        let dir = std::env::temp_dir().join(format!(
            "eigna-custom-avatar-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let (saved_path, canonical_b64) = persist_custom_avatar_png(&dir, &data_uri).unwrap();
        assert!(saved_path.exists());
        assert!(saved_path.starts_with(avatars_dir_in(&dir)));
        assert_eq!(saved_path.extension().and_then(|e| e.to_str()), Some("png"));

        let img_a = custom_avatar_image(&canonical_b64).expect("decodes custom PNG");
        let img_b = custom_avatar_image(&canonical_b64).expect("returns cached custom PNG");
        assert!(Arc::ptr_eq(&img_a, &img_b));
        assert_eq!(img_a.format, ImageFormat::Png);

        let chosen = image_for_custom_or_outfit("b03", Some(&canonical_b64));
        assert!(Arc::ptr_eq(&chosen, &img_a));

        // Corrupted base64 falls back cleanly to built-in outfit image.
        let fallback = image_for_custom_or_outfit("b03", Some("not-valid-base64!!!"));
        assert!(Arc::ptr_eq(&fallback, &embedded_image_for("b03")));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
