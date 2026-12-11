//! Multi-tenant Bot Duplex Voice (`kata-voice-duplex-v1`), Voice Catalog, Owner Voice Cloning,
//! speech synthesis, and non-blocking native WAV playback/recording.
//!
//! All network calls execute through the pluggable [`CloudHttpTransport`] trait so unit tests run
//! 100% offline against recorded gateway responses.

use crate::api::{ChatMessage, EIGNA_SESSION_EXPIRED_MSG};
use crate::cloud_vms::{
    build_cloud_gateway_headers, CloudGatewayAuth, CloudHttpRequest, CloudHttpTransport,
    ReqwestCloudTransport,
};
use crate::local_detect::{enriched_path_env, resolve_command_path};
use crate::storage::default_config_dir;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub const DEFAULT_BOT_VOICE_ID: &str = "eigna-aria";
pub const BUILTIN_VOICE_ARIA: &str = "eigna-aria";
pub const BUILTIN_VOICE_ATLAS: &str = "eigna-atlas";
pub const DEFAULT_DUPLEX_MODEL_ID: &str = "kata-voice-duplex-v1";
pub const DEFAULT_TRANSCRIBE_MODEL_ID: &str = "eigna-transcribe-v1";

pub const BOT_VOICES_PATH: &str = "/v1/bots/voices";
pub const BOT_VOICES_CLONE_PATH: &str = "/v1/bots/voices/clone";
pub const BOT_VOICE_SPEECH_PATH: &str = "/v1/bots/voice/speech";
pub const BOT_VOICE_DUPLEX_PATH: &str = "/v1/bots/voice/duplex";
pub const AUDIO_TRANSCRIPTIONS_PATH: &str = "/v1/audio/transcriptions";

pub const MIN_CLONE_AUDIO_BYTES: usize = 1024;
pub const MAX_CLONE_AUDIO_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_VOICE_NAME_CHARS: usize = 64;
pub const MAX_REF_TEXT_CHARS: usize = 1000;
pub const MAX_SPEECH_TEXT_CHARS: usize = 1200;
pub const MAX_BOT_NAME_CHARS: usize = 80;
pub const MAX_INSTRUCTIONS_CHARS: usize = 1000;
pub const MAX_DUPLEX_MESSAGES: usize = 20;
pub const MAX_DUPLEX_MESSAGE_CHARS: usize = 4000;
pub const DEFAULT_VOICE_PREVIEW_LINE: &str =
    "Hello, this is your Eigna Bot voice ready for live duplex conversation.";

static VOICE_PLAY_FILE_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BotVoiceProfile {
    pub id: String,
    pub name: String,
    #[serde(default = "default_voice_origin")]
    pub origin: String, // "builtin" | "cloned"
    #[serde(default = "default_voice_language")]
    pub language: String,
    #[serde(default)]
    pub description: String,
}

fn default_voice_origin() -> String {
    "builtin".into()
}

fn default_voice_language() -> String {
    "Multilingual".into()
}

impl BotVoiceProfile {
    pub fn is_cloned(&self) -> bool {
        self.origin.eq_ignore_ascii_case("cloned")
    }

    pub fn display_label(&self) -> String {
        if self.is_cloned() {
            format!("{} (Cloned)", self.name)
        } else {
            self.name.clone()
        }
    }
}

/// Built-in default Eigna voices always available offline and online.
pub fn builtin_bot_voices() -> Vec<BotVoiceProfile> {
    vec![
        BotVoiceProfile {
            id: BUILTIN_VOICE_ARIA.into(),
            name: "Aria".into(),
            origin: "builtin".into(),
            language: "Multilingual".into(),
            description: "Warm, articulate studio voice".into(),
        },
        BotVoiceProfile {
            id: BUILTIN_VOICE_ATLAS.into(),
            name: "Atlas".into(),
            origin: "builtin".into(),
            language: "Multilingual".into(),
            description: "Calm, grounded studio baritone".into(),
        },
    ]
}

/// Resolves a Bot's optional `voice_id` to a concrete voice ID, defaulting to `eigna-aria`.
pub fn resolve_bot_voice_id(voice_id: Option<&str>) -> &str {
    voice_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_BOT_VOICE_ID)
}

