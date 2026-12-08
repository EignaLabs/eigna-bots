/**
 * Dynamic per-model and per-harness capability engine (parity with desktop-gpui/src/engines.rs).
 * Drives Model Picker chips, composer attachment validation, live duplex gating, and video/image generation controls.
 */

export type AttachmentRoute = "direct" | "via_tools";
export type MediaGenMode = "video" | "motion" | "swap" | "image";
export type VideoWireMode = "auto" | "animate" | "replace";

export interface ModelCapabilities {
  textIn: boolean;
  textOut: boolean;
  imageIn: boolean;
  videoInNative: boolean;
  videoViaTools: boolean;
  audioFileIn: boolean;
  audioDuplexLive: boolean;
  imageGen: boolean;
  videoGen: boolean;
  videoEdit: boolean;
  tools: boolean;
}

export function isVideoEditMode(mode: MediaGenMode): boolean {
  return mode === "motion" || mode === "swap";
}

export function mediaModeLabel(mode: MediaGenMode): string {
  switch (mode) {
    case "video":
      return "Video";
    case "motion":
      return "Motion";
    case "swap":
      return "Swap";
    case "image":
      return "Image";
  }
}

export function videoWireModeForMediaMode(
  mode: MediaGenMode
): VideoWireMode | undefined {
  if (mode === "motion") return "animate";
  if (mode === "swap") return "replace";
  return undefined;
}

export interface VideoAspectPreset {
  readonly id: "9:16" | "16:9" | "720p" | "720p_9x16";
  readonly label: string;
  readonly size: string;
  readonly hint: string;
}

export const VIDEO_ASPECT_PRESETS: readonly VideoAspectPreset[] = [
  { id: "9:16", label: "9:16", size: "480x832", hint: "Reels/TikTok" },
  { id: "16:9", label: "16:9", size: "832x480", hint: "Widescreen" },
  { id: "720p", label: "720p", size: "1280x720", hint: "720p 16:9" },
  { id: "720p_9x16", label: "720p 9:16", size: "720x1280", hint: "720p Vertical" },
] as const;

export const VIDEO_DURATION_OPTIONS = [3, 5] as const;
export type VideoDurationSeconds = (typeof VIDEO_DURATION_OPTIONS)[number];

export function videoAspectBadgeForSize(size: string): string {
  switch (size.trim()) {
    case "480x832":
      return "9:16";
    case "832x480":
      return "16:9";
    case "1280x720":
      return "720p";
    case "720x1280":
      return "720p 9:16";
    default:
      return size.trim();
  }
}

export function textOnlyCapabilities(): ModelCapabilities {
  return {
    textIn: true,
    textOut: true,
    imageIn: false,
    videoInNative: false,
    videoViaTools: false,
    audioFileIn: false,
    audioDuplexLive: false,
    imageGen: false,
    videoGen: false,
    videoEdit: false,
    tools: false,
  };
}

export function supportsMediaGeneration(caps: ModelCapabilities): boolean {
  return caps.videoGen || caps.videoEdit || caps.imageGen;
}

export function availableMediaModes(caps: ModelCapabilities): MediaGenMode[] {
  const modes: MediaGenMode[] = [];
  if (caps.videoGen) modes.push("video");
  if (caps.videoEdit) {
    modes.push("motion");
    modes.push("swap");
  }
  if (caps.imageGen) modes.push("image");
  return modes;
}

export function capabilityTags(caps: ModelCapabilities): string[] {
  const out: string[] = [];
  if (caps.videoGen) out.push("Video Gen");
  if (caps.videoEdit) out.push("Motion / Swap");
  if (caps.imageGen) out.push("Image Gen");
  if (caps.audioDuplexLive) out.push("Duplex Live");
  if (caps.videoInNative) out.push("Video");
  else if (caps.videoViaTools) out.push("Video · Tools");
  if (caps.imageIn) out.push("Image");
  if (caps.audioFileIn) out.push("Audio");
  if (caps.tools) out.push("Tools");
  return out;
}

