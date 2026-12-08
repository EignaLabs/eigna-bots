import { describe, expect, it } from "vitest";
import {
  BUILTIN_BOT_VOICES,
  BUILTIN_VOICE_ARIA,
  BUILTIN_VOICE_ATLAS,
  cloneOwnerVoice,
  DEFAULT_DUPLEX_MODEL_ID,
  DEFAULT_EIGNA_GATEWAY_URL,
  fetchBotVoices,
  generateBotAvatar,
  runDuplexVoiceTurn,
  synthesizeBotSpeech,
} from "../src/lib/gatewayApi";
import {
  messageVoiceTargetId,
  VoicePlaybackController,
  voicePreviewTargetId,
  type AudioPlayerAdapter,
  type VoicePlaybackSnapshot,
} from "../src/lib/voicePlayback";

function mockJson(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

describe("Bot Voice APIs, Avatar Generation, and 3-State Cached Voice Playback", () => {
  it("lists built-in and org-cloned voices, clones owner audio, synthesizes speech, runs duplex turns, and generates custom avatars", async () => {
    const calls: Array<{ method: string; url: string; body?: string }> = [];
    const responses: Response[] = [
      mockJson(200, {
        voices: [
          { id: BUILTIN_VOICE_ARIA, name: "Aria", origin: "builtin", language: "Multilingual" },
          { id: BUILTIN_VOICE_ATLAS, name: "Atlas", origin: "builtin", language: "Multilingual" },
          {
            id: "eigna-org-abc123-omar-99ff",
            name: "Omar",
            origin: "cloned",
            language: "English",
          },
        ],
      }),
      mockJson(201, {
        id: "eigna-org-abc123-founder-11aa",
        name: "Founder",
        origin: "cloned",
        language: "English",
      }),
      mockJson(200, {
        audio_b64: "data:audio/wav;base64,UklGRiQAAABXQVZF",
        mime_type: "audio/wav",
        voice_id: BUILTIN_VOICE_ATLAS,
        voice_engine: "kata-voice-duplex-v1",
      }),
      mockJson(200, {
        text: "All builds are green and ready.",
        audio_b64: "UklGRiQAAABXQVZFZm10",
        mime_type: "audio/wav",
        voice_id: "eigna-org-abc123-founder-11aa",
        model: DEFAULT_DUPLEX_MODEL_ID,
      }),
      mockJson(200, {
        image_b64: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUg==",
        mime_type: "image/png",
      }),
    ];

    const mockFetch: typeof fetch = async (input, init) => {
      calls.push({
        method: init?.method ?? "GET",
        url: String(input),
        body: typeof init?.body === "string" ? init.body : undefined,
      });
      return responses.shift()!;
    };

    const auth = { sessionCookie: "__Host-eigna=tok" };
    expect(BUILTIN_BOT_VOICES.map((v) => v.id)).toEqual([
      BUILTIN_VOICE_ARIA,
      BUILTIN_VOICE_ATLAS,
    ]);

    // 1. GET /v1/bots/voices
    const voices = await fetchBotVoices(DEFAULT_EIGNA_GATEWAY_URL, auth, mockFetch);
    expect(voices).toHaveLength(3);
    expect(voices[2]).toMatchObject({
      id: "eigna-org-abc123-omar-99ff",
      name: "Omar",
      origin: "cloned",
    });

    // 2. POST /v1/bots/voices/clone validation + success
    await expect(
      cloneOwnerVoice(
        DEFAULT_EIGNA_GATEWAY_URL,
        auth,
        { name: "Too Short", audioB64: "AAAA" },
        mockFetch
      )
    ).rejects.toThrow(/at least 3 seconds/i);

    const validWavB64 = Buffer.alloc(2048, 0x42).toString("base64");
    const cloned = await cloneOwnerVoice(
      DEFAULT_EIGNA_GATEWAY_URL,
      auth,
      {
        name: "Founder",
        audioB64: `data:audio/wav;base64,${validWavB64}`,
        refText: "Hello from Eigna Bots.",
        language: "English",
      },
      mockFetch
    );
    expect(cloned.id).toBe("eigna-org-abc123-founder-11aa");
    expect(cloned.origin).toBe("cloned");
    expect(JSON.parse(calls[1].body!)).toMatchObject({
      name: "Founder",
      audio_b64: validWavB64,
      ref_text: "Hello from Eigna Bots.",
      language: "English",
    });

    // 3. POST /v1/bots/voice/speech strips data URI prefix cleanly
    const speech = await synthesizeBotSpeech(
      DEFAULT_EIGNA_GATEWAY_URL,
      auth,
      { text: "Hello Atlas", voiceId: BUILTIN_VOICE_ATLAS },
      mockFetch
    );
    expect(speech.audio_b64).toBe("UklGRiQAAABXQVZF");
    expect(speech.voice_id).toBe(BUILTIN_VOICE_ATLAS);

    // 4. POST /v1/bots/voice/duplex returns text + audio
    const duplex = await runDuplexVoiceTurn(
      DEFAULT_EIGNA_GATEWAY_URL,
      auth,
      {
        botName: "Release Bot",
        instructions: "Keep answers short.",
        voiceId: cloned.id,
        messages: [{ role: "user", content: "Status report?" }],
      },
      mockFetch
    );
    expect(duplex.text).toBe("All builds are green and ready.");
    expect(duplex.audio_b64).toBe("UklGRiQAAABXQVZFZm10");
    expect(duplex.model).toBe(DEFAULT_DUPLEX_MODEL_ID);
    expect(JSON.parse(calls[3].body!)).toMatchObject({
      bot_name: "Release Bot",
      voice_id: cloned.id,
      messages: [{ role: "user", content: "Status report?" }],
    });

    // 5. POST /v1/bots/avatar strips data URI prefix and rejects empty prompt
    await expect(
      generateBotAvatar(DEFAULT_EIGNA_GATEWAY_URL, auth, "   ", mockFetch)
    ).rejects.toThrow(/Describe your Bot/i);
    const avatar = await generateBotAvatar(
      DEFAULT_EIGNA_GATEWAY_URL,
      auth,
      "Minimal obsidian bust sculpture with silver rim lighting",
      mockFetch
    );
    expect(avatar.image_b64).toBe("iVBORw0KGgoAAAANSUhEUg==");
    expect(avatar.mime_type).toBe("image/png");
    expect(calls[4].url).toBe("https://api.eigna.ai/v1/bots/avatar");
  });

  it("enforces explicit 3-state playback (idle -> loading -> playing) and caches previews per voiceId", async () => {
    const callbacksRef: { onEnd: (() => void) | null } = { onEnd: null };
    let stopCount = 0;

    const fakePlayer: AudioPlayerAdapter = {
      play(_clip, callbacks) {
        callbacks.onStart();
        callbacksRef.onEnd = callbacks.onEnd;
        return {
          stop: () => {
            stopCount += 1;
          },
        };
      },
    };

    const controller = new VoicePlaybackController(fakePlayer);
    const transitions: VoicePlaybackSnapshot[] = [];
    controller.subscribe((snap) => transitions.push({ ...snap }));

    let fetchCalls = 0;
    let resolveSpeech!: (clip: { audioB64: string; mimeType: string }) => void;

    const fetchSpeech = () => {
      fetchCalls += 1;
      return new Promise<{ audioB64: string; mimeType: string }>((resolve) => {
        resolveSpeech = resolve;
      });
    };

    const targetAria = voicePreviewTargetId(BUILTIN_VOICE_ARIA);
    expect(controller.getPhaseFor(targetAria)).toBe("idle");
    expect(controller.hasCachedPreview(BUILTIN_VOICE_ARIA)).toBe(false);

    // 1. First preview enters explicit "loading" state while synthesis is in flight.
    const firstTap = controller.toggleVoicePreview(BUILTIN_VOICE_ARIA, fetchSpeech);
    expect(controller.getPhaseFor(targetAria)).toBe("loading");
    expect(fetchCalls).toBe(1);

    // 2. Resolving GPU synthesis moves immediately from "loading" -> "playing" and populates cache.
    resolveSpeech({ audioB64: "UklGRiQAAABXQVZF", mimeType: "audio/wav" });
    await firstTap;
    expect(controller.getPhaseFor(targetAria)).toBe("playing");
    expect(controller.hasCachedPreview(BUILTIN_VOICE_ARIA)).toBe(true);
    expect(transitions.map((t) => t.phase)).toEqual(["loading", "playing"]);

    // 3. Audio finishes naturally -> returns to "idle".
    callbacksRef.onEnd?.();
    expect(controller.getPhaseFor(targetAria)).toBe("idle");

    // 4. Second preview of the same voiceId plays immediately from cache with ZERO repeat fetch!
    transitions.length = 0;
    await controller.toggleVoicePreview(BUILTIN_VOICE_ARIA, fetchSpeech);
    expect(fetchCalls).toBe(1);
    expect(controller.getPhaseFor(targetAria)).toBe("playing");
    expect(transitions.map((t) => t.phase)).toEqual(["playing"]);

    // 5. Tapping the active playing preview again stops immediately.
    await controller.toggleVoicePreview(BUILTIN_VOICE_ARIA, fetchSpeech);
    expect(stopCount).toBeGreaterThanOrEqual(1);
    expect(controller.getPhaseFor(targetAria)).toBe("idle");

    // 6. Per-message speech also obeys 3-state loading -> playing and caches by (voiceId, messageId).
    const msgTarget = messageVoiceTargetId("msg-42");
    let msgFetches = 0;
    const msgPromise = controller.toggleMessageSpeech(
      "msg-42",
      BUILTIN_VOICE_ATLAS,
      async () => {
        msgFetches += 1;
        return { audioB64: "UklGRiQAAABXQVZF", mimeType: "audio/wav" };
      }
    );
    expect(controller.getPhaseFor(msgTarget)).toBe("loading");
    await msgPromise;
    expect(controller.getPhaseFor(msgTarget)).toBe("playing");
    controller.stop();

    await controller.toggleMessageSpeech(
      "msg-42",
      BUILTIN_VOICE_ATLAS,
      async () => {
        msgFetches += 1;
        return { audioB64: "UklGRiQAAABXQVZF", mimeType: "audio/wav" };
      }
    );
    expect(msgFetches).toBe(1);
    expect(controller.getPhaseFor(msgTarget)).toBe("playing");

    // 7. clearCaches() stops active audio and purges cached previews (used on org switch/sign-out).
    controller.clearCaches();
    expect(controller.getPhaseFor(msgTarget)).toBe("idle");
    expect(controller.hasCachedPreview(BUILTIN_VOICE_ARIA)).toBe(false);
  });
});