/// Human-friendly display name for a Bot's assigned voice ID (falls back cleanly for unknown IDs).
pub fn voice_display_name(voice_id: Option<&str>, catalog: &[BotVoiceProfile]) -> String {
    let id = resolve_bot_voice_id(voice_id);
    if let Some(found) = catalog.iter().find(|v| v.id == id) {
        return found.name.clone();
    }
    match id {
        BUILTIN_VOICE_ARIA => "Aria".into(),
        BUILTIN_VOICE_ATLAS => "Atlas".into(),
        other => other
            .rsplit('-')
            .nth(1)
            .filter(|part| !part.is_empty())
            .map(|part| {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                    None => "Custom".into(),
                }
            })
            .unwrap_or_else(|| "Custom".into()),
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct BotVoicesListResponse {
    #[serde(default)]
    pub voices: Vec<BotVoiceProfile>,
}

/// Strictly matches gateway `POST /v1/bots/voices/clone` allowed keys.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CloneVoiceRequest {
    pub name: String,
    pub audio_b64: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ref_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloneVoiceResponse {
    pub id: String,
    pub name: String,
    #[serde(default = "default_cloned_origin")]
    pub origin: String,
    #[serde(default = "default_voice_language")]
    pub language: String,
    #[serde(default)]
    pub voice_engine: Option<String>,
}

fn default_cloned_origin() -> String {
    "cloned".into()
}

impl CloneVoiceResponse {
    pub fn into_profile(self) -> BotVoiceProfile {
        BotVoiceProfile {
            id: self.id,
            name: self.name,
            origin: self.origin,
            language: self.language,
            description: "Custom organization voice".into(),
        }
    }
}

/// Strictly matches gateway `POST /v1/bots/voice/speech` allowed keys.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BotSpeechRequest {
    pub text: String,
    pub voice_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BotSpeechResponse {
    pub audio_b64: String,
    #[serde(default = "default_wav_mime")]
    pub mime_type: String,
    pub voice_id: String,
    #[serde(default)]
    pub voice_engine: Option<String>,
}

fn default_wav_mime() -> String {
    "audio/wav".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DuplexMessagePayload {
    pub role: String, // "user" | "assistant"
    pub content: String,
}

/// Strictly matches gateway `POST /v1/bots/voice/duplex` allowed keys.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DuplexVoiceRequest {
    pub bot_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    pub voice_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    pub messages: Vec<DuplexMessagePayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DuplexVoiceResponse {
    pub text: String,
    pub audio_b64: String,
    #[serde(default = "default_wav_mime")]
    pub mime_type: String,
    pub voice_id: String,
    #[serde(default = "default_duplex_model")]
    pub model: String,
}

fn default_duplex_model() -> String {
    DEFAULT_DUPLEX_MODEL_ID.into()
}

fn sanitize_single_line(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max_chars)
        .collect()
}

fn sanitize_multiline(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\r' | '\t'))
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect()
}

/// Builds a strictly bounded `DuplexVoiceRequest` from conversation history and Bot identity.
pub fn build_duplex_voice_request(
    bot_name: &str,
    instructions: Option<&str>,
    voice_id: Option<&str>,
    language: Option<&str>,
    history: &[ChatMessage],
) -> Result<DuplexVoiceRequest, String> {
    let clean_name = sanitize_single_line(bot_name, MAX_BOT_NAME_CHARS);
    let effective_name = if clean_name.is_empty() {
        "Eigna Bot".to_string()
    } else {
        clean_name
    };
    let clean_instructions = instructions
        .map(|s| sanitize_multiline(s, MAX_INSTRUCTIONS_CHARS))
        .filter(|s| !s.is_empty());
    let clean_language = language
        .map(|s| sanitize_single_line(s, 32))
        .filter(|s| !s.is_empty());

    let mut messages: Vec<DuplexMessagePayload> = history
        .iter()
        .filter_map(|m| {
            let role = match m.role.as_str() {
                "user" => "user",
                "assistant" => "assistant",
                _ => return None,
            };
            let content = sanitize_multiline(&m.content, MAX_DUPLEX_MESSAGE_CHARS);
            if content.is_empty() {
                return None;
            }
            Some(DuplexMessagePayload {
                role: role.into(),
                content,
            })
        })
        .collect();
    if messages.len() > MAX_DUPLEX_MESSAGES {
        let keep_from = messages.len() - MAX_DUPLEX_MESSAGES;
        messages = messages.split_off(keep_from);
    }
    if messages.is_empty() {
        return Err("Enter a message before starting a duplex voice turn.".into());
    }

    Ok(DuplexVoiceRequest {
        bot_name: effective_name,
        instructions: clean_instructions,
        voice_id: resolve_bot_voice_id(voice_id).to_string(),
        language: clean_language,
        messages,
    })
}

fn gateway_endpoint(gateway_url: &str, path: &str) -> String {
    format!("{}{}", gateway_url.trim_end_matches('/'), path)
}

fn extract_gateway_voice_error(status: u16, body: &str) -> String {
    if status == 401 {
        return EIGNA_SESSION_EXPIRED_MSG.to_string();
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(msg) = val
            .get("error")
            .and_then(|e| e.get("message").or_else(|| e.get("code")))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return match msg {
                "voice_studio_unavailable" => {
                    "Voice studio is temporarily unavailable. Try again shortly.".into()
                }
                "voice_duplex_unavailable" => {
                    "Duplex voice service is temporarily unavailable. Try again shortly.".into()
                }
                "rate_limited" => "Voice rate limit reached. Wait a moment and retry.".into(),
                "audio_too_large" => "Audio sample is too large (max 8 MB).".into(),
                "invalid_audio" => "Audio sample must be at least 1 KB of valid audio.".into(),
                "invalid_voice_name" => "Enter a valid voice name (1 to 64 characters).".into(),
                "forbidden_voice" => "Selected voice is not authorized for this workspace.".into(),
                other => format!("Voice request failed (HTTP {status}): {other}"),
            };
        }
    }
    format!("Voice request failed (HTTP {status}).")
}

/// Fetches built-in voices (`Aria`, `Atlas`) plus any org-cloned voices from `GET /v1/bots/voices`.
pub fn fetch_bot_voices_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    transport: &dyn CloudHttpTransport,
) -> Result<Vec<BotVoiceProfile>, String> {
    let url = gateway_endpoint(gateway_url, BOT_VOICES_PATH);
    let headers = build_cloud_gateway_headers("GET", &url, &[], auth, false)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "GET",
        url,
        headers,
        body: None,
        timeout_secs: 15,
    })?;
    if resp.status != 200 {
        return Err(extract_gateway_voice_error(resp.status, &resp.body));
    }
    let parsed: BotVoicesListResponse = serde_json::from_str(&resp.body)
        .map_err(|e| format!("Invalid /v1/bots/voices response: {e}"))?;
    if parsed.voices.is_empty() {
        return Ok(builtin_bot_voices());
    }
    Ok(parsed.voices)
}

pub fn fetch_bot_voices(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
) -> Result<Vec<BotVoiceProfile>, String> {
    let transport = ReqwestCloudTransport::new()?;
    fetch_bot_voices_with_transport(gateway_url, auth, &transport)
}

/// Registers a cloned owner voice via `POST /v1/bots/voices/clone`.
pub fn clone_owner_voice_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    name: &str,
    audio_bytes: &[u8],
    ref_text: Option<&str>,
    language: Option<&str>,
    transport: &dyn CloudHttpTransport,
) -> Result<BotVoiceProfile, String> {
    let clean_name = sanitize_single_line(name, MAX_VOICE_NAME_CHARS);
    if clean_name.is_empty() {
        return Err("Enter a voice name before cloning (for example Alex).".into());
    }
    if audio_bytes.len() < MIN_CLONE_AUDIO_BYTES {
        return Err("Record or upload a voice clip of at least 3 seconds.".into());
    }
    if audio_bytes.len() > MAX_CLONE_AUDIO_BYTES {
        return Err("Voice sample exceeds the 8 MB limit. Trim to 6 to 15 seconds.".into());
    }
    let payload = CloneVoiceRequest {
        name: clean_name,
        audio_b64: B64.encode(audio_bytes),
        ref_text: ref_text
            .map(|s| sanitize_multiline(s, MAX_REF_TEXT_CHARS))
            .filter(|s| !s.is_empty()),
        language: language
            .map(|s| sanitize_single_line(s, 32))
            .filter(|s| !s.is_empty()),
    };
    let body = serde_json::to_vec(&payload)
        .map_err(|e| format!("Failed serializing voice clone request: {e}"))?;
    let url = gateway_endpoint(gateway_url, BOT_VOICES_CLONE_PATH);
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "POST",
        url,
        headers,
        body: Some(body),
        timeout_secs: 60,
    })?;
    if resp.status != 200 && resp.status != 201 {
        return Err(extract_gateway_voice_error(resp.status, &resp.body));
    }
    let parsed: CloneVoiceResponse = serde_json::from_str(&resp.body)
        .map_err(|e| format!("Invalid /v1/bots/voices/clone response: {e}"))?;
    Ok(parsed.into_profile())
}