export function nextVideoAspectSize(currentSize: string): string {
  const idx = VIDEO_ASPECT_PRESETS.findIndex((p) => p.size === currentSize.trim());
  const nextIdx = idx < 0 ? 0 : (idx + 1) % VIDEO_ASPECT_PRESETS.length;
  return VIDEO_ASPECT_PRESETS[nextIdx]?.size ?? VIDEO_ASPECT_PRESETS[0].size;
}

export function modelCapabilitiesSummary(caps: ModelCapabilities): string[] {
  const out: string[] = [];
  if (caps.videoGen) out.push("Video");
  if (caps.videoEdit) {
    out.push("Motion");
    out.push("Swap");
  }
  if (caps.imageGen) out.push("Image");
  if (caps.audioDuplexLive) out.push("Duplex Voice");
  if (caps.videoInNative && !caps.videoGen) out.push("Video Input");
  else if (caps.videoViaTools && !caps.videoGen) out.push("Video Tools");
  if (caps.imageIn && !supportsMediaGeneration(caps)) out.push("Vision");
  if (caps.audioFileIn && !caps.audioDuplexLive) out.push("Audio");
  if (caps.tools) out.push("Tools");
  if (out.length === 0 && caps.textIn) out.push("Text");
  return out;
}

export function formatModelCapabilitiesCaption(caps: ModelCapabilities): string {
  return `Model Capabilities · ${modelCapabilitiesSummary(caps).join(" · ")}`;
}

export type ComposerPlusActionId =
  | "add_files"
  | "add_ref_image"
  | "add_driving_video"
  | "import_sessions"
  | "new_group"
  | "spawn_bot"
  | "create_video"
  | "motion_transfer"
  | "character_swap"
  | "create_image"
  | "talk_live";

export interface ComposerPlusMenuItem {
  readonly id: ComposerPlusActionId;
  readonly title: string;
  readonly subtitle: string;
}

export function composerPlusMenuItems(
  caps: ModelCapabilities,
  options?: {
    includeFiles?: boolean;
    includeImport?: boolean;
    includeNewGroup?: boolean;
    includeSpawnBot?: boolean;
  }
): {
  attachActions: ComposerPlusMenuItem[];
  capabilityActions: ComposerPlusMenuItem[];
} {
  const attachActions: ComposerPlusMenuItem[] = [];
  if (options?.includeFiles !== false) {
    attachActions.push({
      id: "add_files",
      title: "Add photos & files",
      subtitle: "Upload from device",
    });
  }
  if (caps.imageIn || caps.videoGen || caps.videoEdit) {
    attachActions.push({
      id: "add_ref_image",
      title: "Add reference image",
      subtitle: "Character or first-frame image",
    });
  }
  if (caps.videoEdit) {
    attachActions.push({
      id: "add_driving_video",
      title: "Add driving video",
      subtitle: "Performer video for Motion or Swap",
    });
  }
  if (options?.includeImport) {
    attachActions.push({
      id: "import_sessions",
      title: "Import sessions",
      subtitle: "Bring chats from other tools",
    });
  }
  if (options?.includeNewGroup) {
    attachActions.push({
      id: "new_group",
      title: "New Group",
      subtitle: "Collaborate with multiple Bots",
    });
  }
  if (options?.includeSpawnBot) {
    attachActions.push({
      id: "spawn_bot",
      title: "Spawn Bot",
      subtitle: "Create a specialist Bot",
    });
  }

  const capabilityActions: ComposerPlusMenuItem[] = [];
  if (caps.videoGen) {
    capabilityActions.push({
      id: "create_video",
      title: "Create video",
      subtitle: "Generate a video clip",
    });
  }
  if (caps.videoEdit) {
    capabilityActions.push({
      id: "motion_transfer",
      title: "Motion transfer",
      subtitle: "Animate character from a video",
    });
    capabilityActions.push({
      id: "character_swap",
      title: "Character swap",
      subtitle: "Swap character into a video",
    });
  }
  if (caps.imageGen) {
    capabilityActions.push({
      id: "create_image",
      title: "Create image",
      subtitle: "Generate a still image",
    });
  }
  if (caps.audioDuplexLive) {
    capabilityActions.push({
      id: "talk_live",
      title: "Talk live",
      subtitle: "Real-time full-duplex voice",
    });
  }

  return { attachActions, capabilityActions };
}

