import { describe, expect, it } from "vitest";
import { parseEignaModelsResponse } from "../src/lib/gatewayApi";
import {
  AUDIO_TRANSCRIPTION_NOTICE,
  availableMediaModes,
  capabilitiesForModel,
  capabilityTags,
  composerPlaceholderForCapabilities,
  composerPlusMenuItems,
  effectiveMediaMode,
  EIGNA_MARK_BASE_CROSSINGS,
  EIGNA_MARK_VIEWBOX,
  eignaVoiceWavePaths,
  formatModelCapabilitiesCaption,
  isImageAttachment,
  LIVE_DUPLEX_SELECTED_NOTICE,
  modelCapabilitiesSummary,
  nextVideoAspectSize,
  parseCodexModelsCacheModalities,
  parseEignaModelCapabilities,
  textOnlyCapabilities,
  validateAttachment,
  validateLiveDuplex,
  validateVideoEditSubmission,
  VIDEO_ASPECT_PRESETS,
  VIDEO_DURATION_OPTIONS,
  videoWireModeForMediaMode,
} from "../src/modelCapabilities";

describe("Dynamic ModelCapabilities engine (mobile parity)", () => {
  it("parses Eigna /v1/models capabilities JSON, fallback flags, and business kinds", () => {
    const raw = JSON.stringify({
      object: "list",
      data: [
        {
          id: "eigna-base",
          name: "Eigna Base",
          variant: "base",
          readiness: "ready",
          capabilities: { image: false, video: false },
        },
        {
          id: "studio-video-v1",
          name: "Acme Studio Video",
          business: "media",
          readiness: "ready",
          capabilities: {
            text_input: true,
            text_output: true,
            image_input: true,
            image_generation: true,
            video_generation: true,
            audio_duplex: false,
          },
        },
        {
          id: "acme-video-auto",
          name: "Acme Auto Video",
          business: "media",
          readiness: "ready",
        },
        {
          id: "eigna-voice-duplex",
          name: "Eigna Duplex",
          business: "voice",
          readiness: "ready",
          capabilities: { audio_duplex: true },
        },
        {
          id: "clinic-vision",
          name: "Clinic Imaging",
          business: "healthcare",
          readiness: "ready",
          capabilities: { image: false, video: false },
        },
      ],
    });

    const models = parseEignaModelsResponse(raw);
    const base = models.find((m) => m.id === "eigna-base")!;
    expect(base.capabilities?.videoGen).toBe(false);
    expect(base.capabilities?.imageGen).toBe(false);
    expect(base.capabilities?.imageIn).toBe(false);
    expect(base.capabilities?.audioDuplexLive).toBe(false);

    const studio = models.find((m) => m.id === "studio-video-v1")!;
    expect(studio.capabilities?.videoGen).toBe(true);
    expect(studio.capabilities?.imageGen).toBe(true);
    expect(studio.capabilities?.imageIn).toBe(true);
    expect(capabilityTags(studio.capabilities!)).toContain("Video Gen");
    expect(capabilityTags(studio.capabilities!)).toContain("Image Gen");

    const autoVideo = models.find((m) => m.id === "acme-video-auto")!;
    expect(autoVideo.capabilities?.videoGen).toBe(true);
    expect(autoVideo.capabilities?.imageGen).toBe(true);
    expect(autoVideo.capabilities?.imageIn).toBe(true);

    const duplex = models.find((m) => m.id === "eigna-voice-duplex")!;
    expect(duplex.capabilities?.audioDuplexLive).toBe(true);
    expect(duplex.capabilities?.audioFileIn).toBe(true);
    expect(capabilityTags(duplex.capabilities!)).toContain("Duplex Live");

    const clinic = models.find((m) => m.id === "clinic-vision")!;
    expect(clinic.capabilities?.imageIn).toBe(true);
    expect(clinic.capabilities?.videoGen).toBe(false);
    expect(clinic.capabilities?.audioDuplexLive).toBe(false);

    // Fallback gateway flags `{ image: true, video: true }`.
    const fallback = parseEignaModelCapabilities("org-media-1", null, {
      image: true,
      video: true,
    });
    expect(fallback.videoGen).toBe(true);
    expect(fallback.imageGen).toBe(true);
    expect(fallback.imageIn).toBe(true);
  });

  it("derives accurate capabilities for Codex cache, Claude Code, Gemini, and text-only models", () => {
    const codexCache = JSON.stringify({
      models: [
        { slug: "gpt-6.2-sol", input_modalities: ["text", "image"] },
        { slug: "gpt-text-only", input_modalities: ["text"] },
      ],
    });
    expect(parseCodexModelsCacheModalities(codexCache)["gpt-6.2-sol"]).toEqual([
      "text",
      "image",
    ]);

    const codexVision = capabilitiesForModel("codex", "gpt-6.2-sol", {
      codexCacheJson: codexCache,
    });
    expect(codexVision.imageIn).toBe(true);
    expect(codexVision.videoViaTools).toBe(true);
    expect(codexVision.tools).toBe(true);
    expect(codexVision.audioDuplexLive).toBe(false);
    expect(capabilityTags(codexVision)).toContain("Video · Tools");

    const codexText = capabilitiesForModel("codex", "gpt-text-only", {
      codexCacheJson: codexCache,
    });
    expect(codexText.imageIn).toBe(false);
    expect(codexText.videoViaTools).toBe(true);

    const claude = capabilitiesForModel("claude-code", "claude-opus-4-6");
    expect(claude.imageIn).toBe(true);
    expect(claude.videoViaTools).toBe(true);
    expect(claude.videoInNative).toBe(false);
    expect(claude.audioDuplexLive).toBe(false);

    const gemini = capabilitiesForModel("google-gemini", "gemini-2.5-pro");
    expect(gemini.imageIn).toBe(true);
    expect(gemini.videoInNative).toBe(true);
    expect(gemini.audioFileIn).toBe(true);
    expect(gemini.videoViaTools).toBe(false);

    const localText = capabilitiesForModel("ollama", "llama3.2");
    expect(localText.imageIn).toBe(false);
    expect(localText.videoInNative).toBe(false);
    expect(localText.videoViaTools).toBe(false);
    expect(localText.audioDuplexLive).toBe(false);
  });

  it("enforces strict attachment validation, live duplex gating, and dynamic composer placeholders", () => {
    const textOnly = textOnlyCapabilities();
    expect(validateAttachment(textOnly, "README.md")).toEqual({
      ok: true,
      route: "direct",
    });
    const imgErr = validateAttachment(textOnly, "photo.png");
    expect(imgErr.ok).toBe(false);
    if (!imgErr.ok) {
      expect(imgErr.error).toContain("doesn't accept images");
    }
    const vidErr = validateAttachment(textOnly, "clip.mp4");
    expect(vidErr.ok).toBe(false);
    const duplexErr = validateLiveDuplex(textOnly);
    expect(duplexErr).toEqual({
      ok: false,
      error: "Only live duplex models support real-time audio.",
    });

    const claude = capabilitiesForModel("claude-code", "sonnet");
    expect(validateAttachment(claude, "screen.mov")).toEqual({
      ok: true,
      route: "via_tools",
    });
    expect(validateAttachment(claude, "shot.webp")).toEqual({
      ok: true,
      route: "direct",
    });
    expect(validateLiveDuplex(claude).ok).toBe(false);

    const mediaCaps = parseEignaModelCapabilities("studio-video-v1", "media");
    expect(effectiveMediaMode(mediaCaps)).toBe("video");
    expect(
      composerPlaceholderForCapabilities(mediaCaps, "video", "Message...")
    ).toBe("Describe the video you want to generate...");
    expect(
      composerPlaceholderForCapabilities(mediaCaps, "image", "Message...")
    ).toBe("Describe the image you want to generate...");
    expect(VIDEO_ASPECT_PRESETS.map((p) => p.size)).toEqual([
      "480x832",
      "832x480",
      "1280x720",
      "720x1280",
    ]);
    expect([...VIDEO_DURATION_OPTIONS]).toEqual([3, 5]);
  });

  it("classifies .dcm and .dicom files as medical images and provides honest voice notices", () => {
    expect(isImageAttachment("chest_pa.dcm")).toBe(true);
    expect(isImageAttachment("/studies/scan_001.DICOM")).toBe(true);

    const xrayCaps = parseEignaModelCapabilities("xray-demo");
    expect(xrayCaps.imageIn).toBe(true);
    expect(validateAttachment(xrayCaps, "chest_pa.dcm")).toEqual({
      ok: true,
      route: "direct",
    });
    expect(validateAttachment(xrayCaps, "study/scan.dicom")).toEqual({
      ok: true,
      route: "direct",
    });

    const textOnly = textOnlyCapabilities();
    const dcmErr = validateAttachment(textOnly, "chest_pa.dcm");
    expect(dcmErr.ok).toBe(false);
    if (!dcmErr.ok) {
      expect(dcmErr.error).toContain("doesn't accept images");
    }
    const dicomErr = validateAttachment(textOnly, "study.dicom");
    expect(dicomErr.ok).toBe(false);

    expect(LIVE_DUPLEX_SELECTED_NOTICE).toContain("real-time mic streaming finishes connecting");
    expect(AUDIO_TRANSCRIPTION_NOTICE).toContain("/v1/audio/transcriptions");
    expect(LIVE_DUPLEX_SELECTED_NOTICE).not.toContain("--");
    expect(LIVE_DUPLEX_SELECTED_NOTICE).not.toContain("\u2014");
    expect(AUDIO_TRANSCRIPTION_NOTICE).not.toContain("--");
    expect(AUDIO_TRANSCRIPTION_NOTICE).not.toContain("\u2014");
  });

  it("parses video_edit capabilities, gates Motion and Swap modes, and fails closed without video or consent", () => {
    const explicit = parseEignaModelCapabilities("roman-studio-v2", "media", {
      video_generation: true,
      image_generation: true,
      image_input: true,
      video_edit: true,
    });
    expect(explicit.videoEdit).toBe(true);
    expect(capabilityTags(explicit)).toContain("Motion / Swap");
    expect(availableMediaModes(explicit)).toEqual([
      "video",
      "motion",
      "swap",
      "image",
    ]);
    expect(effectiveMediaMode(explicit, "motion")).toBe("motion");
    expect(effectiveMediaMode(explicit, "swap")).toBe("swap");
    expect(
      composerPlaceholderForCapabilities(explicit, "motion", "Message...")
    ).toContain("Roman");
    expect(
      composerPlaceholderForCapabilities(explicit, "swap", "Message...")
    ).toContain("Roman");

    // Inferred from `video_gen && video_in`
    const inferredVideoIn = parseEignaModelCapabilities("org-studio-edit", null, {
      video_generation: true,
      video_in: true,
    });
    expect(inferredVideoIn.videoEdit).toBe(true);
    expect(inferredVideoIn.imageIn).toBe(true);
    expect(availableMediaModes(inferredVideoIn)).toEqual([
      "video",
      "motion",
      "swap",
    ]);

    // Inferred from nested or top-level `techniques`
    for (const tech of [
      "video_character_edit",
      "motion_transfer",
      "character_swap",
    ]) {
      const fromNested = parseEignaModelCapabilities("org-char-v1", null, {
        techniques: [tech],
      });
      expect(fromNested.videoEdit).toBe(true);
      expect(availableMediaModes(fromNested)).toEqual(["motion", "swap"]);
    }

    const fromTopLevel = parseEignaModelsResponse(
      JSON.stringify({
        object: "list",
        data: [
          {
            id: "roman-studio-v2",
            name: "Roman Studio",
            business: "media",
            readiness: "ready",
            techniques: ["video_character_edit"],
            capabilities: {
              video_generation: true,
              image_generation: true,
            },
          },
        ],
      })
    );
    expect(fromTopLevel[0].capabilities?.videoEdit).toBe(true);

    // Explicit `video_edit: false` overrides inferred flags and hides Motion/Swap.
    const disabled = parseEignaModelCapabilities("studio-video-only", "media", {
      video_generation: true,
      video_input: true,
      video_edit: false,
      techniques: ["motion_transfer"],
    });
    expect(disabled.videoEdit).toBe(false);
    expect(availableMediaModes(disabled)).toEqual(["video", "image"]);
    expect(effectiveMediaMode(disabled, "motion")).toBe("video");

    // Wire mode mapping.
    expect(videoWireModeForMediaMode("video")).toBeUndefined();
    expect(videoWireModeForMediaMode("motion")).toBe("animate");
    expect(videoWireModeForMediaMode("swap")).toBe("replace");
    expect(videoWireModeForMediaMode("image")).toBeUndefined();

    // Fail-closed submission guard.
    const missingVideo = validateVideoEditSubmission({
      mode: "motion",
      referenceVideoB64: null,
      consentConfirmed: true,
    });
    expect(missingVideo.ok).toBe(false);
    if (!missingVideo.ok) {
      expect(missingVideo.error).toContain("driving reference video");
    }

    const missingConsent = validateVideoEditSubmission({
      mode: "swap",
      referenceVideoB64: "AAAAHGZ0eXBpc29t",
      consentConfirmed: false,
    });
    expect(missingConsent.ok).toBe(false);
    if (!missingConsent.ok) {
      expect(missingConsent.error).toContain("performer consent");
    }

    expect(
      validateVideoEditSubmission({
        mode: "motion",
        referenceVideoB64: "AAAAHGZ0eXBpc29t",
        consentConfirmed: true,
      })
    ).toEqual({ ok: true });
  });

  it("gates composer + menu items, Model Capabilities caption, preset cycling, and 7-crossing Eigna voice animation", () => {
    const textOnly = textOnlyCapabilities();
    const textMenu = composerPlusMenuItems(textOnly, {
      includeNewGroup: true,
      includeImport: true,
    });
    expect(textMenu.attachActions.map((i) => i.id)).toEqual([
      "add_files",
      "import_sessions",
      "new_group",
    ]);
    expect(textMenu.capabilityActions).toEqual([]);
    expect(modelCapabilitiesSummary(textOnly)).toEqual(["Text"]);
    expect(formatModelCapabilitiesCaption(textOnly)).toBe(
      "Model Capabilities · Text"
    );

    const mediaCaps = parseEignaModelCapabilities("wl-31-video-v2", "media", {
      video_generation: true,
      image_generation: true,
      image_input: true,
      video_edit: true,
    });
    const mediaMenu = composerPlusMenuItems(mediaCaps, {
      includeNewGroup: true,
      includeSpawnBot: true,
    });
    expect(mediaMenu.attachActions.map((i) => i.id)).toEqual([
      "add_files",
      "add_ref_image",
      "add_driving_video",
      "new_group",
      "spawn_bot",
    ]);
    expect(mediaMenu.capabilityActions.map((i) => i.id)).toEqual([
      "create_video",
      "motion_transfer",
      "character_swap",
      "create_image",
    ]);
    expect(formatModelCapabilitiesCaption(mediaCaps)).toBe(
      "Model Capabilities · Video · Motion · Swap · Image"
    );

    const duplexCaps = parseEignaModelCapabilities("eigna-voice-duplex", "voice", {
      audio_duplex: true,
      image_input: true,
    });
    const duplexMenu = composerPlusMenuItems(duplexCaps);
    expect(duplexMenu.capabilityActions.map((i) => i.id)).toEqual(["talk_live"]);
    expect(formatModelCapabilitiesCaption(duplexCaps)).toBe(
      "Model Capabilities · Duplex Voice · Vision"
    );

    // Aspect preset cycling wraps through all 4 presets.
    expect(nextVideoAspectSize("480x832")).toBe("832x480");
    expect(nextVideoAspectSize("832x480")).toBe("1280x720");
    expect(nextVideoAspectSize("1280x720")).toBe("720x1280");
    expect(nextVideoAspectSize("720x1280")).toBe("480x832");

    // Official 7-crossing Eigna vesica geometry & animated wave frames.
    expect(EIGNA_MARK_VIEWBOX).toBe("0 0 433.01 651.8");
    expect(EIGNA_MARK_BASE_CROSSINGS).toHaveLength(7);
    const f0 = eignaVoiceWavePaths(0);
    const f4 = eignaVoiceWavePaths(Math.PI);
    expect(f0).toHaveLength(7);
    expect(f4).toHaveLength(7);
    expect(f0).not.toEqual(f4);
    for (const d of [...f0, ...f4]) {
      expect(d.startsWith("M")).toBe(true);
      expect(d.endsWith("Z")).toBe(true);
    }
  });
});
