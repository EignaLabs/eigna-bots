/**
 * OpenBot / OpenClaw 1-step external provider catalog and automatic model discovery.
 * Keeps external provider metadata cleanly isolated from Eigna-model UI screens.
 */

export type ProviderId =
  | "eigna"
  | "openai"
  | "anthropic"
  | "google-gemini"
  | "openrouter"
  | "ollama"
  | "lmstudio"
  | "openai-compatible";

export type ProviderIconVariant =
  | "eigna"
  | "burst"
  | "bars"
  | "star"
  | "routes"
  | "local"
  | "studio"
  | "mcp"
  | "relay"
  | "custom";

export interface ProviderSpec {
  id: ProviderId;
  label: string;
  shortLabel: string;
  iconVariant: ProviderIconVariant;
  needsBaseUrl: boolean;
  requiresApiKey: boolean;
  defaultEndpoint: string;
  baseUrlPlaceholder: string;
  apiKeyPlaceholder: string;
  fallbackModels: readonly string[];
}

export const CONNECT_PROVIDERS: readonly ProviderSpec[] = [
  {
    id: "eigna",
    label: "Eigna",
    shortLabel: "Eigna",
    iconVariant: "eigna",
    needsBaseUrl: false,
    requiresApiKey: true,
    defaultEndpoint: "https://api.eigna.ai/v1",
    baseUrlPlaceholder: "https://api.eigna.ai/v1",
    apiKeyPlaceholder: "Paste Eigna API key",
    fallbackModels: ["eigna-base"],
  },
  {
    id: "openai",
    label: "OpenAI",
    shortLabel: "OpenAI",
    iconVariant: "burst",
    needsBaseUrl: false,
    requiresApiKey: true,
    defaultEndpoint: "https://api.openai.com/v1",
    baseUrlPlaceholder: "https://api.openai.com/v1",
    apiKeyPlaceholder: "Paste API key",
    fallbackModels: ["gpt-4.1", "gpt-4.1-mini", "gpt-4o", "o4-mini"],
  },
  {
    id: "anthropic",
    label: "Anthropic",
    shortLabel: "Anthropic",
    iconVariant: "bars",
    needsBaseUrl: false,
    requiresApiKey: true,
    defaultEndpoint: "https://api.anthropic.com/v1",
    baseUrlPlaceholder: "https://api.anthropic.com/v1",
    apiKeyPlaceholder: "Paste API key",
    fallbackModels: [
      "claude-sonnet-4-20250514",
      "claude-3-7-sonnet-latest",
      "claude-3-5-haiku-latest",
    ],
  },
  {
    id: "google-gemini",
    label: "Google Gemini",
    shortLabel: "Google Gemini",
    iconVariant: "star",
    needsBaseUrl: false,
    requiresApiKey: true,
    defaultEndpoint: "https://generativelanguage.googleapis.com/v1beta",
    baseUrlPlaceholder: "https://generativelanguage.googleapis.com/v1beta",
    apiKeyPlaceholder: "Paste API key",
    fallbackModels: ["gemini-2.5-pro", "gemini-2.5-flash", "gemini-2.0-flash"],
  },
  {
    id: "openrouter",
    label: "OpenRouter",
    shortLabel: "OpenRouter",
    iconVariant: "routes",
    needsBaseUrl: false,
    requiresApiKey: true,
    defaultEndpoint: "https://openrouter.ai/api/v1",
    baseUrlPlaceholder: "https://openrouter.ai/api/v1",
    apiKeyPlaceholder: "Paste API key",
    fallbackModels: [
      "anthropic/claude-sonnet-4",
      "openai/gpt-4.1",
      "google/gemini-2.5-pro",
      "openai/o4-mini",
    ],
  },
  {
    id: "ollama",
    label: "Ollama",
    shortLabel: "Ollama",
    iconVariant: "local",
    needsBaseUrl: true,
    requiresApiKey: false,
    defaultEndpoint: "http://127.0.0.1:11434/v1",
    baseUrlPlaceholder: "http://127.0.0.1:11434/v1",
    apiKeyPlaceholder: "API key (optional)",
    fallbackModels: ["llama3.2", "qwen2.5-coder", "deepseek-r1"],
  },
  {
    id: "lmstudio",
    label: "LM Studio",
    shortLabel: "LM Studio",
    iconVariant: "studio",
    needsBaseUrl: true,
    requiresApiKey: false,
    defaultEndpoint: "http://127.0.0.1:1234/v1",
    baseUrlPlaceholder: "http://127.0.0.1:1234/v1",
    apiKeyPlaceholder: "API key (optional)",
    fallbackModels: ["local-model"],
  },
  {
    id: "openai-compatible",
    label: "Custom OpenAI-compatible",
    shortLabel: "Custom",
    iconVariant: "custom",
    needsBaseUrl: true,
    requiresApiKey: false,
    defaultEndpoint: "",
    baseUrlPlaceholder: "https://api.example.com/v1",
    apiKeyPlaceholder: "API key (optional)",
    fallbackModels: ["default"],
  },
];