export const EIGNA_MARK_VIEWBOX = "0 0 433.01 651.8";

export const EIGNA_MARK_BASE_CROSSINGS: readonly string[] = [
  "M120.76 25.9L216.51 51.8L312.25 25.9L216.51 0Z",
  "M48.96 125.9L216.51 151.18L384.06 125.9L216.51 100.62Z",
  "M11.71 225.9L216.51 251.09L421.31 225.9L216.51 200.71Z",
  "M0 325.9L216.51 351.07L433.01 325.9L216.51 300.73Z",
  "M11.71 425.9L216.51 451.09L421.31 425.9L216.51 400.71Z",
  "M48.96 525.9L216.51 551.18L384.06 525.9L216.51 500.62Z",
  "M120.76 625.9L216.51 651.8L312.25 625.9L216.51 600Z",
] as const;

const EIGNA_CROSSING_GEOMETRY: readonly [number, number, number][] = [
  [25.9, 95.745, 25.9],
  [125.9, 167.55, 25.28],
  [225.9, 204.8, 25.19],
  [325.9, 216.505, 25.17],
  [425.9, 204.8, 25.19],
  [525.9, 167.55, 25.28],
  [625.9, 95.745, 25.9],
];

export function eignaVoiceWavePaths(phaseRad: number): string[] {
  const cx = 216.51;
  return EIGNA_CROSSING_GEOMETRY.map(([cy, hw, hh], i) => {
    const wave = 0.5 + 0.5 * Math.sin(phaseRad - i * 0.85);
    const sx = 0.54 + 0.46 * wave;
    const sy = 0.82 + 0.18 * wave;
    const left = Math.max(0, cx - hw * sx);
    const right = Math.min(433.01, cx + hw * sx);
    const top = Math.max(0, cy - hh * sy);
    const bottom = Math.min(651.8, cy + hh * sy);
    return `M${left.toFixed(2)} ${cy.toFixed(2)}L${cx.toFixed(2)} ${bottom.toFixed(2)}L${right.toFixed(2)} ${cy.toFixed(2)}L${cx.toFixed(2)} ${top.toFixed(2)}Z`;
  });
}

export function normalizedFileExtension(pathOrExt: string): string {
  const trimmed = pathOrExt.trim();
  if (!trimmed) return "";
  const segments = trimmed.split(/[/\\]/);
  const filePart = segments[segments.length - 1] ?? trimmed;
  const dot = filePart.lastIndexOf(".");
  const ext =
    dot >= 0
      ? filePart.slice(dot + 1)
      : !trimmed.includes("/") && !trimmed.includes("\\")
        ? filePart
        : "";
  return ext.trim().replace(/^\.+/, "").toLowerCase();
}

const IMAGE_EXTS = new Set([
  "png",
  "jpg",
  "jpeg",
  "webp",
  "gif",
  "bmp",
  "heic",
  "dcm",
  "dicom",
]);
const VIDEO_EXTS = new Set(["mp4", "mov", "webm", "mkv", "m4v", "avi"]);
const AUDIO_EXTS = new Set(["wav", "mp3", "m4a", "ogg", "flac", "aac"]);

export const LIVE_DUPLEX_SELECTED_NOTICE =
  "Live Duplex voice mode selected. Attach an audio clip or use text while real-time mic streaming finishes connecting.";
export const AUDIO_TRANSCRIPTION_NOTICE =
  "Audio transcription uses /v1/audio/transcriptions. Attach a .wav or .mp3 clip.";

export function isImageAttachment(pathOrExt: string): boolean {
  return IMAGE_EXTS.has(normalizedFileExtension(pathOrExt));
}

export function isVideoAttachment(pathOrExt: string): boolean {
  return VIDEO_EXTS.has(normalizedFileExtension(pathOrExt));
}

export function isAudioAttachment(pathOrExt: string): boolean {
  return AUDIO_EXTS.has(normalizedFileExtension(pathOrExt));
}

export type AttachmentValidationResult =
  | { ok: true; route: AttachmentRoute }
  | { ok: false; error: string };

