/**
 * Real Eigna Gateway media generation client (`POST /v1/videos`, `GET /v1/videos/{id}` polling,
 * and `POST /v1/images/generations`) with MP4 `ftyp` and PNG signature verification.
 */

import {
  EIGNA_PROTOCOL_HEADER,
  EIGNA_PROTOCOL_VERSION,
  EIGNA_URI_HEADER,
} from "./lib/eignaProtocol";
import {
  EIGNA_ORIGIN_HEADER,
  FetchLike,
  normalizeGatewayUrl,
} from "./lib/gatewayApi";

export interface GeneratedMediaAsset {
  kind: "video" | "image";
  id: string;
  size: string;
  seconds?: number;
  prompt: string;
  modelId: string;
  b64Json: string;
  byteLength: number;
  mimeType: "video/mp4" | "image/png";
}

export interface GenerateEignaVideoOptions {
  gatewayUrl: string;
  modelId: string;
  prompt: string;
  size: string;
  seconds: number;
  referenceImageB64?: string;
  sessionCookie?: string | null;
  apiKey?: string | null;
  eignaUri?: string | null;
  pollIntervalMs?: number;
  maxPolls?: number;
  onProgress?: (statusLine: string) => void;
  signal?: AbortSignal;
}

export interface GenerateEignaImageOptions {
  gatewayUrl: string;
  modelId: string;
  prompt: string;
  size?: string;
  sessionCookie?: string | null;
  apiKey?: string | null;
  eignaUri?: string | null;
  signal?: AbortSignal;
}

export function eignaVideosUrl(gatewayUrl: string): string {
  const base = normalizeGatewayUrl(gatewayUrl);
  return base.endsWith("/v1") ? `${base}/videos` : `${base}/v1/videos`;
}

export function eignaVideoPollUrl(
  gatewayUrl: string,
  jobId: string,
  modelId: string
): string {
  const base = eignaVideosUrl(gatewayUrl);
  return `${base}/${encodeURIComponent(jobId.trim())}?model=${encodeURIComponent(modelId.trim())}`;
}

export function eignaImagesUrl(gatewayUrl: string): string {
  const base = normalizeGatewayUrl(gatewayUrl);
  return base.endsWith("/v1")
    ? `${base}/images/generations`
    : `${base}/v1/images/generations`;
}

export function decodeBase64Bytes(b64: string): Uint8Array {
  const clean = b64.trim();
  if (typeof globalThis.atob === "function") {
    const binary = globalThis.atob(clean);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) {
      bytes[i] = binary.charCodeAt(i);
    }
    return bytes;
  }
  return new Uint8Array(Buffer.from(clean, "base64"));
}

export function validateMp4Header(bytes: Uint8Array): boolean {
  return (
    bytes.length >= 8 &&
    bytes[4] === 0x66 && // f
    bytes[5] === 0x74 && // t
    bytes[6] === 0x79 && // y
    bytes[7] === 0x70 // p
  );
}

const PNG_SIG = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a] as const;

export function validatePngHeader(bytes: Uint8Array): boolean {
  if (bytes.length < PNG_SIG.length) return false;
  for (let i = 0; i < PNG_SIG.length; i += 1) {
    if (bytes[i] !== PNG_SIG[i]) return false;
  }
  return true;
}

