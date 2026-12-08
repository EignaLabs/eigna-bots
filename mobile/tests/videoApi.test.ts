import { describe, expect, it } from "vitest";
import {
  eignaImagesUrl,
  eignaVideoPollUrl,
  eignaVideosUrl,
  generateEignaImage,
  generateEignaVideo,
  isSupportedReferenceVideoExtension,
  MAX_REFERENCE_VIDEO_BYTES,
  stripBase64DataUriPrefix,
  validateMp4Header,
  validatePngHeader,
  validateReferenceVideoBytes,
} from "../src/videoApi";
import type { FetchLike } from "../src/lib/gatewayApi";

const VALID_MP4_B64 = Buffer.from([
  0x00, 0x00, 0x00, 0x1c, 0x66, 0x74, 0x79, 0x70, 0x69, 0x73, 0x6f, 0x6d,
]).toString("base64");

const VALID_PNG_B64 = Buffer.from([
  0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d,
]).toString("base64");

function mockResponse(status: number, body: unknown): Response {
  return new Response(typeof body === "string" ? body : JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

describe("Eigna video and image generation API client (recorded mocks)", () => {
  it("builds canonical endpoints and validates MP4/PNG headers", () => {
    expect(eignaVideosUrl("https://api.eigna.ai/")).toBe(
      "https://api.eigna.ai/v1/videos"
    );
    expect(eignaVideoPollUrl("https://api.eigna.ai", "vid_12", "roman-video")).toBe(
      "https://api.eigna.ai/v1/videos/vid_12?model=roman-video"
    );
    expect(eignaImagesUrl("https://api.eigna.ai")).toBe(
      "https://api.eigna.ai/v1/images/generations"
    );
    expect(validateMp4Header(Buffer.from(VALID_MP4_B64, "base64"))).toBe(true);
    expect(validateMp4Header(Buffer.from("not-mp4"))).toBe(false);
    expect(validatePngHeader(Buffer.from(VALID_PNG_B64, "base64"))).toBe(true);
    expect(validatePngHeader(Buffer.from("not-png"))).toBe(false);
  });

  it("handles sync 200 OK video generation with reference_image_b64", async () => {
    const seen: Array<{ url: string; method: string; body?: string; headers: Record<string, string> }> = [];
    const fetchMock: FetchLike = async (input, init) => {
      seen.push({
        url: String(input),
        method: init?.method ?? "GET",
        body: typeof init?.body === "string" ? init.body : undefined,
        headers: (init?.headers ?? {}) as Record<string, string>,
      });
      return mockResponse(200, {
        id: "vid_sync_1",
        object: "video",
        status: "completed",
        seconds: 3,
        size: "480x832",
        b64_json: VALID_MP4_B64,
      });
    };

    const asset = await generateEignaVideo(
      {
        gatewayUrl: "https://api.eigna.ai",
        modelId: "roman-video-v1",
        prompt: "Sunset reflections on alpine water",
        size: "480x832",
        seconds: 3,
        referenceImageB64: VALID_PNG_B64,
        sessionCookie: "__Host-eigna=tok",
      },
      fetchMock
    );

    expect(asset.kind).toBe("video");
    expect(asset.id).toBe("vid_sync_1");
    expect(asset.size).toBe("480x832");
    expect(asset.seconds).toBe(3);
    expect(asset.mimeType).toBe("video/mp4");
    expect(seen).toHaveLength(1);
    expect(seen[0].url).toBe("https://api.eigna.ai/v1/videos");
    expect(seen[0].headers["X-Eigna-Protocol"]).toBe("eigna/1");
    expect(seen[0].headers.Origin).toBe("https://app.eigna.ai");
    const sent = JSON.parse(seen[0].body ?? "{}") as Record<string, unknown>;
    expect(sent.reference_image_b64).toBe(VALID_PNG_B64);
    expect(sent.response_format).toBe("b64_json");
  });

  it("polls async 202 Accepted video generation with live progress and handles failures", async () => {
    const queue = [
      mockResponse(202, { id: "vid_async_7", status: "queued", progress: 15 }),
      mockResponse(200, { id: "vid_async_7", status: "in_progress", progress: 65 }),
      mockResponse(200, {
        id: "vid_async_7",
        object: "video",
        status: "completed",
        seconds: 5,
        size: "1280x720",
        b64_json: VALID_MP4_B64,
      }),
    ];
    const urls: string[] = [];
    const fetchMock: FetchLike = async (input) => {
      urls.push(String(input));
      return queue.shift()!;
    };

    const progressLines: string[] = [];
    const asset = await generateEignaVideo(
      {
        gatewayUrl: "https://api.eigna.ai",
        modelId: "media",
        prompt: "Slow pan over studio desk",
        size: "1280x720",
        seconds: 5,
        apiKey: "eigna_test_key",
        pollIntervalMs: 0,
        maxPolls: 5,
        onProgress: (line) => progressLines.push(line),
      },
      fetchMock
    );

    expect(asset.id).toBe("vid_async_7");
    expect(asset.seconds).toBe(5);
    expect(urls).toEqual([
      "https://api.eigna.ai/v1/videos",
      "https://api.eigna.ai/v1/videos/vid_async_7?model=media",
      "https://api.eigna.ai/v1/videos/vid_async_7?model=media",
    ]);
    expect(progressLines).toContain("Generating video... 15%");
    expect(progressLines).toContain("Generating video... 65%");

    // Failed poll returns clean error.
    const failQueue = [
      mockResponse(202, { id: "vid_fail_2", status: "queued" }),
      mockResponse(200, {
        id: "vid_fail_2",
        status: "failed",
        error: { message: "Render job failed." },
      }),
    ];
    await expect(
      generateEignaVideo(
        {
          gatewayUrl: "https://api.eigna.ai",
          modelId: "media",
          prompt: "Test failure",
          size: "832x480",
          seconds: 3,
          apiKey: "eigna_test_key",
          pollIntervalMs: 0,
        },
        async () => failQueue.shift()!
      )
    ).rejects.toThrow("Render job failed.");
  });

  it("generates image via /v1/images/generations and rejects corrupt PNG payloads", async () => {
    const asset = await generateEignaImage(
      {
        gatewayUrl: "https://api.eigna.ai",
        modelId: "media",
        prompt: "Minimalist studio icon",
        sessionCookie: "__Host-eigna=tok",
      },
      async () =>
        mockResponse(200, {
          created: 1733443200,
          data: [{ b64_json: VALID_PNG_B64 }],
        })
    );
    expect(asset.kind).toBe("image");
    expect(asset.size).toBe("1024x1024");
    expect(asset.mimeType).toBe("image/png");

    const badB64 = Buffer.from("NOT_PNG").toString("base64");
    await expect(
      generateEignaImage(
        {
          gatewayUrl: "https://api.eigna.ai",
          modelId: "media",
          prompt: "Corrupt image",
          sessionCookie: "__Host-eigna=tok",
        },
        async () => mockResponse(200, { created: 1, data: [{ b64_json: badB64 }] })
      )
    ).rejects.toThrow("PNG");
  });

  it("validates MP4/MOV/WebM reference video magic bytes and 28 MiB limit", () => {
    expect(isSupportedReferenceVideoExtension("clip.mp4")).toBe(true);
    expect(isSupportedReferenceVideoExtension("TAKE.MOV")).toBe(true);
    expect(isSupportedReferenceVideoExtension("motion.webm")).toBe(true);
    expect(isSupportedReferenceVideoExtension("notes.txt")).toBe(false);

    expect(validateReferenceVideoBytes(Buffer.from(VALID_MP4_B64, "base64"))).toEqual({
      ok: true,
    });
    expect(
      validateReferenceVideoBytes(
        new Uint8Array([0x1a, 0x45, 0xdf, 0xa3, 0x9f, 0x42, 0x86, 0x81])
      )
    ).toEqual({ ok: true });
    expect(
      validateReferenceVideoBytes(
        new Uint8Array([0x00, 0x00, 0x00, 0x08, 0x77, 0x69, 0x64, 0x65])
      )
    ).toEqual({ ok: true });

    const textErr = validateReferenceVideoBytes(Buffer.from("plain text not video"));
    expect(textErr.ok).toBe(false);

    const oversized = new Uint8Array(MAX_REFERENCE_VIDEO_BYTES + 1);
    oversized[4] = 0x66;
    oversized[5] = 0x74;
    oversized[6] = 0x79;
    oversized[7] = 0x70;
    const sizeErr = validateReferenceVideoBytes(oversized);
    expect(sizeErr.ok).toBe(false);
    if (!sizeErr.ok) {
      expect(sizeErr.error).toContain("28 MiB");
    }
  });

  it("fails closed without video or consent and serializes Motion (animate) and Swap (replace) requests", async () => {
    let fetchCalls = 0;
    const neverFetch: FetchLike = async () => {
      fetchCalls += 1;
      throw new Error("should not call fetch");
    };

    // Missing reference video sends zero requests.
    await expect(
      generateEignaVideo(
        {
          gatewayUrl: "https://api.eigna.ai",
          modelId: "roman-studio-v2",
          prompt: "",
          size: "1280x720",
          seconds: 5,
          mode: "animate",
          consentConfirmed: true,
          keepAudio: true,
          apiKey: "eigna_test_key",
        },
        neverFetch
      )
    ).rejects.toThrow("driving reference video");
    expect(fetchCalls).toBe(0);

    // Missing consent sends zero requests.
    await expect(
      generateEignaVideo(
        {
          gatewayUrl: "https://api.eigna.ai",
          modelId: "roman-studio-v2",
          prompt: "",
          size: "1280x720",
          seconds: 5,
          mode: "replace",
          referenceVideoB64: VALID_MP4_B64,
          consentConfirmed: false,
          keepAudio: true,
          apiKey: "eigna_test_key",
        },
        neverFetch
      )
    ).rejects.toThrow("performer consent");
    expect(fetchCalls).toBe(0);

    // Motion (`animate`) succeeds with empty prompt and reports motion progress.
    const motionSent: Array<Record<string, unknown>> = [];
    const motionQueue = [
      mockResponse(202, { id: "vid_motion_3", status: "queued" }),
      mockResponse(200, { id: "vid_motion_3", status: "in_progress", progress: 45 }),
      mockResponse(200, {
        id: "vid_motion_3",
        object: "video",
        status: "completed",
        seconds: 5,
        size: "1280x720",
        b64_json: VALID_MP4_B64,
      }),
    ];
    const progressLines: string[] = [];
    const motionAsset = await generateEignaVideo(
      {
        gatewayUrl: "https://api.eigna.ai",
        modelId: "roman-studio-v2",
        prompt: "",
        size: "1280x720",
        seconds: 5,
        mode: "animate",
        referenceVideoB64: VALID_MP4_B64,
        consentConfirmed: true,
        keepAudio: true,
        apiKey: "eigna_test_key",
        pollIntervalMs: 0,
        maxPolls: 5,
        onProgress: (line) => progressLines.push(line),
      },
      async (_url, init) => {
        if (init?.method === "POST" && typeof init.body === "string") {
          motionSent.push(JSON.parse(init.body) as Record<string, unknown>);
        }
        return motionQueue.shift()!;
      }
    );

    expect(motionAsset.id).toBe("vid_motion_3");
    expect(progressLines).toContain("Generating motion video (45%)...");
    expect(motionSent).toHaveLength(1);
    expect(motionSent[0].mode).toBe("animate");
    expect(motionSent[0].prompt).toBe("");
    expect(motionSent[0].reference_video_b64).toBe(VALID_MP4_B64);
    expect(motionSent[0].consent_confirmed).toBe(true);
    expect(motionSent[0].keep_audio).toBe(true);

    // Swap (`replace`) serializes optional character photo and `keep_audio: false`.
    let swapBody: Record<string, unknown> = {};
    await generateEignaVideo(
      {
        gatewayUrl: "https://api.eigna.ai",
        modelId: "roman-studio-v2",
        prompt: "Roman in studio daylight",
        size: "720x1280",
        seconds: 5,
        mode: "replace",
        referenceImageB64: VALID_PNG_B64,
        referenceVideoB64: VALID_MP4_B64,
        consentConfirmed: true,
        keepAudio: false,
        apiKey: "eigna_test_key",
      },
      async (_url, init) => {
        if (typeof init?.body === "string") {
          swapBody = JSON.parse(init.body) as Record<string, unknown>;
        }
        return mockResponse(200, {
          id: "vid_swap_4",
          object: "video",
          status: "completed",
          seconds: 5,
          size: "720x1280",
          b64_json: VALID_MP4_B64,
        });
      }
    );
    expect(swapBody.mode).toBe("replace");
    expect(swapBody.reference_image_b64).toBe(VALID_PNG_B64);
    expect(swapBody.reference_video_b64).toBe(VALID_MP4_B64);
    expect(swapBody.consent_confirmed).toBe(true);
    expect(swapBody.keep_audio).toBe(false);
  });

  it("strips data URI prefixes and auto-forwards reference_image_b64 in Video and Image prompts", async () => {
    expect(stripBase64DataUriPrefix(`data:image/png;base64,${VALID_PNG_B64}`)).toBe(
      VALID_PNG_B64
    );
    expect(stripBase64DataUriPrefix(`  ${VALID_PNG_B64}  `)).toBe(VALID_PNG_B64);

    let videoBody: Record<string, unknown> = {};
    await generateEignaVideo(
      {
        gatewayUrl: "https://api.eigna.ai",
        modelId: "roman-video-v1",
        prompt: "Roman eating arepas with Swiss and Venezuelan flags",
        size: "480x832",
        seconds: 3,
        referenceImageB64: `data:image/png;base64,${VALID_PNG_B64}`,
        apiKey: "eigna_test_key",
      },
      async (_url, init) => {
        if (typeof init?.body === "string") {
          videoBody = JSON.parse(init.body) as Record<string, unknown>;
        }
        return mockResponse(200, {
          id: "vid_ref_5",
          status: "completed",
          size: "480x832",
          seconds: 3,
          b64_json: VALID_MP4_B64,
        });
      }
    );
    expect(videoBody.reference_image_b64).toBe(VALID_PNG_B64);

    let imageBody: Record<string, unknown> = {};
    await generateEignaImage(
      {
        gatewayUrl: "https://api.eigna.ai",
        modelId: "media",
        prompt: "Editorial portrait of Roman",
        size: "1024x1024",
        referenceImageB64: `data:image/png;base64,${VALID_PNG_B64}`,
        apiKey: "eigna_test_key",
      },
      async (_url, init) => {
        if (typeof init?.body === "string") {
          imageBody = JSON.parse(init.body) as Record<string, unknown>;
        }
        return mockResponse(200, {
          created: 123,
          data: [{ b64_json: VALID_PNG_B64 }],
        });
      }
    );
    expect(imageBody.reference_image_b64).toBe(VALID_PNG_B64);
  });
});