export function validateAttachment(
  caps: ModelCapabilities,
  pathOrExt: string
): AttachmentValidationResult {
  if (isImageAttachment(pathOrExt)) {
    if (caps.imageIn) return { ok: true, route: "direct" };
    return {
      ok: false,
      error: "This model doesn't accept images. Switch to a vision or media model.",
    };
  }
  if (isVideoAttachment(pathOrExt)) {
    if (caps.videoInNative) return { ok: true, route: "direct" };
    if (caps.videoViaTools) return { ok: true, route: "via_tools" };
    return {
      ok: false,
      error:
        "This model can't inspect video files. Switch to a multimodal model or local coding harness.",
    };
  }
  if (isAudioAttachment(pathOrExt)) {
    if (caps.audioFileIn) return { ok: true, route: "direct" };
    return {
      ok: false,
      error:
        "This model doesn't accept audio files. Switch to an audio-capable model or use dictation.",
    };
  }
  if (caps.textIn) {
    return { ok: true, route: "direct" };
  }
  return { ok: false, error: "This model doesn't accept text files." };
}

export function validateLiveDuplex(
  caps: ModelCapabilities
): { ok: true } | { ok: false; error: string } {
  if (caps.audioDuplexLive) return { ok: true };
  return {
    ok: false,
    error: "Only live duplex models support real-time audio.",
  };
}

export function effectiveMediaMode(
  caps: ModelCapabilities,
  preferred: MediaGenMode = "video"
): MediaGenMode | null {
  const modes = availableMediaModes(caps);
  if (modes.length === 0) return null;
  if (modes.includes(preferred)) return preferred;
  return modes[0] ?? null;
}

export function composerPlaceholderForCapabilities(
  caps: ModelCapabilities,
  preferredMode: MediaGenMode,
  fallbackPlaceholder: string
): string {
  const mode = effectiveMediaMode(caps, preferredMode);
  if (mode === "video") return "Describe the video you want to generate...";
  if (mode === "motion") {
    return "Optional: describe scene or name a trained character (e.g. Roman)...";
  }
  if (mode === "swap") {
    return "Optional: describe lighting or name a trained character (e.g. Roman)...";
  }
  if (mode === "image") return "Describe the image you want to generate...";
  return fallbackPlaceholder;
}

export function validateVideoEditSubmission(params: {
  mode: MediaGenMode | null;
  referenceVideoB64?: string | null;
  consentConfirmed: boolean;
}): { ok: true } | { ok: false; error: string } {
  const { mode, referenceVideoB64, consentConfirmed } = params;
  if (!mode || !isVideoEditMode(mode)) {
    return { ok: true };
  }
  const label = mediaModeLabel(mode);
  if (!referenceVideoB64 || !referenceVideoB64.trim()) {
    return {
      ok: false,
      error: `Attach a driving reference video (.mp4, .mov, or .webm) before running ${label} mode.`,
    };
  }
  if (!consentConfirmed) {
    return {
      ok: false,
      error: `Confirm performer consent before running ${label} mode.`,
    };
  }
  return { ok: true };
}

const VIDEO_EDIT_TECHNIQUES = new Set([
  "video_character_edit",
  "motion_transfer",
  "character_swap",
  "video_edit",
  "video_editing",
]);

export function hasVideoEditTechnique(raw: unknown): boolean {
  if (!Array.isArray(raw)) return false;
  return raw.some(
    (entry) =>
      typeof entry === "string" &&
      VIDEO_EDIT_TECHNIQUES.has(entry.trim().toLowerCase())
  );
}

function readBool(obj: Record<string, unknown>, key: string): boolean | undefined {
  const val = obj[key];
  return typeof val === "boolean" ? val : undefined;
}

/**
 * Parses Eigna gateway `/v1/models` `capabilities` JSON together with model ID and business kind.
 */
