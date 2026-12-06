import { describe, expect, it } from "vitest";
import {
  eignaImagesUrl,
  eignaVideoPollUrl,
  eignaVideosUrl,
  generateEignaImage,
  generateEignaVideo,
  validateMp4Header,
  validatePngHeader,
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
    expect(eignaVideoPollUrl("https://api.eigna.ai", "vid_12", "studio-video")).toBe(
      "https://api.eigna.ai/v1/videos/vid_12?model=studio-video"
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
        modelId: "studio-video-v1",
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
});