pub fn clone_owner_voice(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    name: &str,
    audio_bytes: &[u8],
    ref_text: Option<&str>,
    language: Option<&str>,
) -> Result<BotVoiceProfile, String> {
    let transport = ReqwestCloudTransport::new()?;
    clone_owner_voice_with_transport(
        gateway_url,
        auth,
        name,
        audio_bytes,
        ref_text,
        language,
        &transport,
    )
}

/// Synthesizes spoken WAV audio for a message or preview via `POST /v1/bots/voice/speech`.
pub fn synthesize_bot_speech_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    text: &str,
    voice_id: Option<&str>,
    language: Option<&str>,
    speed: Option<f64>,
    transport: &dyn CloudHttpTransport,
) -> Result<BotSpeechResponse, String> {
    let clean_text = sanitize_multiline(text, MAX_SPEECH_TEXT_CHARS);
    if clean_text.is_empty() {
        return Err("Nothing to speak for this message.".into());
    }
    let payload = BotSpeechRequest {
        text: clean_text,
        voice_id: resolve_bot_voice_id(voice_id).to_string(),
        language: language
            .map(|s| sanitize_single_line(s, 32))
            .filter(|s| !s.is_empty()),
        speed: speed.filter(|s| s.is_finite() && (0.5..=1.5).contains(s)),
    };
    let body = serde_json::to_vec(&payload)
        .map_err(|e| format!("Failed serializing speech request: {e}"))?;
    let url = gateway_endpoint(gateway_url, BOT_VOICE_SPEECH_PATH);
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "POST",
        url,
        headers,
        body: Some(body),
        timeout_secs: 60,
    })?;
    if resp.status != 200 {
        return Err(extract_gateway_voice_error(resp.status, &resp.body));
    }
    let parsed: BotSpeechResponse = serde_json::from_str(&resp.body)
        .map_err(|e| format!("Invalid /v1/bots/voice/speech response: {e}"))?;
    if parsed.audio_b64.trim().is_empty() {
        return Err("Voice studio returned empty audio.".into());
    }
    Ok(parsed)
}

pub fn synthesize_bot_speech(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    text: &str,
    voice_id: Option<&str>,
    language: Option<&str>,
    speed: Option<f64>,
) -> Result<BotSpeechResponse, String> {
    let transport = ReqwestCloudTransport::new()?;
    synthesize_bot_speech_with_transport(
        gateway_url,
        auth,
        text,
        voice_id,
        language,
        speed,
        &transport,
    )
}

/// Runs a live Duplex Voice turn via `POST /v1/bots/voice/duplex` returning both spoken text and WAV audio.
pub fn run_duplex_voice_turn_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    request: &DuplexVoiceRequest,
    transport: &dyn CloudHttpTransport,
) -> Result<DuplexVoiceResponse, String> {
    let body = serde_json::to_vec(request)
        .map_err(|e| format!("Failed serializing duplex voice request: {e}"))?;
    let url = gateway_endpoint(gateway_url, BOT_VOICE_DUPLEX_PATH);
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "POST",
        url,
        headers,
        body: Some(body),
        timeout_secs: 90,
    })?;
    if resp.status != 200 {
        return Err(extract_gateway_voice_error(resp.status, &resp.body));
    }
    let parsed: DuplexVoiceResponse = serde_json::from_str(&resp.body)
        .map_err(|e| format!("Invalid /v1/bots/voice/duplex response: {e}"))?;
    if parsed.text.trim().is_empty() {
        return Err("Duplex voice returned an empty reply.".into());
    }
    Ok(parsed)
}

pub fn run_duplex_voice_turn(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    request: &DuplexVoiceRequest,
) -> Result<DuplexVoiceResponse, String> {
    let transport = ReqwestCloudTransport::new()?;
    run_duplex_voice_turn_with_transport(gateway_url, auth, request, &transport)
}

#[derive(Debug, Clone, Deserialize)]
struct AudioTranscriptionResponse {
    #[serde(default)]
    text: String,
}

/// Builds a `multipart/form-data` payload matching `POST /v1/audio/transcriptions`
/// (`file=recording.wav`, `model=eigna-transcribe-v1`).
pub fn build_transcription_multipart_body(
    wav_bytes: &[u8],
    filename: &str,
    model: &str,
    boundary: &str,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav_bytes.len() + 256);
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav_bytes);
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"model\"\r\n\r\n{model}\r\n").as_bytes(),
    );
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

/// Transcribes a recorded 16 kHz PCM WAV clip via `POST /v1/audio/transcriptions`.
pub fn transcribe_voice_wav_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    wav_bytes: &[u8],
    transport: &dyn CloudHttpTransport,
) -> Result<String, String> {
    crate::voice_recorder::validate_wav_header(wav_bytes)?;
    if wav_bytes.len() > MAX_CLONE_AUDIO_BYTES {
        return Err("Recorded voice clip exceeds the 8 MB limit.".into());
    }
    let seq = VOICE_PLAY_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let boundary = format!("----EignaVoiceBoundary{seq}");
    let body = build_transcription_multipart_body(
        wav_bytes,
        "recording.wav",
        DEFAULT_TRANSCRIBE_MODEL_ID,
        &boundary,
    );
    let url = gateway_endpoint(gateway_url, AUDIO_TRANSCRIPTIONS_PATH);
    let mut headers = build_cloud_gateway_headers("POST", &url, &body, auth, false)?;
    headers.push((
        "Content-Type".to_string(),
        format!("multipart/form-data; boundary={boundary}"),
    ));
    let resp = transport.send(&CloudHttpRequest {
        method: "POST",
        url,
        headers,
        body: Some(body),
        timeout_secs: 30,
    })?;
    if resp.status != 200 {
        return Err(extract_gateway_voice_error(resp.status, &resp.body));
    }
    let parsed: AudioTranscriptionResponse = serde_json::from_str(&resp.body)
        .map_err(|e| format!("Invalid /v1/audio/transcriptions response: {e}"))?;
    let clean = parsed.text.trim().to_string();
    if clean.is_empty() {
        return Err("No speech detected in recording. Speak clearly and try again.".into());
    }
    Ok(clean)
}

pub fn transcribe_voice_wav(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    wav_bytes: &[u8],
) -> Result<String, String> {
    let transport = ReqwestCloudTransport::new()?;
    transcribe_voice_wav_with_transport(gateway_url, auth, wav_bytes, &transport)
}