export function parseEignaModelCapabilities(
  modelId: string,
  businessOrKind?: string | null,
  capsRaw?: unknown
): ModelCapabilities {
  const caps = textOnlyCapabilities();
  const id = modelId.trim().toLowerCase();
  const biz = (businessOrKind ?? "").trim().toLowerCase();

  const isMediaVideo =
    biz === "media" ||
    biz === "video" ||
    id === "media" ||
    id.includes("-video") ||
    id.includes("video-") ||
    id.includes("_video") ||
    id.endsWith("video") ||
    id.includes("-media") ||
    id.includes("media-") ||
    id.includes("_media");
  const isImageOnly =
    !isMediaVideo &&
    (biz === "image" ||
      id.includes("-image") ||
      id.includes("image-") ||
      id.includes("_image"));
  const isDuplexVoice =
    biz === "voice" ||
    biz === "duplex" ||
    biz === "realtime" ||
    id.includes("duplex") ||
    id.includes("realtime") ||
    id.includes("-voice") ||
    id.includes("voice-") ||
    id.includes("_voice");
  const isVisionVertical =
    biz === "healthcare" ||
    biz === "medicine" ||
    biz === "biomedicine" ||
    biz === "vision" ||
    id.includes("vision") ||
    id.includes("radiology") ||
    id.includes("xray") ||
    id.includes("x-ray") ||
    id.includes("vlm") ||
    id.includes("multimodal") ||
    id.includes("omni");

  if (isMediaVideo) {
    caps.videoGen = true;
    caps.imageGen = true;
    caps.imageIn = true;
  } else if (isImageOnly) {
    caps.imageGen = true;
    caps.imageIn = true;
  }
  if (isDuplexVoice) {
    caps.audioDuplexLive = true;
    caps.audioFileIn = true;
  }
  if (isVisionVertical) {
    caps.imageIn = true;
    caps.tools = true;
  }
  if (!isMediaVideo && !isImageOnly && !isDuplexVoice) {
    caps.tools = true;
  }

  if (capsRaw && typeof capsRaw === "object" && !Array.isArray(capsRaw)) {
    const obj = capsRaw as Record<string, unknown>;
    const textIn = readBool(obj, "text_input") ?? readBool(obj, "textIn");
    if (textIn !== undefined) caps.textIn = textIn;
    const textOut = readBool(obj, "text_output") ?? readBool(obj, "textOut");
    if (textOut !== undefined) caps.textOut = textOut;

    const explicitImageIn =
      readBool(obj, "image_input") ??
      readBool(obj, "imageIn") ??
      readBool(obj, "vision");
    if (explicitImageIn !== undefined) caps.imageIn = explicitImageIn;

    const videoIn =
      readBool(obj, "video_input") ??
      readBool(obj, "video_in") ??
      readBool(obj, "videoInNative") ??
      readBool(obj, "videoIn");
    if (videoIn !== undefined) caps.videoInNative = videoIn;

    const videoTools = readBool(obj, "video_via_tools") ?? readBool(obj, "videoViaTools");
    if (videoTools !== undefined) caps.videoViaTools = videoTools;

    const explicitAudioIn = readBool(obj, "audio_input") ?? readBool(obj, "audioFileIn");
    if (explicitAudioIn !== undefined) caps.audioFileIn = explicitAudioIn;

    const duplex =
      readBool(obj, "audio_duplex") ??
      readBool(obj, "audioDuplexLive") ??
      readBool(obj, "duplex_audio") ??
      readBool(obj, "realtime_audio");
    if (duplex !== undefined) {
      caps.audioDuplexLive = duplex;
      if (duplex && explicitAudioIn === undefined) {
        caps.audioFileIn = true;
      }
    }

    const explicitImageGen = readBool(obj, "image_generation") ?? readBool(obj, "imageGen");
    if (explicitImageGen !== undefined) caps.imageGen = explicitImageGen;

    const explicitVideoGen = readBool(obj, "video_generation") ?? readBool(obj, "videoGen");
    if (explicitVideoGen !== undefined) caps.videoGen = explicitVideoGen;

    const explicitVideoEdit =
      readBool(obj, "video_edit") ??
      readBool(obj, "video_editing") ??
      readBool(obj, "videoEdit");
    const hasEditTechnique =
      hasVideoEditTechnique(obj.techniques) ||
      readBool(obj, "motion_transfer") === true ||
      readBool(obj, "character_swap") === true;

    const tools = readBool(obj, "tool_calling") ?? readBool(obj, "tools");
    if (tools !== undefined) caps.tools = tools;

    // Fallback gateway registry flags (`image`, `video`).
    const imgFlag = readBool(obj, "image");
    if (imgFlag !== undefined) {
      if (explicitImageGen === undefined) caps.imageGen = imgFlag;
      if (explicitImageIn === undefined && imgFlag) caps.imageIn = true;
    }
    const vidFlag = readBool(obj, "video");
    if (vidFlag !== undefined) {
      if (explicitVideoGen === undefined) caps.videoGen = vidFlag;
      if (explicitImageIn === undefined && vidFlag) caps.imageIn = true;
    }

    if (explicitVideoEdit !== undefined) {
      caps.videoEdit = explicitVideoEdit;
    } else if (hasEditTechnique || (caps.videoGen && caps.videoInNative)) {
      caps.videoEdit = true;
    }
    if (caps.videoEdit && explicitImageIn === undefined) {
      caps.imageIn = true;
    }
  }

  return caps;
}