export function getProviderSpec(id: ProviderId): ProviderSpec {
  return CONNECT_PROVIDERS.find((p) => p.id === id) ?? CONNECT_PROVIDERS[1];
}

export function providerModelsUrl(
  providerId: ProviderId,
  baseUrl?: string
): string {
  const spec = getProviderSpec(providerId);
  const raw = (baseUrl?.trim() || spec.defaultEndpoint || "https://api.openai.com/v1").replace(
    /\/+$/,
    ""
  );
  if (raw.endsWith("/models")) return raw;
  if (providerId === "google-gemini") {
    return raw.endsWith("/v1beta") || raw.endsWith("/v1")
      ? `${raw}/models`
      : `${raw}/v1beta/models`;
  }
  if (providerId === "anthropic") {
    return raw.endsWith("/v1") ? `${raw}/models` : `${raw}/v1/models`;
  }
  return raw.endsWith("/v1") || raw.endsWith("/api/v1")
    ? `${raw}/models`
    : `${raw}/v1/models`;
}

function isOpenAiNonChatModel(id: string): boolean {
  const lower = id.toLowerCase();
  return (
    lower.startsWith("text-embedding") ||
    lower.startsWith("embedding") ||
    lower.startsWith("whisper") ||
    lower.startsWith("tts-") ||
    lower.startsWith("dall-e") ||
    lower.startsWith("gpt-image") ||
    lower.startsWith("omni-moderation") ||
    lower.startsWith("text-moderation") ||
    lower.startsWith("babbage") ||
    lower.startsWith("davinci") ||
    lower.startsWith("sora") ||
    lower.includes("realtime") ||
    lower.includes("transcribe") ||
    lower.includes("audio-preview")
  );
}

export function parseProviderModelsResponse(
  providerId: ProviderId,
  payload: unknown
): string[] {
  if (!payload || typeof payload !== "object") return [];
  const obj = payload as Record<string, unknown>;
  const seen = new Set<string>();
  const out: string[] = [];
  const push = (raw: unknown) => {
    if (typeof raw !== "string") return;
    const clean = raw.trim();
    if (!clean || seen.has(clean)) return;
    seen.add(clean);
    out.push(clean);
  };

  if (providerId === "google-gemini") {
    const models = Array.isArray(obj.models) ? obj.models : [];
    for (const item of models) {
      if (!item || typeof item !== "object") continue;
      const rec = item as Record<string, unknown>;
      const methods = Array.isArray(rec.supportedGenerationMethods)
        ? rec.supportedGenerationMethods
        : null;
      if (methods && !methods.includes("generateContent")) continue;
      const name = typeof rec.name === "string" ? rec.name.trim() : "";
      const stripped = name.startsWith("models/") ? name.slice(7) : name;
      if (
        stripped &&
        !stripped.toLowerCase().includes("embedding") &&
        !stripped.toLowerCase().includes("aqa")
      ) {
        push(stripped);
      }
    }
  } else if (Array.isArray(obj.data)) {
    for (const item of obj.data) {
      if (item && typeof item === "object") {
        const rec = item as Record<string, unknown>;
        push(rec.id ?? rec.name);
      }
    }
  } else if (Array.isArray(obj.models)) {
    for (const item of obj.models) {
      if (item && typeof item === "object") {
        const rec = item as Record<string, unknown>;
        push(rec.name ?? rec.model ?? rec.id);
      }
    }
  }

  let filtered = out;
  if (providerId === "openai") {
    const chatOnly = out.filter((id) => !isOpenAiNonChatModel(id));
    if (chatOnly.length > 0) filtered = chatOnly;
  }
  return filtered.slice(0, 80);
}

export interface DiscoverProviderModelsResult {
  models: string[];
  fromLiveEndpoint: boolean;
  detail: string;
}

export async function discoverProviderModels(
  providerId: ProviderId,
  options: {
    apiKey?: string;
    baseUrl?: string;
    fetchImpl?: typeof fetch;
  } = {}
): Promise<DiscoverProviderModelsResult> {
  const spec = getProviderSpec(providerId);
  const fetcher = options.fetchImpl ?? fetch;
  const url = providerModelsUrl(providerId, options.baseUrl);
  const key = options.apiKey?.trim() ?? "";

  const headers: Record<string, string> = { Accept: "application/json" };
  if (providerId === "anthropic") {
    headers["anthropic-version"] = "2023-06-01";
    if (key) headers["x-api-key"] = key;
  } else if (providerId === "google-gemini") {
    if (key) headers["x-goog-api-key"] = key;
  } else if (key) {
    headers.Authorization = `Bearer ${key}`;
  }

  const fallback = (reason: string): DiscoverProviderModelsResult => ({
    models: [...spec.fallbackModels],
    fromLiveEndpoint: false,
    detail: `${reason} (using ${spec.fallbackModels.length} default models)`,
  });

  try {
    const resp = await fetcher(url, { method: "GET", headers });
    if (!resp.ok) {
      return fallback(`${spec.label} returned HTTP ${resp.status}`);
    }
    const json = (await resp.json()) as unknown;
    const models = parseProviderModelsResponse(providerId, json);
    if (models.length === 0) {
      return fallback(`No models returned by ${spec.label}`);
    }
    return {
      models,
      fromLiveEndpoint: true,
      detail: `Discovered ${models.length} models`,
    };
  } catch {
    return fallback(`${spec.label} unreachable offline`);
  }
}