/// Decodes a raw or `data:audio/...;base64,...` encoded WAV payload into bytes.
pub fn decode_audio_b64(raw: &str) -> Result<Vec<u8>, String> {
    let trimmed = raw.trim();
    let clean = if let Some(rest) = trimmed.strip_prefix("data:") {
        let Some((_, payload)) = rest.split_once(";base64,") else {
            return Err("Invalid base64 audio data URI.".into());
        };
        payload.trim()
    } else {
        trimmed
    };
    let bytes = B64
        .decode(clean)
        .map_err(|e| format!("Failed decoding audio payload: {e}"))?;
    if bytes.is_empty() {
        return Err("Decoded audio payload was empty.".into());
    }
    Ok(bytes)
}

/// Explicit 3-state indicator for Bot voice previews and chat message Read Aloud buttons so UI
/// never flips prematurely from `Preview` to `Stop` while GPU synthesis is still in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicePlaybackState {
    Idle,
    Loading,
    Playing,
}

/// Resolves whether a voice preview or message speaker control is `Idle`, `Loading`, or `Playing`.
pub fn voice_playback_state_for(
    target_id: &str,
    loading_id: Option<&str>,
    playing_id: Option<&str>,
) -> VoicePlaybackState {
    if loading_id == Some(target_id) {
        VoicePlaybackState::Loading
    } else if playing_id == Some(target_id) {
        VoicePlaybackState::Playing
    } else {
        VoicePlaybackState::Idle
    }
}

/// Sanitizes a voice ID into a safe filename stem for local preview WAV caching (prevents traversal).
pub fn sanitize_voice_cache_key(voice_id: &str) -> String {
    let mut out = String::with_capacity(voice_id.len().min(96));
    let mut last_was_sep = false;
    for ch in voice_id.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch.to_ascii_lowercase());
            last_was_sep = false;
        } else if !last_was_sep && !out.is_empty() {
            out.push('_');
            last_was_sep = true;
        }
        if out.len() >= 96 {
            break;
        }
    }
    let clean = out.trim_matches(['_', '-']).to_string();
    if clean.is_empty() {
        "default".to_string()
    } else {
        clean
    }
}

/// Resolves `<base_dir>/cache/voice-previews/<sanitized_voice_id>.wav`.
pub fn voice_preview_cache_path_in(base_dir: &Path, voice_id: &str) -> PathBuf {
    base_dir
        .join("cache")
        .join("voice-previews")
        .join(format!("{}.wav", sanitize_voice_cache_key(voice_id)))
}

/// Reads a previously synthesized preview WAV clip from `<base_dir>/cache/voice-previews/`.
pub fn load_cached_voice_preview_in(base_dir: &Path, voice_id: &str) -> Option<Vec<u8>> {
    let path = voice_preview_cache_path_in(base_dir, voice_id);
    let bytes = fs::read(path).ok()?;
    if bytes.len() >= 44 && bytes.starts_with(b"RIFF") {
        Some(bytes)
    } else {
        None
    }
}

/// Writes a synthesized preview WAV clip to `<base_dir>/cache/voice-previews/` for instant replay.
pub fn save_cached_voice_preview_in(
    base_dir: &Path,
    voice_id: &str,
    wav_bytes: &[u8],
) -> Result<PathBuf, String> {
    if wav_bytes.len() < 44 || !wav_bytes.starts_with(b"RIFF") {
        return Err("Refusing to cache invalid WAV preview bytes.".into());
    }
    let path = voice_preview_cache_path_in(base_dir, voice_id);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating voice preview cache dir: {e}"))?;
    }
    let tmp_path = path.with_extension("wav.tmp");
    fs::write(&tmp_path, wav_bytes)
        .map_err(|e| format!("Failed writing voice preview cache temp file: {e}"))?;
    fs::rename(&tmp_path, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Failed committing voice preview cache file: {e}")
    })?;
    Ok(path)
}

/// Loads a cached voice preview WAV from `~/.config/eigna-bots/cache/voice-previews/`.
pub fn load_cached_voice_preview(voice_id: &str) -> Option<Vec<u8>> {
    load_cached_voice_preview_in(&default_config_dir(), voice_id)
}

/// Saves a synthesized voice preview WAV to `~/.config/eigna-bots/cache/voice-previews/`.
pub fn save_cached_voice_preview(voice_id: &str, wav_bytes: &[u8]) -> Result<PathBuf, String> {
    save_cached_voice_preview_in(&default_config_dir(), voice_id, wav_bytes)
}

/// Non-blocking native WAV playback controller with RAII cleanup so starting a new voice reply
/// cleanly stops any prior audio process.
///
/// ponytail: Uses OS-native non-blocking players (`afplay` on macOS, `paplay`/`aplay` on Linux,
/// PowerShell `SoundPlayer` on Windows) to avoid adding native audio crate build bloat.
/// Ceiling: single-track non-scrubbing WAV playback. Upgrade path: `rodio`/`cpal` streaming PCM.
pub struct BotVoicePlayer {
    cache_dir: PathBuf,
    active_child: Option<Child>,
    active_temp_path: Option<PathBuf>,
}

impl Default for BotVoicePlayer {
    fn default() -> Self {
        Self::new(default_config_dir().join("voice-cache"))
    }
}

impl BotVoicePlayer {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            cache_dir,
            active_child: None,
            active_temp_path: None,
        }
    }

    pub fn is_playing(&mut self) -> bool {
        let Some(child) = self.active_child.as_mut() else {
            return false;
        };
        match child.try_wait() {
            Ok(None) => true,
            Ok(Some(_)) | Err(_) => {
                self.active_child = None;
                self.cleanup_temp_file();
                false
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.active_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.cleanup_temp_file();
    }

    fn cleanup_temp_file(&mut self) {
        if let Some(path) = self.active_temp_path.take() {
            let _ = fs::remove_file(path);
        }
    }

    pub fn play_b64_wav(&mut self, audio_b64: &str) -> Result<(), String> {
        let bytes = decode_audio_b64(audio_b64)?;
        self.play_wav_bytes(&bytes)
    }

    pub fn play_wav_bytes(&mut self, wav_bytes: &[u8]) -> Result<(), String> {
        if wav_bytes.is_empty() {
            return Err("Empty WAV audio clip.".into());
        }
        crate::voice_recorder::validate_wav_header(wav_bytes)?;
        self.stop();
        fs::create_dir_all(&self.cache_dir)
            .map_err(|e| format!("Failed creating voice cache directory: {e}"))?;
        let seq = VOICE_PLAY_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
        let temp_path = self.cache_dir.join(format!("eigna-voice-{seq}.wav"));
        fs::write(&temp_path, wav_bytes)
            .map_err(|e| format!("Failed writing temporary voice clip: {e}"))?;

        let mut child = spawn_native_wav_player(&temp_path).inspect_err(|_| {
            let _ = fs::remove_file(&temp_path);
        })?;
        // Brief check for immediate non-zero exit (e.g., corrupted WAV or missing audio output).
        std::thread::sleep(Duration::from_millis(25));
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                let mut err_msg = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = std::io::Read::read_to_string(&mut stderr, &mut err_msg);
                }
                let _ = fs::remove_file(&temp_path);
                let detail = err_msg.trim();
                return Err(if detail.is_empty() {
                    format!("Audio player exited with status {status}.")
                } else {
                    format!("Audio playback failed: {detail}")
                });
            }
            let _ = fs::remove_file(&temp_path);
            return Ok(());
        }
        self.active_child = Some(child);
        self.active_temp_path = Some(temp_path);
        Ok(())
    }
}