export function parseCodexModelsCacheModalities(
  rawJson: string
): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  try {
    const parsed = JSON.parse(rawJson) as Record<string, unknown>;
    const models = Array.isArray(parsed.models) ? parsed.models : [];
    for (const entry of models) {
      if (!entry || typeof entry !== "object") continue;
      const rec = entry as Record<string, unknown>;
      const slug = String(rec.slug ?? rec.id ?? "").trim().toLowerCase();
      if (!slug) continue;
      const rawMods = Array.isArray(rec.input_modalities) ? rec.input_modalities : [];
      const mods: string[] = [];
      for (const m of rawMods) {
        if (typeof m === "string") {
          const clean = m.trim().toLowerCase();
          if (clean && !mods.includes(clean)) mods.push(clean);
        }
      }
      if (mods.length > 0) {
        out[slug] = mods;
      }
    }
  } catch {
    return out;
  }
  return out;
}

function isKnownTextOnlySlug(slug: string): boolean {
  const m = slug.trim().toLowerCase();
  return (
    m.startsWith("text-") ||
    m.startsWith("o1-mini") ||
    m.startsWith("gpt-3.5") ||
    m.startsWith("deepseek") ||
    m.startsWith("babbage") ||
    m.startsWith("davinci") ||
    (m.includes("coder") && !m.includes("vl") && !m.includes("vision")) ||
    (m.startsWith("llama") &&
      !m.includes("vision") &&
      !m.includes("scout") &&
      !m.includes("maverick")) ||
    (m.startsWith("qwen") &&
      !m.includes("vl") &&
      !m.includes("omni") &&
      !m.includes("vision")) ||
    (m.startsWith("mistral") && !m.includes("pixtral") && !m.includes("vision"))
  );
}

function isKnownVisionSlug(slug: string): boolean {
  const m = slug.trim().toLowerCase();
  return (
    m.includes("vision") ||
    m.includes("-vl") ||
    m.includes("vl-") ||
    m.includes("llava") ||
    m.includes("bakllava") ||
    m.includes("pixtral") ||
    m.includes("moondream") ||
    m.includes("minicpm-v") ||
    m.includes("gemma3") ||
    m.includes("gemma-3") ||
    m.includes("omni")
  );
}

