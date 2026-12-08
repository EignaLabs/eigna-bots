import { describe, expect, it } from "vitest";
import {
  ACCESS_DENIED_DEFAULT_BODY,
  ACCESS_DENIED_TITLE,
  buildChatUserMessageContent,
  DEFAULT_EIGNA_GATEWAY_URL,
  DEFAULT_EIGNA_MODEL_ID,
  deleteVaultEncryptedRecord,
  EIGNA_ORIGIN_HEADER,
  EIGNA_WAITLIST_URL,
  exchangeEignaHandoff,
  fetchEignaModels,
  fetchEignaSession,
  fetchVaultPublicKey,
  generatePkceS256,
  getVaultEncryptedRecord,
  isModelWarmingResponse,
  isPqApiKey,
  isValidVaultRecordId,
  listVaultEncryptedRecords,
  normalizeEignaModelId,
  parseChatCompletionResponse,
  parseEignaModelsResponse,
  pkceS256Challenge,
  PQ_AUTH_HEADER_NAMES,
  PQ_AUTH_SCHEME_V1,
  putVaultEncryptedRecord,
  reasoningEffortLabel,
  registerVaultPublicKey,
  sanitizeAccessDeniedCopy,
  sendEignaChatCompletion,
  startEignaHandoff,
  switchEignaOrg,
} from "../src/lib/gatewayApi";
import {
  EIGNA_PROTOCOL_HEADER,
  EIGNA_PROTOCOL_VERSION,
  EIGNA_URI_HEADER,
} from "../src/lib/eignaProtocol";

function mockResponse(
  status: number,
  body: unknown,
  headers: Record<string, string> = {}
): Response {
  return new Response(typeof body === "string" ? body : JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", ...headers },
  });
}