function buildMediaHeaders(options: {
  method: "POST" | "GET";
  apiKey?: string | null;
  sessionCookie?: string | null;
  eignaUri?: string | null;
}): Record<string, string> {
  const headers: Record<string, string> = {
    Accept: "application/json",
    Origin: EIGNA_ORIGIN_HEADER,
    [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
  };
  if (options.method === "POST") {
    headers["Content-Type"] = "application/json";
  }
  if (options.eignaUri?.trim()) {
    headers[EIGNA_URI_HEADER] = options.eignaUri.trim();
  }
  const key = options.apiKey?.trim();
  const cookie = options.sessionCookie?.trim();
  if (key) {
    headers.Authorization = `Bearer ${key}`;
  } else if (cookie) {
    headers.Cookie = cookie;
  } else {
    throw new Error("Sign in with Eigna to generate media with your Eigna models.");
  }
  return headers;
}

function extractMediaError(body: string, status: number): string {
  if (status === 503) {
    const lower = body.toLowerCase();
    if (lower.includes("warm") || lower.includes("asleep") || lower.includes("not_ready")) {
      return "Media model is warming up. Please retry in a moment.";
    }
  }
  try {
    const parsed = JSON.parse(body) as {
      error?: string | { message?: string; code?: string };
      message?: string;
    };
    const msg =
      typeof parsed.error === "string"
        ? parsed.error
        : parsed.error?.message ?? parsed.error?.code ?? parsed.message;
    if (typeof msg === "string" && msg.trim().length > 0) {
      return msg.trim();
    }
  } catch {
    // Fall back to HTTP status error.
  }
  return `Media generation failed (HTTP ${status}).`;
}

function formatProgressStatus(status: string, progress?: unknown): string {
  if (typeof progress === "number" && Number.isFinite(progress)) {
    const clamped = Math.max(0, Math.min(100, Math.round(progress)));
    return `Generating video... ${clamped}%`;
  }
  if (status === "queued") return "Generating video... queued";
  return "Generating video...";
}

function delayMs(ms: number): Promise<void> {
  if (ms <= 0) return Promise.resolve();
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export async function generateEignaVideo(
  options: GenerateEignaVideoOptions,
  fetchImpl: FetchLike = fetch
): Promise<GeneratedMediaAsset> {
  const prompt = options.prompt.trim();
  if (!prompt) {
    throw new Error("Enter a prompt describing the video to generate.");
  }
  const headers = buildMediaHeaders({
    method: "POST",
    apiKey: options.apiKey,
    sessionCookie: options.sessionCookie,
    eignaUri: options.eignaUri,
  });

  const payload: Record<string, unknown> = {
    model: options.modelId,
    prompt,
    size: options.size,
    seconds: options.seconds,
    response_format: "b64_json",
  };
  if (options.referenceImageB64?.trim()) {
    payload.reference_image_b64 = options.referenceImageB64.trim();
  }

  options.onProgress?.("Generating video...");
  const resp = await fetchImpl(eignaVideosUrl(options.gatewayUrl), {
    method: "POST",
    headers,
    body: JSON.stringify(payload),
    signal: options.signal,
  });
  const body = await resp.text();
  if (resp.status !== 200 && resp.status !== 202) {
    throw new Error(extractMediaError(body, resp.status));
  }

  const parsed = JSON.parse(body) as Record<string, unknown>;
  const status = String(
    parsed.status ?? (resp.status === 202 ? "queued" : "completed")
  )
    .trim()
    .toLowerCase();

  if (status === "failed" || status === "error" || status === "cancelled") {
    throw new Error(extractMediaError(body, resp.status));
  }

  const finalizeVideo = (obj: Record<string, unknown>, fallbackId: string): GeneratedMediaAsset => {
    const b64 = typeof obj.b64_json === "string" ? obj.b64_json.trim() : "";
    if (!b64) {
      throw new Error("Completed video response missed b64_json.");
    }
    const bytes = decodeBase64Bytes(b64);
    if (!validateMp4Header(bytes)) {
      throw new Error("Invalid MP4 payload: missing ftyp header.");
    }
    const id = String(obj.id ?? fallbackId).trim() || fallbackId;
    const size = typeof obj.size === "string" && obj.size.trim() ? obj.size.trim() : options.size;
    const seconds =
      typeof obj.seconds === "number" && Number.isFinite(obj.seconds)
        ? obj.seconds
        : options.seconds;
    return {
      kind: "video",
      id,
      size,
      seconds,
      prompt,
      modelId: options.modelId,
      b64Json: b64,
      byteLength: bytes.byteLength,
      mimeType: "video/mp4",
    };
  };

  if (resp.status === 200 && status === "completed") {
    return finalizeVideo(parsed, "video");
  }

  const jobId = String(parsed.id ?? "").trim();
  if (!jobId) {
    throw new Error("Async video response missed job id.");
  }
  options.onProgress?.(formatProgressStatus(status, parsed.progress));

  const pollUrl = eignaVideoPollUrl(options.gatewayUrl, jobId, options.modelId);
  const pollIntervalMs = options.pollIntervalMs ?? 2000;
  const maxPolls = options.maxPolls ?? 300;
  const pollHeaders = buildMediaHeaders({
    method: "GET",
    apiKey: options.apiKey,
    sessionCookie: options.sessionCookie,
    eignaUri: options.eignaUri,
  });

  for (let i = 0; i < maxPolls; i += 1) {
    if (options.signal?.aborted) {
      throw new Error("Video generation cancelled.");
    }
    await delayMs(pollIntervalMs);
    const pollResp = await fetchImpl(pollUrl, {
      method: "GET",
      headers: pollHeaders,
      signal: options.signal,
    });
    const pollBody = await pollResp.text();
    if (pollResp.status !== 200 && pollResp.status !== 202) {
      throw new Error(extractMediaError(pollBody, pollResp.status));
    }
    const pollObj = JSON.parse(pollBody) as Record<string, unknown>;
    const pollStatus = String(pollObj.status ?? "in_progress")
      .trim()
      .toLowerCase();

    if (pollStatus === "completed" || pollStatus === "succeeded") {
      return finalizeVideo(pollObj, jobId);
    }
    if (pollStatus === "failed" || pollStatus === "error" || pollStatus === "cancelled") {
      throw new Error(extractMediaError(pollBody, pollResp.status));
    }
    options.onProgress?.(formatProgressStatus(pollStatus, pollObj.progress));
  }

  throw new Error("Video generation timed out after 10 minutes.");
}

export async function generateEignaImage(
  options: GenerateEignaImageOptions,
  fetchImpl: FetchLike = fetch
): Promise<GeneratedMediaAsset> {
  const prompt = options.prompt.trim();
  if (!prompt) {
    throw new Error("Enter a prompt describing the image to generate.");
  }
  const size = options.size?.trim() || "1024x1024";
  const headers = buildMediaHeaders({
    method: "POST",
    apiKey: options.apiKey,
    sessionCookie: options.sessionCookie,
    eignaUri: options.eignaUri,
  });

  const resp = await fetchImpl(eignaImagesUrl(options.gatewayUrl), {
    method: "POST",
    headers,
    body: JSON.stringify({
      model: options.modelId,
      prompt,
      n: 1,
      size,
      response_format: "b64_json",
    }),
    signal: options.signal,
  });
  const body = await resp.text();
  if (resp.status !== 200) {
    throw new Error(extractMediaError(body, resp.status));
  }
  const parsed = JSON.parse(body) as {
    created?: number;
    data?: Array<{ b64_json?: string }>;
    b64_json?: string;
  };
  const b64 = (parsed.data?.[0]?.b64_json ?? parsed.b64_json ?? "").trim();
  if (!b64) {
    throw new Error("Image response missed data[0].b64_json.");
  }
  const bytes = decodeBase64Bytes(b64);
  if (!validatePngHeader(bytes)) {
    throw new Error("Invalid PNG payload: missing PNG signature.");
  }
  return {
    kind: "image",
    id: `image-${parsed.created ?? Date.now()}`,
    size,
    prompt,
    modelId: options.modelId,
    b64Json: b64,
    byteLength: bytes.byteLength,
    mimeType: "image/png",
  };
}