function applySlugCapabilities(caps: ModelCapabilities, rawSlug: string): void {
  const clean = rawSlug.trim().toLowerCase();
  const slug = clean.includes("/") ? clean.slice(clean.lastIndexOf("/") + 1) : clean;

  if (slug.includes("realtime") || slug.includes("duplex")) {
    caps.audioDuplexLive = true;
    caps.audioFileIn = true;
    caps.tools = true;
    return;
  }
  if (slug.startsWith("sora") || slug.startsWith("veo")) {
    caps.videoGen = true;
    caps.imageIn = true;
    return;
  }
  if (
    slug.startsWith("gpt-image") ||
    slug.startsWith("dall-e") ||
    slug.startsWith("imagen")
  ) {
    caps.imageGen = true;
    return;
  }
  if (slug.startsWith("gemini")) {
    caps.imageIn = true;
    caps.videoInNative = true;
    caps.audioFileIn = true;
    caps.audioDuplexLive = slug.includes("live") || slug.includes("realtime");
    caps.tools = true;
    return;
  }
  if (
    slug.startsWith("claude") ||
    slug === "opus" ||
    slug === "sonnet" ||
    slug === "haiku" ||
    slug === "auto" ||
    slug.startsWith("sonnet-") ||
    slug.startsWith("opus-") ||
    slug.startsWith("haiku-")
  ) {
    caps.imageIn = true;
    caps.tools = true;
    return;
  }
  if (isKnownTextOnlySlug(slug)) {
    caps.imageIn = false;
    caps.videoInNative = false;
    caps.audioFileIn = false;
    caps.audioDuplexLive = false;
    return;
  }
  if (
    slug.startsWith("gpt-4o") ||
    slug.startsWith("gpt-4.1") ||
    slug.startsWith("gpt-4-turbo") ||
    slug.startsWith("gpt-4-vision") ||
    slug.startsWith("gpt-5") ||
    slug.startsWith("gpt-6") ||
    slug.startsWith("o3") ||
    slug.startsWith("o4") ||
    isKnownVisionSlug(slug)
  ) {
    caps.imageIn = true;
    caps.audioFileIn = slug.includes("audio") || slug.includes("omni");
    caps.tools = true;
  }
}

export function capabilitiesForModel(
  engineKind: string,
  modelId: string,
  options?: {
    codexCacheJson?: string;
    eignaBusiness?: string | null;
    eignaCapabilities?: unknown;
  }
): ModelCapabilities {
  const kind = engineKind.trim().toLowerCase();
  const caps = textOnlyCapabilities();

  if (kind === "eigna") {
    return parseEignaModelCapabilities(
      modelId,
      options?.eignaBusiness,
      options?.eignaCapabilities
    );
  }
  if (kind === "codex") {
    caps.videoViaTools = true;
    caps.tools = true;
    const key = modelId.trim().toLowerCase();
    const mods = options?.codexCacheJson
      ? parseCodexModelsCacheModalities(options.codexCacheJson)[key]
      : undefined;
    if (mods && mods.length > 0) {
      caps.textIn = mods.includes("text");
      caps.imageIn = mods.includes("image");
      caps.videoInNative = mods.includes("video");
      caps.audioFileIn = mods.includes("audio");
    } else {
      caps.imageIn = !isKnownTextOnlySlug(modelId);
    }
    return caps;
  }
  if (kind === "claude-code") {
    caps.imageIn = true;
    caps.videoViaTools = true;
    caps.tools = true;
    return caps;
  }
  if (kind === "gemini-cli") {
    caps.imageIn = true;
    caps.videoInNative = true;
    caps.videoViaTools = true;
    caps.audioFileIn = true;
    caps.tools = true;
    return caps;
  }
  if (kind === "antigravity" || kind === "opencode" || kind === "cursor") {
    caps.videoViaTools = true;
    caps.tools = true;
    const base = modelId
      .trim()
      .replace(/-(xhigh|ultra|medium|high|low|max)$/i, "");
    applySlugCapabilities(caps, base);
    caps.audioDuplexLive = false;
    return caps;
  }
  if (kind === "google-gemini") {
    applySlugCapabilities(caps, modelId);
    if (!modelId.trim()) {
      caps.imageIn = true;
      caps.videoInNative = true;
      caps.audioFileIn = true;
      caps.tools = true;
    }
    return caps;
  }
  if (kind === "anthropic") {
    caps.imageIn = true;
    caps.tools = true;
    return caps;
  }
  if (kind === "openai") {
    applySlugCapabilities(caps, modelId);
    caps.tools = !caps.imageGen && !caps.videoGen;
    return caps;
  }
  if (kind === "openrouter") {
    applySlugCapabilities(caps, modelId);
    return caps;
  }

  const m = modelId.trim().toLowerCase();
  if (isKnownVisionSlug(m)) {
    caps.imageIn = true;
  }
  if (m.includes("duplex") || m.includes("realtime")) {
    caps.audioDuplexLive = true;
    caps.audioFileIn = true;
  }
  return caps;
}
