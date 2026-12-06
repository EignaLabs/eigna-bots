import { describe, expect, it } from "vitest";
import {
  CONNECT_PROVIDERS,
  discoverProviderModels,
  fallbackModelsForLocalHarness,
  getProviderSpec,
  LOCAL_CLI_HARNESS_MODELS,
  parseAgyModelsOutput,
  parseOpencodeModelsOutput,
  parseProviderModelsResponse,
  providerModelsUrl,
} from "../src/lib/providerCatalog";
import {
  createInitialAppState,
  effectiveModelLabelForCoworker,
  resolvedHarnessKindForCoworker,
} from "../src/lib/appState";

describe("OpenBot 1-step provider catalog & auto model discovery (mocked HTTP only)", () => {
  it("shows Base URL only for Ollama, LM Studio, and Custom providers", () => {
    expect(CONNECT_PROVIDERS).toHaveLength(8);
    for (const id of [
      "eigna",
      "openai",
      "anthropic",
      "google-gemini",
      "openrouter",
    ] as const) {
      const spec = getProviderSpec(id);
      expect(spec.needsBaseUrl).toBe(false);
      expect(spec.requiresApiKey).toBe(true);
    }
    for (const id of ["ollama", "lmstudio", "openai-compatible"] as const) {
      const spec = getProviderSpec(id);
      expect(spec.needsBaseUrl).toBe(true);
      expect(spec.requiresApiKey).toBe(false);
    }
    expect(getProviderSpec("ollama").defaultEndpoint).toBe(
      "http://127.0.0.1:11434/v1"
    );
    expect(getProviderSpec("lmstudio").defaultEndpoint).toBe(
      "http://127.0.0.1:1234/v1"
    );
  });

  it("discovers models with provider-specific headers and parses recorded payloads", async () => {
    const calls: Array<{ url: string; headers: Record<string, string> }> = [];
    const makeMockFetch = (body: unknown, status = 200): typeof fetch => {
      return (async (input: RequestInfo | URL, init?: RequestInit) => {
        calls.push({
          url: String(input),
          headers: (init?.headers as Record<string, string>) ?? {},
        });
        return new Response(JSON.stringify(body), {
          status,
          headers: { "Content-Type": "application/json" },
        });
      }) as typeof fetch;
    };

    const openai = await discoverProviderModels("openai", {
      apiKey: "sk-mock-openai",
      fetchImpl: makeMockFetch({
        data: [
          { id: "gpt-4.1" },
          { id: "text-embedding-3-large" },
          { id: "o4-mini" },
        ],
      }),
    });
    expect(openai.fromLiveEndpoint).toBe(true);
    expect(openai.models).toEqual(["gpt-4.1", "o4-mini"]);
    expect(calls[0].url).toBe("https://api.openai.com/v1/models");
    expect(calls[0].headers.Authorization).toBe("Bearer sk-mock-openai");

    const anthropic = await discoverProviderModels("anthropic", {
      apiKey: "sk-ant-mock",
      fetchImpl: makeMockFetch({
        data: [
          { id: "claude-sonnet-4-20250514", type: "model" },
          { id: "claude-3-7-sonnet-latest", type: "model" },
        ],
      }),
    });
    expect(anthropic.fromLiveEndpoint).toBe(true);
    expect(anthropic.models).toEqual([
      "claude-sonnet-4-20250514",
      "claude-3-7-sonnet-latest",
    ]);
    expect(calls[1].url).toBe("https://api.anthropic.com/v1/models");
    expect(calls[1].headers["x-api-key"]).toBe("sk-ant-mock");
    expect(calls[1].headers["anthropic-version"]).toBe("2023-06-01");

    const gemini = await discoverProviderModels("google-gemini", {
      apiKey: "AIza-mock",
      fetchImpl: makeMockFetch({
        models: [
          {
            name: "models/gemini-2.5-pro",
            supportedGenerationMethods: ["generateContent"],
          },
          {
            name: "models/text-embedding-004",
            supportedGenerationMethods: ["embedContent"],
          },
          {
            name: "models/gemini-2.5-flash",
            supportedGenerationMethods: ["generateContent"],
          },
        ],
      }),
    });
    expect(gemini.fromLiveEndpoint).toBe(true);
    expect(gemini.models).toEqual(["gemini-2.5-pro", "gemini-2.5-flash"]);
    expect(calls[2].url).toBe(
      "https://generativelanguage.googleapis.com/v1beta/models"
    );
    expect(calls[2].headers["x-goog-api-key"]).toBe("AIza-mock");
  });

  it("falls back safely when offline and exposes discovered harness model labels on Bots", async () => {
    const offline = await discoverProviderModels("openrouter", {
      apiKey: "sk-or-offline",
      fetchImpl: (async () => {
        throw new Error("offline");
      }) as typeof fetch,
    });
    expect(offline.fromLiveEndpoint).toBe(false);
    expect(offline.models.length).toBeGreaterThan(0);

    expect(providerModelsUrl("ollama", "http://127.0.0.1:11434/v1")).toBe(
      "http://127.0.0.1:11434/v1/models"
    );
    expect(
      parseProviderModelsResponse("ollama", {
        models: [{ name: "qwen2.5-coder:14b" }],
      })
    ).toEqual(["qwen2.5-coder:14b"]);

    const state = createInitialAppState();
    expect(state.userMenuOpen).toBe(false);
    const updated = {
      ...state,
      coworkers: [
        ...state.coworkers,
        {
          ...state.coworkers[0],
          id: "cw-specialist",
          name: "Specialist Bot",
          isOrchestrator: false,
          modelChoice: {
            kind: "harness" as const,
            harnessId: "h-provider-openai",
            label: "OpenAI",
            modelId: "o4-mini",
          },
        },
      ],
    };
    expect(effectiveModelLabelForCoworker(updated, "cw-specialist")).toBe(
      "o4-mini"
    );
    expect(resolvedHarnessKindForCoworker(updated, "cw-general")).toBe("eigna");
    expect(resolvedHarnessKindForCoworker(updated, "cw-specialist")).toBe("burst");
    const withCustomMcp = {
      ...updated,
      coworkers: [
        ...updated.coworkers,
        {
          ...updated.coworkers[0],
          id: "cw-custom-mcp",
          name: "Custom MCP Bot",
          modelChoice: { kind: "markets_mcp" as const },
        },
      ],
    };
    expect(resolvedHarnessKindForCoworker(withCustomMcp, "cw-custom-mcp")).toBe("mcp");
  });

  it("parses recorded local CLI model outputs and exposes local CLI harness catalogs", () => {
    const agyRaw = [
      "\r⠋ Fetching available models...\rgemini-4-neon-high             Gemini 4 Neon (High)",
      "gemini-4-neon-medium\tGemini 4 Neon (Medium)",
      "gemini-pro-orchestrator-neon   Orchestrator (Neon)",
      "claude-opus-5-5-high\tClaude Opus 5.5 (High)",
      "claude-opus-5-5-low\tClaude Opus 5.5 (Low)",
    ].join("\n");
    expect(parseAgyModelsOutput(agyRaw)).toEqual([
      "gemini-4-neon",
      "gemini-pro-orchestrator-neon",
      "claude-opus-5-5",
    ]);

    const opencodeRaw = [
      "opencode/claude-opus-5",
      "opencode/deepseek-v4-flash",
      "opencode/claude-opus-5",
    ].join("\n");
    expect(parseOpencodeModelsOutput(opencodeRaw)).toEqual([
      "opencode/claude-opus-5",
      "opencode/deepseek-v4-flash",
    ]);

    for (const models of Object.values(LOCAL_CLI_HARNESS_MODELS)) {
      expect(models.length).toBeGreaterThan(0);
    }
    expect(fallbackModelsForLocalHarness("eng-antigravity-local", "AGY")).toContain(
      "gemini-4-neon"
    );
    expect(fallbackModelsForLocalHarness("eng-opencode-local", "OpenCode")).toContain(
      "opencode/claude-opus-5"
    );
  });
});