impl Drop for BotVoicePlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn_native_wav_player(wav_path: &Path) -> Result<Child, String> {
    #[cfg(target_os = "macos")]
    {
        const AFPLAY_BIN: &str = "/usr/bin/afplay";
        Command::new(AFPLAY_BIN)
            .arg(wav_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not launch macOS audio player: {e}"))
    }
    #[cfg(target_os = "linux")]
    {
        let (bin, arg_owned): (PathBuf, PathBuf) = if let Some(p) = resolve_command_path("paplay") {
            (p, wav_path.to_path_buf())
        } else if let Some(p) = resolve_command_path("aplay") {
            (p, wav_path.to_path_buf())
        } else {
            return Err(
                "No Linux audio player found (install pulseaudio-utils or alsa-utils).".into(),
            );
        };
        Command::new(bin)
            .arg(arg_owned)
            .env("PATH", enriched_path_env())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not launch Linux audio player: {e}"))
    }
    #[cfg(target_os = "windows")]
    {
        let escaped = wav_path.to_string_lossy().replace('\'', "''");
        let script = format!("(New-Object Media.SoundPlayer '{escaped}').PlaySync()");
        let mut cmd = Command::new("powershell");
        crate::permissions::configure_background_command(&mut cmd);
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not launch Windows audio player: {e}"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = wav_path;
        Err("Native WAV playback is not supported on this platform.".into())
    }
}

/// Records a crisp 16 kHz mono WAV microphone clip (6 to 15 seconds) using `ffmpeg`, `rec`, or `sox`.
pub fn record_mic_wav_clip(duration_secs: u32) -> Result<(String, Vec<u8>), String> {
    let secs = duration_secs.clamp(6, 15);
    let cache_dir = default_config_dir().join("voice-cache");
    fs::create_dir_all(&cache_dir)
        .map_err(|e| format!("Failed creating voice cache directory: {e}"))?;
    let seq = VOICE_PLAY_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let out_path = cache_dir.join(format!("mic-clone-{seq}.wav"));
    let _ = fs::remove_file(&out_path);

    let mut cmd_opt: Option<Command> = None;
    if let Some(ffmpeg) = resolve_command_path("ffmpeg") {
        let mut cmd = Command::new(ffmpeg);
        cmd.env("PATH", enriched_path_env());
        #[cfg(target_os = "macos")]
        {
            cmd.args(["-y", "-f", "avfoundation", "-i", ":0"]);
        }
        #[cfg(target_os = "linux")]
        {
            cmd.args(["-y", "-f", "pulse", "-i", "default"]);
        }
        #[cfg(target_os = "windows")]
        {
            cmd.args(["-y", "-f", "dshow", "-i", "audio=default"]);
        }
        cmd.args([
            "-t",
            &secs.to_string(),
            "-ac",
            "1",
            "-ar",
            "16000",
            "-c:a",
            "pcm_s16le",
        ])
        .arg(&out_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
        cmd_opt = Some(cmd);
    } else if let Some(rec) = resolve_command_path("rec") {
        let mut cmd = Command::new(rec);
        cmd.env("PATH", enriched_path_env())
            .args(["-q", "-r", "16000", "-c", "1", "-b", "16"])
            .arg(&out_path)
            .args(["trim", "0", &secs.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        cmd_opt = Some(cmd);
    } else if let Some(sox) = resolve_command_path("sox") {
        let mut cmd = Command::new(sox);
        cmd.env("PATH", enriched_path_env())
            .args(["-q", "-d", "-r", "16000", "-c", "1", "-b", "16"])
            .arg(&out_path)
            .args(["trim", "0", &secs.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        cmd_opt = Some(cmd);
    }

    let Some(mut cmd) = cmd_opt else {
        return Err(
            "Install ffmpeg or sox to record directly from your mic, or upload a WAV/M4A/MP3 clip."
                .into(),
        );
    };
    crate::permissions::configure_background_command(&mut cmd);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed starting microphone recording: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(u64::from(secs) + 12);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = fs::remove_file(&out_path);
                    return Err("Microphone recording timed out. Check macOS Microphone permission or upload a clip.".into());
                }
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = fs::remove_file(&out_path);
                return Err(format!("Microphone recording error: {e}"));
            }
        }
    }

    let bytes = fs::read(&out_path).map_err(|_| {
        "Microphone capture produced no audio. Grant Microphone access in System Settings or upload a clip."
            .to_string()
    })?;
    let _ = fs::remove_file(&out_path);
    if bytes.len() < MIN_CLONE_AUDIO_BYTES {
        return Err(
            "Recorded audio was too short. Speak clearly for 6 to 10 seconds or upload a clip."
                .into(),
        );
    }
    Ok((format!("mic-recording-{secs}s.wav"), bytes))
}

/// Loads a user audio clip (`.wav`, `.m4a`, `.mp3`, `.aac`, `.flac`, `.ogg`) for voice cloning,
/// converting compressed formats to 16-bit PCM WAV when built-in `afconvert` or `ffmpeg` exists.
pub fn load_voice_sample_from_path(path: &Path) -> Result<(String, Vec<u8>), String> {
    if !path.is_file() {
        return Err(format!("Audio file not found: {}", path.display()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(
        ext.as_str(),
        "wav" | "m4a" | "mp3" | "aac" | "flac" | "ogg" | "aiff"
    ) {
        return Err("Choose a .wav, .m4a, .mp3, .aac, .flac, or .ogg audio sample.".into());
    }
    let display_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("voice-sample.wav")
        .to_string();

    let raw_bytes = if ext != "wav" {
        convert_audio_to_wav_if_possible(path).unwrap_or_else(|| fs::read(path).unwrap_or_default())
    } else {
        fs::read(path).map_err(|e| format!("Could not read audio sample: {e}"))?
    };

    if raw_bytes.len() < MIN_CLONE_AUDIO_BYTES {
        return Err(
            "Audio sample is too small (minimum 1 KB). Use a 6 to 15 second recording.".into(),
        );
    }
    if raw_bytes.len() > MAX_CLONE_AUDIO_BYTES {
        return Err("Audio sample exceeds 8 MB. Trim to 6 to 15 seconds and retry.".into());
    }
    Ok((display_name, raw_bytes))
}

fn convert_audio_to_wav_if_possible(input: &Path) -> Option<Vec<u8>> {
    let cache_dir = default_config_dir().join("voice-cache");
    fs::create_dir_all(&cache_dir).ok()?;
    let seq = VOICE_PLAY_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let out_path = cache_dir.join(format!("converted-{seq}.wav"));

    #[cfg(target_os = "macos")]
    {
        if Path::new("/usr/bin/afconvert").is_file() {
            let ok = Command::new("/usr/bin/afconvert")
                .args(["-f", "WAVE", "-d", "LEI16@16000", "-c", "1"])
                .arg(input)
                .arg(&out_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                let bytes = fs::read(&out_path).ok();
                let _ = fs::remove_file(&out_path);
                if bytes
                    .as_ref()
                    .is_some_and(|b| b.len() >= MIN_CLONE_AUDIO_BYTES)
                {
                    return bytes;
                }
            }
            let _ = fs::remove_file(&out_path);
        }
    }

    if let Some(ffmpeg) = resolve_command_path("ffmpeg") {
        let mut cmd = Command::new(ffmpeg);
        crate::permissions::configure_background_command(&mut cmd);
        let ok = cmd
            .env("PATH", enriched_path_env())
            .arg("-y")
            .arg("-i")
            .arg(input)
            .args(["-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"])
            .arg(&out_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            let bytes = fs::read(&out_path).ok();
            let _ = fs::remove_file(&out_path);
            if bytes
                .as_ref()
                .is_some_and(|b| b.len() >= MIN_CLONE_AUDIO_BYTES)
            {
                return bytes;
            }
        }
        let _ = fs::remove_file(&out_path);
    }
    None
}

/// Opens a native OS file picker filtered to audio clips (`.wav`, `.m4a`, `.mp3`, `.flac`, `.ogg`).
pub fn pick_audio_file_native() -> Result<Option<PathBuf>, String> {
    #[cfg(target_os = "macos")]
    {
        let script = r#"POSIX path of (choose file with prompt "Select a 6 to 15 second voice sample (.wav, .m4a, .mp3)" of type {"wav", "m4a", "mp3", "aiff", "flac", "public.audio"})"#;
        let output = Command::new("/usr/bin/osascript")
            .args(["-e", script])
            .output()
            .map_err(|e| format!("Could not open file chooser: {e}"))?;
        if !output.status.success() {
            return Ok(None);
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path_str.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PathBuf::from(path_str)))
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(zenity) = resolve_command_path("zenity") {
            let output = Command::new(zenity)
                .args([
                    "--file-selection",
                    "--title=Select voice sample",
                    "--file-filter=Audio files | *.wav *.m4a *.mp3 *.flac *.ogg",
                ])
                .output()
                .map_err(|e| format!("Could not open file chooser: {e}"))?;
            if !output.status.success() {
                return Ok(None);
            }
            let p = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Ok((!p.is_empty()).then(|| PathBuf::from(p)));
        }
        Err("No graphical file chooser found. Enter the audio file path directly.".into())
    }
    #[cfg(target_os = "windows")]
    {
        let script = "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.OpenFileDialog; $f.Filter = 'Audio Files|*.wav;*.m4a;*.mp3;*.flac;*.ogg'; if ($f.ShowDialog() -eq 'OK') { Write-Output $f.FileName }";
        let mut cmd = Command::new("powershell");
        crate::permissions::configure_background_command(&mut cmd);
        let output = cmd
            .args(["-NoProfile", "-Command", script])
            .output()
            .map_err(|e| format!("Could not open file chooser: {e}"))?;
        if !output.status.success() {
            return Ok(None);
        }
        let p = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok((!p.is_empty()).then(|| PathBuf::from(p)))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud_vms::CloudHttpResponse;
    use std::cell::RefCell;

    struct MockVoiceTransport {
        responses: RefCell<Vec<CloudHttpResponse>>,
        captured: RefCell<Vec<CloudHttpRequest>>,
    }

    impl MockVoiceTransport {
        fn new(responses: Vec<CloudHttpResponse>) -> Self {
            Self {
                responses: RefCell::new(responses),
                captured: RefCell::new(Vec::new()),
            }
        }
    }

    impl CloudHttpTransport for MockVoiceTransport {
        fn send(&self, req: &CloudHttpRequest) -> Result<CloudHttpResponse, String> {
            self.captured.borrow_mut().push(req.clone());
            let mut resps = self.responses.borrow_mut();
            if resps.is_empty() {
                return Err("No mock response queued".into());
            }
            Ok(resps.remove(0))
        }
    }

    fn test_auth() -> CloudGatewayAuth {
        CloudGatewayAuth {
            session_cookie: Some("__Host-eigna=recorded_session".into()),
            api_key: None,
            delegation_token: None,
        }
    }

    #[test]
    fn default_voice_falls_back_to_eigna_aria_and_formats_display_names() {
        let catalog = vec![
            BotVoiceProfile {
                id: BUILTIN_VOICE_ARIA.into(),
                name: "Aria".into(),
                origin: "builtin".into(),
                language: "Multilingual".into(),
                description: "Warm studio voice".into(),
            },
            BotVoiceProfile {
                id: BUILTIN_VOICE_ATLAS.into(),
                name: "Atlas".into(),
                origin: "builtin".into(),
                language: "Multilingual".into(),
                description: "Calm baritone".into(),
            },
            BotVoiceProfile {
                id: "eigna-org-a1b2c3d4e5f6-alex-99ab12".into(),
                name: "Alex".into(),
                origin: "cloned".into(),
                language: "Multilingual".into(),
                description: "Custom organization voice".into(),
            },
        ];

        assert_eq!(resolve_bot_voice_id(None), "eigna-aria");
        assert_eq!(resolve_bot_voice_id(Some("   ")), "eigna-aria");
        assert_eq!(resolve_bot_voice_id(Some("eigna-atlas")), "eigna-atlas");
        assert_eq!(voice_display_name(None, &catalog), "Aria");
        assert_eq!(voice_display_name(Some("eigna-atlas"), &catalog), "Atlas");
        assert_eq!(
            voice_display_name(Some("eigna-org-a1b2c3d4e5f6-alex-99ab12"), &catalog),
            "Alex"
        );
        assert_eq!(catalog[2].display_label(), "Alex (Cloned)");
        assert_eq!(catalog[0].display_label(), "Aria");
    }

    #[test]
    fn fetch_bot_voices_parses_recorded_builtin_and_cloned_catalog() {
        let recorded = r#"{
            "object": "list",
            "model": "kata-voice-duplex-v1",
            "voice_engine": "eigna-voice-studio-v1",
            "voices": [
                {"id": "eigna-aria", "name": "Aria", "origin": "builtin", "language": "Multilingual", "description": "Warm, articulate studio voice"},
                {"id": "eigna-atlas", "name": "Atlas", "origin": "builtin", "language": "Multilingual", "description": "Calm, grounded studio baritone"},
                {"id": "eigna-org-123456abcdef-alex-ab12cd", "name": "Alex", "origin": "cloned", "language": "Multilingual", "description": "Custom organization voice"}
            ]
        }"#;
        let mock = MockVoiceTransport::new(vec![CloudHttpResponse {
            status: 200,
            body: recorded.into(),
        }]);
        let voices =
            fetch_bot_voices_with_transport("https://api.eigna.ai", &test_auth(), &mock).unwrap();
        assert_eq!(voices.len(), 3);
        assert_eq!(voices[0].id, "eigna-aria");
        assert_eq!(voices[1].id, "eigna-atlas");
        assert_eq!(voices[2].name, "Alex");
        assert!(voices[2].is_cloned());

        let sent = &mock.captured.borrow()[0];
        assert_eq!(sent.method, "GET");
        assert_eq!(sent.url, "https://api.eigna.ai/v1/bots/voices");
    }

    #[test]
    fn clone_owner_voice_sends_strict_allowed_keys_and_parses_201() {
        let recorded = r#"{
            "id": "eigna-org-123456abcdef-alex-7f8e9a",
            "name": "Alex",
            "origin": "cloned",
            "language": "English",
            "voice_engine": "eigna-voice-studio-v1"
        }"#;
        let mock = MockVoiceTransport::new(vec![CloudHttpResponse {
            status: 201,
            body: recorded.into(),
        }]);
        let sample = vec![0x52u8; 2048];
        let cloned = clone_owner_voice_with_transport(
            "https://api.eigna.ai",
            &test_auth(),
            "Alex",
            &sample,
            Some("Hello from Eigna Bots."),
            Some("English"),
            &mock,
        )
        .unwrap();
        assert_eq!(cloned.id, "eigna-org-123456abcdef-alex-7f8e9a");
        assert_eq!(cloned.name, "Alex");
        assert!(cloned.is_cloned());

        let sent = &mock.captured.borrow()[0];
        assert_eq!(sent.method, "POST");
        assert_eq!(sent.url, "https://api.eigna.ai/v1/bots/voices/clone");
        let body_json: serde_json::Value =
            serde_json::from_slice(sent.body.as_ref().unwrap()).unwrap();
        let obj = body_json.as_object().unwrap();
        for key in obj.keys() {
            assert!(
                matches!(key.as_str(), "name" | "audio_b64" | "ref_text" | "language"),
                "unexpected clone key: {key}"
            );
        }
        assert_eq!(obj["name"], "Alex");
        assert_eq!(obj["ref_text"], "Hello from Eigna Bots.");
        assert_eq!(obj["language"], "English");
    }

    #[test]
    fn synthesize_bot_speech_sends_strict_payload_and_decodes_wav() {
        let wav_b64 = B64.encode(b"RIFF\x24\x00\x00\x00WAVEfmt ");
        let recorded = serde_json::json!({
            "audio_b64": wav_b64,
            "mime_type": "audio/wav",
            "voice_id": "eigna-atlas",
            "voice_engine": "eigna-voice-studio-v1"
        })
        .to_string();
        let mock = MockVoiceTransport::new(vec![CloudHttpResponse {
            status: 200,
            body: recorded,
        }]);
        let res = synthesize_bot_speech_with_transport(
            "https://api.eigna.ai",
            &test_auth(),
            "Ship report ready.",
            Some("eigna-atlas"),
            None,
            Some(1.0),
            &mock,
        )
        .unwrap();
        assert_eq!(res.voice_id, "eigna-atlas");
        assert_eq!(res.mime_type, "audio/wav");
        let bytes = decode_audio_b64(&res.audio_b64).unwrap();
        assert!(bytes.starts_with(b"RIFF"));

        let sent = &mock.captured.borrow()[0];
        assert_eq!(sent.url, "https://api.eigna.ai/v1/bots/voice/speech");
        let obj = serde_json::from_slice::<serde_json::Value>(sent.body.as_ref().unwrap())
            .unwrap()
            .as_object()
            .unwrap()
            .clone();
        for key in obj.keys() {
            assert!(
                matches!(key.as_str(), "text" | "voice_id" | "language" | "speed"),
                "unexpected speech key: {key}"
            );
        }
    }

    #[test]
    fn duplex_voice_turn_bounds_messages_and_parses_recorded_reply() {
        let wav_b64 = B64.encode(b"RIFF\x24\x00\x00\x00WAVEfmt ");
        let recorded = serde_json::json!({
            "text": "All systems are green and ready for launch.",
            "audio_b64": wav_b64,
            "mime_type": "audio/wav",
            "voice_id": "eigna-org-123456abcdef-alex-7f8e9a",
            "model": "kata-voice-duplex-v1"
        })
        .to_string();
        let mock = MockVoiceTransport::new(vec![CloudHttpResponse {
            status: 200,
            body: recorded,
        }]);

        let history: Vec<ChatMessage> = (0..25)
            .map(|idx| ChatMessage {
                id: format!("m-{idx}"),
                role: if idx % 2 == 0 {
                    "user".into()
                } else {
                    "assistant".into()
                },
                content: format!("Turn message {idx}"),
                timestamp: "10:00".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            })
            .collect();
        let req = build_duplex_voice_request(
            "Release Bot",
            Some("Keep answers crisp."),
            Some("eigna-org-123456abcdef-alex-7f8e9a"),
            None,
            &history,
        )
        .unwrap();
        assert_eq!(req.messages.len(), MAX_DUPLEX_MESSAGES);
        assert_eq!(req.voice_id, "eigna-org-123456abcdef-alex-7f8e9a");

        let res =
            run_duplex_voice_turn_with_transport("https://api.eigna.ai", &test_auth(), &req, &mock)
                .unwrap();
        assert_eq!(res.model, "kata-voice-duplex-v1");
        assert_eq!(res.voice_id, "eigna-org-123456abcdef-alex-7f8e9a");
        assert!(res.text.contains("All systems are green"));

        let sent = &mock.captured.borrow()[0];
        assert_eq!(sent.url, "https://api.eigna.ai/v1/bots/voice/duplex");
        let obj = serde_json::from_slice::<serde_json::Value>(sent.body.as_ref().unwrap())
            .unwrap()
            .as_object()
            .unwrap()
            .clone();
        for key in obj.keys() {
            assert!(
                matches!(
                    key.as_str(),
                    "bot_name" | "instructions" | "voice_id" | "language" | "messages"
                ),
                "unexpected duplex key: {key}"
            );
        }
    }

    #[test]
    fn unauthorized_voice_response_maps_to_session_expired_error() {
        let mock = MockVoiceTransport::new(vec![CloudHttpResponse {
            status: 401,
            body: r#"{"error":{"code":"unauthorized"}}"#.into(),
        }]);
        let err = fetch_bot_voices_with_transport("https://api.eigna.ai", &test_auth(), &mock)
            .unwrap_err();
        assert_eq!(err, EIGNA_SESSION_EXPIRED_MSG);
    }

    #[test]
    fn voice_preview_cache_sanitizes_keys_persists_wav_and_resolves_three_playback_states() {
        assert_eq!(sanitize_voice_cache_key("eigna-aria"), "eigna-aria");
        assert_eq!(
            sanitize_voice_cache_key("../../Evil Voice/ID!"),
            "evil_voice_id"
        );
        assert_eq!(sanitize_voice_cache_key("   "), "default");

        let tmp = std::env::temp_dir().join(format!(
            "eigna-voice-preview-cache-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let path = voice_preview_cache_path_in(&tmp, "eigna-org-abc-alex-01");
        assert!(path.ends_with(
            Path::new("cache")
                .join("voice-previews")
                .join("eigna-org-abc-alex-01.wav")
        ));
        assert!(load_cached_voice_preview_in(&tmp, "eigna-org-abc-alex-01").is_none());

        // Reject invalid non-WAV payloads
        assert!(save_cached_voice_preview_in(&tmp, "eigna-aria", b"not-a-wav").is_err());

        // Save and reload a valid RIFF WAV clip
        let mut fake_wav = Vec::with_capacity(64);
        fake_wav.extend_from_slice(b"RIFF");
        fake_wav.extend_from_slice(&[0u8; 60]);
        save_cached_voice_preview_in(&tmp, "eigna-org-abc-alex-01", &fake_wav).unwrap();
        let loaded = load_cached_voice_preview_in(&tmp, "eigna-org-abc-alex-01").unwrap();
        assert_eq!(loaded, fake_wav);
        let _ = fs::remove_dir_all(&tmp);

        // 3-state Idle -> Loading -> Playing -> Idle transition
        assert_eq!(
            voice_playback_state_for("eigna-aria", None, None),
            VoicePlaybackState::Idle
        );
        assert_eq!(
            voice_playback_state_for("eigna-aria", Some("eigna-aria"), None),
            VoicePlaybackState::Loading
        );
        assert_eq!(
            voice_playback_state_for("eigna-atlas", Some("eigna-aria"), None),
            VoicePlaybackState::Idle
        );
        assert_eq!(
            voice_playback_state_for("eigna-aria", None, Some("eigna-aria")),
            VoicePlaybackState::Playing
        );
        assert_eq!(
            voice_playback_state_for("eigna-aria", None, None),
            VoicePlaybackState::Idle
        );
    }

    #[test]
    fn transcribe_voice_wav_builds_multipart_request_and_parses_transcript() {
        let wav = crate::voice_recorder::encode_pcm16_wav(&[0, 120, -120, 42], 16_000, 1);
        let mock = MockVoiceTransport::new(vec![CloudHttpResponse {
            status: 200,
            body: r#"{"text":"  Deploy the latest build to staging.  "}"#.into(),
        }]);
        let transcript =
            transcribe_voice_wav_with_transport("https://api.eigna.ai", &test_auth(), &wav, &mock)
                .unwrap();
        assert_eq!(transcript, "Deploy the latest build to staging.");

        let sent = &mock.captured.borrow()[0];
        assert_eq!(sent.method, "POST");
        assert_eq!(sent.url, "https://api.eigna.ai/v1/audio/transcriptions");
        let ct = sent
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("Content-Type"))
            .map(|(_, v)| v.as_str())
            .unwrap_or("");
        assert!(
            ct.starts_with("multipart/form-data; boundary=----EignaVoiceBoundary"),
            "unexpected content-type: {ct}"
        );
        let body = sent.body.as_ref().unwrap();
        let body_lossy = String::from_utf8_lossy(body);
        assert!(body_lossy.contains("name=\"file\"; filename=\"recording.wav\""));
        assert!(body_lossy.contains("Content-Type: audio/wav"));
        assert!(body_lossy.contains("name=\"model\"\r\n\r\neigna-transcribe-v1"));
    }

    #[test]
    fn transcribe_voice_wav_rejects_invalid_wav_and_empty_transcript() {
        let mock = MockVoiceTransport::new(vec![CloudHttpResponse {
            status: 200,
            body: r#"{"text":"   "}"#.into(),
        }]);
        assert!(transcribe_voice_wav_with_transport(
            "https://api.eigna.ai",
            &test_auth(),
            b"not-a-wav",
            &mock,
        )
        .is_err());
        assert!(mock.captured.borrow().is_empty());

        let wav = crate::voice_recorder::encode_pcm16_wav(&[0; 16], 16_000, 1);
        let err =
            transcribe_voice_wav_with_transport("https://api.eigna.ai", &test_auth(), &wav, &mock)
                .unwrap_err();
        assert!(err.contains("No speech detected"));
    }

    #[test]
    fn bot_voice_player_validates_wav_header_before_spawning_player() {
        let tmp = std::env::temp_dir().join(format!(
            "eigna-voice-player-validation-test-{}",
            std::process::id()
        ));
        let mut player = BotVoicePlayer::new(tmp.clone());
        assert!(player.play_wav_bytes(&[]).is_err());
        assert!(player.play_wav_bytes(b"not-a-riff-wave-file").is_err());
        let _ = fs::remove_dir_all(&tmp);
    }
}