describe("Eigna Gateway API client (recorded mocks only)", () => {
  it("computes RFC 7636 PKCE S256 challenge accurately", async () => {
    const challenge = await pkceS256Challenge(
      "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
    );
    expect(challenge).toBe("E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");

    const pair = await generatePkceS256();
    expect(pair.verifier.length).toBeGreaterThanOrEqual(43);
    expect(await pkceS256Challenge(pair.verifier)).toBe(pair.challenge);
  });

  it("starts and exchanges PKCE handoffs across 202 pending, 200 complete, and 403 refused", async () => {
    let capturedHeaders: HeadersInit | undefined;
    const startFetch: typeof fetch = async (_url, init) => {
      capturedHeaders = init?.headers;
      return mockResponse(201, {
        object: "auth.handoff",
        handoff_id: "hnd_01",
        status: "pending",
        authorization_url: "https://app.eigna.ai/auth/handoff/hnd_01",
        expires_at: "2026-12-04T04:00:00Z",
      });
    };

    const started = await startEignaHandoff(
      DEFAULT_EIGNA_GATEWAY_URL,
      "challenge-123",
      startFetch
    );
    expect(started.handoffId).toBe("hnd_01");
    expect((capturedHeaders as Record<string, string>)[EIGNA_PROTOCOL_HEADER]).toBe(
      EIGNA_PROTOCOL_VERSION
    );

    const pending = await exchangeEignaHandoff(
      DEFAULT_EIGNA_GATEWAY_URL,
      "hnd_01",
      "verifier",
      async () =>
        mockResponse(202, {
          object: "auth.handoff.pending",
          handoff_id: "hnd_01",
          status: "pending",
          expires_at: "2026-12-04T04:00:00Z",
        })
    );
    expect(pending.kind).toBe("pending");

    const refused = await exchangeEignaHandoff(
      DEFAULT_EIGNA_GATEWAY_URL,
      "hnd_01",
      "verifier",
      async () =>
        mockResponse(403, {
          error: { code: "company_not_approved", message: "Not approved yet" },
        })
    );
    expect(refused).toEqual({
      kind: "refused",
      code: "company_not_approved",
      message: ACCESS_DENIED_DEFAULT_BODY,
    });
    expect(ACCESS_DENIED_TITLE).toBe("Access Denied");
    expect(EIGNA_WAITLIST_URL).toBe("https://eigna.ai/waitlist");
    expect(sanitizeAccessDeniedCopy("Account pending HQ approval.")).toBe(
      ACCESS_DENIED_DEFAULT_BODY
    );
    expect(sanitizeAccessDeniedCopy("Invite pending review.")).toBe(
      "Invite pending review."
    );

    const complete = await exchangeEignaHandoff(
      DEFAULT_EIGNA_GATEWAY_URL,
      "hnd_01",
      "verifier",
      async () =>
        mockResponse(
          200,
          {
            object: "auth.handoff.session",
            session: {
              org_id: "org-eigna",
              org_slug: "eigna-labs",
              org_display_name: "Eigna Labs",
              org_sector: "software",
              cloud_plan: "unlimited",
              user: {
                id: "usr-1",
                email: "alex@eigna.ai",
                name: "Alex",
                role: "admin",
              },
              memberships: [
                {
                  org_id: "org-eigna",
                  org_slug: "eigna-labs",
                  org_display_name: "Eigna Labs",
                  org_sector: "software",
                  role: "admin",
                },
                {
                  org_id: "org-atlas",
                  org_slug: "atlas-capital",
                  org_display_name: "Atlas Capital",
                  org_sector: "finance",
                  role: "member",
                },
              ],
            },
            onboarding: {
              org_id: "org-eigna",
              company_id: "comp-1",
              company_setup: "complete",
              member_setup: "complete",
            },
          },
          { "set-cookie": "__Host-eigna=sess_tok_abc; Path=/; HttpOnly; Secure" }
        )
    );
    expect(complete.kind).toBe("complete");
    if (complete.kind === "complete") {
      expect(complete.account.approved).toBe(true);
      expect(complete.account.memberships).toHaveLength(2);
      expect(complete.sessionCookie).toBe("__Host-eigna=sess_tok_abc");
      expect(complete.cloudPlan).toBe("unlimited");
    }
  });

  it("fetches session and switches company workspace with rotated cookie and Origin header", async () => {
    const session = await fetchEignaSession(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok1",
      async () =>
        mockResponse(200, {
          org_id: "org-eigna",
          org_slug: "eigna-labs",
          org_display_name: "Eigna Labs",
          user: { id: "u1", email: "alex@eigna.ai", name: "Alex", role: "admin" },
        })
    );
    expect(session.orgSlug).toBe("eigna-labs");

    let switchHeaders: Record<string, string> = {};
    const switched = await switchEignaOrg(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok1",
      "atlas-capital",
      async (_url, init) => {
        switchHeaders = (init?.headers ?? {}) as Record<string, string>;
        return mockResponse(
          200,
          {
            org_id: "org-atlas",
            org_slug: "atlas-capital",
            org_display_name: "Atlas Capital",
            cloud_plan: "unlimited",
            user: { id: "u1", email: "alex@eigna.ai", name: "Alex", role: "member" },
          },
          { "set-cookie": "__Host-eigna=tok_rotated_2; Path=/; HttpOnly; Secure" }
        );
      }
    );

    expect(switchHeaders.Origin).toBe(EIGNA_ORIGIN_HEADER);
    expect(switchHeaders[EIGNA_PROTOCOL_HEADER]).toBe(EIGNA_PROTOCOL_VERSION);
    expect(switched.account.orgName).toBe("Atlas Capital");
    expect(switched.rotatedSessionCookie).toBe("__Host-eigna=tok_rotated_2");
    expect(switched.cloudPlan).toBe("unlimited");
  });

  it("classifies Base, Company, and Custom models with true readiness and canonical URIs", async () => {
    const payload = JSON.stringify({
      data: [
        {
          id: "mod-custom-risk",
          name: "Risk Pack",
          pack_kind: "custom",
          business: "finance",
          owned_by: "eigna-labs",
          serving_state: "serving_warming",
          version: "v2",
        },
        {
          id: "mod-company-coding",
          name: "Eigna Labs Coding",
          business: "coding",
          owned_by: "eigna-labs",
          readiness: { state: "ready" },
          version: "v1",
        },
        {
          id: "mod-asleep-legal",
          name: "Legal Review",
          business: "legal",
          owned_by: "eigna-labs",
          missing: ["serving_binding_missing"],
        },
        {
          id: "eigna-base",
          variant: "shared-base",
          readiness: "ready",
          version: "v1",
        },
      ],
    });

    const parsed = parseEignaModelsResponse(payload);
    expect(parsed.map((m) => [m.id, m.tier, m.status])).toEqual([
      ["eigna-base", "base", "ready"],
      ["mod-company-coding", "company", "ready"],
      ["mod-asleep-legal", "company", "asleep"],
      ["mod-custom-risk", "custom", "warming"],
    ]);
    expect(parsed[0].protocolUri).toBe("eigna://base/eigna-base");
    expect(parsed[1].protocolUri).toBe(
      "eigna://org/eigna-labs/model/mod-company-coding"
    );

    const fetched = await fetchEignaModels(
      DEFAULT_EIGNA_GATEWAY_URL,
      { sessionCookie: "__Host-eigna=tok" },
      async () => mockResponse(200, payload)
    );
    expect(fetched).toHaveLength(4);
  });

  it("sends /v1/chat/completions defaulting to eigna-base with protocol headers and handles warming 503", async () => {
    expect(normalizeEignaModelId(undefined)).toBe(DEFAULT_EIGNA_MODEL_ID);
    expect(normalizeEignaModelId("eigna-default")).toBe(DEFAULT_EIGNA_MODEL_ID);
    expect(isModelWarmingResponse(503, '{"error":"serving_warming"}')).toBe(true);

    let capturedHeaders: Record<string, string> = {};
    let capturedBody = "";
    const ok = await sendEignaChatCompletion({
      gatewayUrl: DEFAULT_EIGNA_GATEWAY_URL,
      modelId: "eigna-default",
      history: [{ role: "user", content: "Hello Eigna" }],
      auth: { sessionCookie: "__Host-eigna=tok" },
      fetchImpl: async (_url, init) => {
        capturedHeaders = (init?.headers ?? {}) as Record<string, string>;
        capturedBody = String(init?.body ?? "");
        return mockResponse(200, {
          choices: [{ message: { content: "Ready to help." } }],
        });
      },
    });

    expect(ok.modelId).toBe("eigna-base");
    expect(ok.reply).toBe("Ready to help.");
    expect(ok.modelWarming).toBe(false);
    expect(capturedHeaders[EIGNA_PROTOCOL_HEADER]).toBe(EIGNA_PROTOCOL_VERSION);
    expect(capturedHeaders[EIGNA_URI_HEADER]).toBe("eigna://base/eigna-base");
    expect(capturedHeaders.Origin).toBe(EIGNA_ORIGIN_HEADER);
    expect(JSON.parse(capturedBody).model).toBe("eigna-base");

    const warming = await sendEignaChatCompletion({
      gatewayUrl: DEFAULT_EIGNA_GATEWAY_URL,
      modelId: "mod-company-coding",
      orgSlug: "eigna-labs",
      tier: "company",
      history: [{ role: "user", content: "Review PR" }],
      auth: { sessionCookie: "__Host-eigna=tok" },
      fetchImpl: async () =>
        mockResponse(503, { error: { code: "model_not_ready" } }),
    });
    expect(warming.modelWarming).toBe(true);
    expect(warming.reply).toContain("Eigna Base");
  });

  it("wires reasoning_effort into /v1/chat/completions and parses reasoning_content from JSON and SSE", async () => {
    expect(reasoningEffortLabel("none")).toBe("Off");
    expect(reasoningEffortLabel("low")).toBe("Low");
    expect(reasoningEffortLabel("medium")).toBe("Medium");
    expect(reasoningEffortLabel("high")).toBe("High");

    let capturedBody = "";
    const jsonRes = await sendEignaChatCompletion({
      gatewayUrl: DEFAULT_EIGNA_GATEWAY_URL,
      modelId: "eigna-base",
      reasoningEffort: "high",
      history: [{ role: "user", content: "Compare options" }],
      auth: { sessionCookie: "__Host-eigna=tok" },
      fetchImpl: async (_url, init) => {
        capturedBody = String(init?.body ?? "");
        return mockResponse(200, {
          choices: [
            {
              message: {
                role: "assistant",
                reasoning_content: "Evaluating trade-offs step by step.",
                content: "Option A is faster and safer.",
              },
            },
          ],
        });
      },
    });

    expect(JSON.parse(capturedBody).reasoning_effort).toBe("high");
    expect(jsonRes.reply).toBe("Option A is faster and safer.");
    expect(jsonRes.reasoningContent).toBe("Evaluating trade-offs step by step.");

    const sseBody = [
      'data: {"choices":[{"delta":{"reasoning_content":"First, "}}]}',
      "",
      'data: {"choices":[{"delta":{"reasoning_content":"check bounds."}}]}',
      "",
      'data: {"choices":[{"delta":{"content":"All bounds "}}]}',
      "",
      'data: {"choices":[{"delta":{"content":"verified."}}]}',
      "",
      "data: [DONE]",
    ].join("\n");

    const parsedSse = parseChatCompletionResponse(sseBody);
    expect(parsedSse.reply).toBe("All bounds verified.");
    expect(parsedSse.reasoningContent).toBe("First, check bounds.");
  });

  it("supports Wave 2 /v1/vault/public-key and /v1/vault/records with strict public-key and ciphertext checks", async () => {
    const publicIdentity = {
      suite: "eigna-v1",
      x25519_pk: "QUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUE=",
      mlkem1024_pk: "QkJCQg==",
      ed25519_pk: "Q0NDQw==",
      mldsa87_pk: "RERERA==",
    };
    const fp = "a".repeat(64);
    const envelope = {
      schema: "eigna-envelope-v1",
      suite: "eigna-v1",
      kem: "X25519+ML-KEM-1024",
      aead: "AES-256-GCM",
      sig: "Ed25519+ML-DSA-87",
      uri: "eigna://vault/zk-note-0123456789abcdef01234567",
      aad: "YWFk",
      ephemeral_x25519_pk: "ZXBo",
      mlkem_ct: "Y3Q=",
      nonce: "bm9uY2U=",
      ciphertext: "Y2lwaGVydGV4dA==",
      ed25519_sig: "ZWRzaWc=",
      mldsa_sig: "cHFzaWc=",
      sender_fingerprint: fp,
    };

    // Rejects private key fields fail-closed before calling fetch.
    await expect(
      registerVaultPublicKey(
        DEFAULT_EIGNA_GATEWAY_URL,
        "__Host-eigna=tok",
        { ...publicIdentity, x25519_sk: "secret" } as unknown as typeof publicIdentity,
        async () => {
          throw new Error("must not call network");
        }
      )
    ).rejects.toThrow(/five public PQ fields/i);

    expect(isValidVaultRecordId("note-1")).toBe(true);
    expect(isValidVaultRecordId("../bad")).toBe(false);

    const calls: Array<{ url: string; method: string; headers: Record<string, string>; body?: string }> = [];
    const mockFetch = async (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
      const url = String(input);
      const method = init?.method ?? "GET";
      const headers = (init?.headers ?? {}) as Record<string, string>;
      calls.push({ url, method, headers, body: init?.body ? String(init.body) : undefined });

      expect(headers.Authorization).toBeUndefined();
      expect(headers.Cookie).toBe("__Host-eigna=tok");
      expect(headers.Origin).toBe(EIGNA_ORIGIN_HEADER);

      if (url.endsWith("/v1/vault/public-key")) {
        return mockResponse(200, {
          suite: "eigna-v1",
          fingerprint: fp,
          public_identity: publicIdentity,
          updated_at: "2026-12-04T15:30:00Z",
        });
      }
      if (url.endsWith("/v1/vault/records/note-1") && method === "PUT") {
        return mockResponse(200, {
          record_id: "note-1",
          kind: "note",
          uri: envelope.uri,
          owner_fingerprint: fp,
          ciphertext_sha256: "b".repeat(64),
          created_at: "2026-12-04T15:30:01Z",
          updated_at: "2026-12-04T15:30:01Z",
        });
      }
      if (url.includes("/v1/vault/records?kind=note&limit=25")) {
        return mockResponse(200, {
          object: "list",
          data: [
            {
              record_id: "note-1",
              kind: "note",
              uri: envelope.uri,
              owner_fingerprint: fp,
              ciphertext_sha256: "b".repeat(64),
              created_at: "2026-12-04T15:30:01Z",
              updated_at: "2026-12-04T15:30:01Z",
            },
          ],
        });
      }
      if (url.endsWith("/v1/vault/records/note-1") && method === "GET") {
        return mockResponse(200, {
          record_id: "note-1",
          kind: "note",
          uri: envelope.uri,
          owner_fingerprint: fp,
          ciphertext_sha256: "b".repeat(64),
          envelope,
          created_at: "2026-12-04T15:30:01Z",
          updated_at: "2026-12-04T15:30:01Z",
        });
      }
      if (url.endsWith("/v1/vault/records/note-1") && method === "DELETE") {
        return mockResponse(200, { deleted: true, record_id: "note-1" });
      }
      return mockResponse(404, { error: { code: "not_found" } });
    };

    const reg = await registerVaultPublicKey(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok",
      publicIdentity,
      mockFetch
    );
    expect(reg.fingerprint).toBe(fp);
    const fetchedKey = await fetchVaultPublicKey(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok",
      mockFetch
    );
    expect(fetchedKey?.fingerprint).toBe(fp);

    const summary = await putVaultEncryptedRecord(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok",
      "note-1",
      "note",
      envelope,
      mockFetch
    );
    expect(summary.record_id).toBe("note-1");

    const list = await listVaultEncryptedRecords(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok",
      { kind: "note", limit: 25 },
      mockFetch
    );
    expect(list).toHaveLength(1);

    const full = await getVaultEncryptedRecord(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok",
      "note-1",
      mockFetch
    );
    expect(full?.envelope.schema).toBe("eigna-envelope-v1");

    const deleted = await deleteVaultEncryptedRecord(
      DEFAULT_EIGNA_GATEWAY_URL,
      "__Host-eigna=tok",
      "note-1",
      mockFetch
    );
    expect(deleted).toBe(true);
    expect(calls).toHaveLength(6);
  });

  it("detects eigna_pq1_ keys and attaches X-Eigna-PQ-Auth headers without Authorization", async () => {
    expect(isPqApiKey("eigna_pq1_abc123")).toBe(true);
    expect(isPqApiKey("eigna_legacy_abc123")).toBe(false);

    const pqHeaders = {
      [PQ_AUTH_HEADER_NAMES.auth]: PQ_AUTH_SCHEME_V1,
      [PQ_AUTH_HEADER_NAMES.keyId]: "0123456789abcdef",
      [PQ_AUTH_HEADER_NAMES.timestamp]: "1765000000",
      [PQ_AUTH_HEADER_NAMES.nonce]: "0123456789abcdef0123456789abcdef",
      [PQ_AUTH_HEADER_NAMES.sig]: "c2ln",
    };

    let capturedHeaders: Record<string, string> = {};
    await sendEignaChatCompletion({
      gatewayUrl: DEFAULT_EIGNA_GATEWAY_URL,
      modelId: "eigna-base",
      history: [{ role: "user", content: "Hello PQ" }],
      auth: { pqAuthHeaders: pqHeaders, apiKey: "eigna_should_not_be_sent" },
      fetchImpl: async (_url, init) => {
        capturedHeaders = (init?.headers ?? {}) as Record<string, string>;
        return mockResponse(200, {
          choices: [{ message: { content: "PQ verified." } }],
        });
      },
    });
    expect(capturedHeaders[PQ_AUTH_HEADER_NAMES.auth]).toBe(PQ_AUTH_SCHEME_V1);
    expect(capturedHeaders.Authorization).toBeUndefined();
  });

  it("parses both string and object-shaped serving_state payloads on GET /v1/models", () => {
    const raw = JSON.stringify({
      object: "list",
      data: [
        {
          id: "eigna-base",
          variant: "base",
          readiness: "ready",
          serving_state: { expected_seconds: 0, state: "ready" },
        },
        {
          id: "roman-video-v1",
          business: "media",
          readiness: "ready",
          serving_state: { state: "warming", expected_seconds: 45 },
        },
        {
          id: "xray-demo",
          business: "healthcare",
          serving_state: { state: "asleep", expected_seconds: 90 },
        },
        {
          id: "legacy-string-state",
          business: "coding",
          serving_state: "ready",
        },
      ],
    });

    const models = parseEignaModelsResponse(raw);
    const byId = new Map(models.map((m) => [m.id, m]));
    expect(byId.get("eigna-base")?.servingState).toBe("ready");
    expect(byId.get("eigna-base")?.status).toBe("ready");
    expect(byId.get("roman-video-v1")?.servingState).toBe("warming");
    expect(byId.get("roman-video-v1")?.status).toBe("warming");
    expect(byId.get("xray-demo")?.servingState).toBe("asleep");
    expect(byId.get("xray-demo")?.status).toBe("asleep");
    expect(byId.get("legacy-string-state")?.servingState).toBe("ready");
    expect(byId.get("legacy-string-state")?.status).toBe("ready");
  });

  it("serializes attached images into multimodal image_url content arrays for chat completions", async () => {
    // Plain text message remains a plain string.
    expect(buildChatUserMessageContent("Summarize Q4 metrics")).toBe(
      "Summarize Q4 metrics"
    );

    // Text + attached data URI builds standard multimodal content array.
    const multi = buildChatUserMessageContent("What chart is this?", [
      "data:image/png;base64,iVBORw0KGgo=",
      "  ",
    ]);
    expect(multi).toEqual([
      { type: "text", text: "What chart is this?" },
      {
        type: "image_url",
        image_url: { url: "data:image/png;base64,iVBORw0KGgo=" },
      },
    ]);

    // Image-only message inserts default vision prompt.
    const imageOnly = buildChatUserMessageContent("   ", [
      "data:image/jpeg;base64,/9j/4AAQ",
    ]);
    expect(imageOnly).toEqual([
      { type: "text", text: "Analyze the attached image." },
      {
        type: "image_url",
        image_url: { url: "data:image/jpeg;base64,/9j/4AAQ" },
      },
    ]);

    // End-to-end sendEignaChatCompletion wire body preserves image_url parts cleanly.
    let capturedBody = "";
    await sendEignaChatCompletion({
      gatewayUrl: DEFAULT_EIGNA_GATEWAY_URL,
      modelId: "eigna-base",
      systemPrompt: "Be concise.",
      history: [
        {
          role: "user",
          content: "Compare these two screenshots",
          attachedImageUris: [
            "data:image/png;base64,AAAA",
            "data:image/webp;base64,BBBB",
          ],
        },
      ],
      auth: { sessionCookie: "__Host-eigna=tok" },
      fetchImpl: async (_url, init) => {
        capturedBody = String(init?.body ?? "");
        return mockResponse(200, {
          choices: [{ message: { content: "The second layout fixes spacing." } }],
        });
      },
    });
    const parsed = JSON.parse(capturedBody) as {
      messages: Array<{ role: string; content: unknown }>;
    };
    expect(parsed.messages).toHaveLength(2);
    expect(parsed.messages[1]).toEqual({
      role: "user",
      content: [
        { type: "text", text: "Compare these two screenshots" },
        { type: "image_url", image_url: { url: "data:image/png;base64,AAAA" } },
        { type: "image_url", image_url: { url: "data:image/webp;base64,BBBB" } },
      ],
    });
  });
});