export type LocalCliHarnessId =
  | "antigravity"
  | "opencode"
  | "codex"
  | "claude-code"
  | "gemini-cli"
  | "cursor";

export const LOCAL_CLI_HARNESS_MODELS: Readonly<
  Record<LocalCliHarnessId, readonly string[]>
> = {
  antigravity: [
    "gemini-4-neon",
    "gemini-4-carbon",
    "gemini-4-hydrogen",
    "gemini-pro-orchestrator-neon",
    "claude-opus-5-5",
    "claude-sonnet-5-5",
  ],
  opencode: [
    "opencode/claude-opus-5",
    "opencode/claude-sonnet-5",
    "opencode/gpt-5.4",
    "opencode/deepseek-v4-pro",
    "opencode/gemini-3.1-pro",
  ],
  codex: [
    "gpt-6.2-sol",
    "gpt-6.2-astra",
    "gpt-6.1-sol",
    "gpt-6.1-terra",
    "gpt-5.4",
  ],
  "claude-code": [
    "opus",
    "sonnet",
    "haiku",
    "claude-opus-4-6",
    "claude-sonnet-4-6",
    "claude-haiku-4-5",
  ],
  "gemini-cli": ["gemini-2.5-pro", "gemini-2.5-flash", "gemini-2.5-flash-lite"],
  cursor: ["auto", "sonnet-4", "sonnet-4-thinking", "gpt-5", "opus-4"],
};

function isValidCliModelToken(token: string): boolean {
  return (
    token.length > 0 &&
    !token.includes(" ") &&
    !token.endsWith("...") &&
    /^[A-Za-z0-9._:/-]+$/.test(token)
  );
}

const AGY_EFFORT_SUFFIX_RE = /-(xhigh|ultra|medium|high|low|max)$/i;

/**
 * Parses `agy models` stdout (tab-separated or space-aligned, stripping spinner `\r` prefixes)
 * and deduplicates suffixed effort variants into clean base model IDs.
 */
export function parseAgyModelsOutput(raw: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const line of raw.split(/\n/)) {
    const afterCr = line.includes("\r") ? (line.split("\r").pop() ?? "") : line;
    const trimmed = afterCr.trim();
    if (
      !trimmed ||
      trimmed.startsWith("Fetching") ||
      trimmed.startsWith("Available") ||
      trimmed.startsWith("Error")
    ) {
      continue;
    }
    const id = trimmed.split(/\s+/)[0]?.trim() ?? "";
    if (isValidCliModelToken(id) && (id.includes("-") || id.includes("/"))) {
      const base = id.replace(AGY_EFFORT_SUFFIX_RE, "");
      if (base && !seen.has(base)) {
        seen.add(base);
        out.push(base);
      }
    }
  }
  return out.slice(0, 80);
}

/**
 * Parses `opencode models` stdout (`<provider>/<model>` per line).
 */
export function parseOpencodeModelsOutput(raw: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const line of raw.split(/\r?\n/)) {
    const token = line.trim().split(/\s+/)[0] ?? "";
    if (token.includes("/") && isValidCliModelToken(token) && !seen.has(token)) {
      seen.add(token);
      out.push(token);
    }
  }
  return out.slice(0, 80);
}

export function fallbackModelsForLocalHarness(
  harnessId: string,
  harnessName?: string
): string[] {
  const hint = `${harnessId} ${harnessName ?? ""}`.toLowerCase();
  if (hint.includes("antigravity") || /\bagy\b/.test(hint)) {
    return [...LOCAL_CLI_HARNESS_MODELS.antigravity];
  }
  if (hint.includes("opencode")) {
    return [...LOCAL_CLI_HARNESS_MODELS.opencode];
  }
  if (hint.includes("codex")) {
    return [...LOCAL_CLI_HARNESS_MODELS.codex];
  }
  if (hint.includes("claude-code") || hint.includes("claude code")) {
    return [...LOCAL_CLI_HARNESS_MODELS["claude-code"]];
  }
  if (hint.includes("gemini-cli") || hint.includes("gemini cli")) {
    return [...LOCAL_CLI_HARNESS_MODELS["gemini-cli"]];
  }
  if (hint.includes("cursor")) {
    return [...LOCAL_CLI_HARNESS_MODELS.cursor];
  }
  return [];
}
