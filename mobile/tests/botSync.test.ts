import crypto from "node:crypto";
import { describe, expect, it } from "vitest";
import {
  _pureTsCryptoForTests,
  BOT_SYNC_KDF_INFO_PREFIX_STR,
  BOT_SYNC_KDF_SALT_STR,
  BOT_SYNC_MAGIC_BYTES,
  BOT_SYNC_SCHEMA_V1,
  botSyncAad,
  BotSyncSnapshot,
  deriveBotSyncKey,
  EIGNA_ACCOUNT_ENGINE_ID,
  mergeSyncedSnapshotIntoAppState,
  openBotSyncSnapshot,
  pullAndReconcileBotSync,
  pullBotSyncIfNewer,
  pushBotSyncWithRetry,
  sealBotSyncSnapshot,
  sealBotSyncSnapshotWithNonce,
  snapshotFromAppState,
} from "../src/lib/botSync";
import {
  appendMessageToConversation,
  createBotGroup,
  createForgedCoworker,
  createInitialAppState,
  deleteCoworker,
  ORCHESTRATOR_BOT_ID,
  ORCHESTRATOR_BOT_NAME,
} from "../src/lib/appState";

function mockJsonResponse(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

function bytesToHex(bytes: Uint8Array): string {
  return Array.from(bytes)
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

/**
 * Exact Desktop Rust (`desktop-gpui/src/bot_sync.rs`) golden vector identity, snapshot & nonce.
 */
const GOLDEN_ORG_ID = "org-eigna-1";
const GOLDEN_EMAIL = "alex@example.com";
const GOLDEN_NONCE = new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
const GOLDEN_KEY_HEX =
  "b4ea6c4ca006a1201a43fbadc4af270e49d163891b10871e8947a1ec6877924f";
const GOLDEN_WIRE_B64 =
  "RUdTMQECAwQFBgcICQoLDNImHbnWgmjWDObyr40B0uTQsU0w996pBqrPnxPNan7kiXdTmeCJkvqRnz6VzW/Ae1iAducS6NGEb0G143YsYceSPwBCP1WraY8O01QSoc6CD/mNQRm3BPkxfCvQjdvZyCRiew/qxFPbDrxm6/JuL36E+voVTnG4PB5H2VH5pmnR2s6FMIhqsD05z4PeKGjxkw3ZtXQ7IoUf1mOo62wc30q6hjn0wWB2tNfkWe72jnfHBbE3CMNu2UXl/nJct8VucISh+v1V+HSjIl7mGeq4QQDlXy/xCVg138rFactGmWf3iz/WNillRkakK+uXbx+LjCgU7dekmDV7TnhIRVC4+J0KUcCtrC4MrCz0cIxxuOzY5IT0HEMX9IKtpOlr4VCVc4uicnW8g1WcUkXpPOrmhDyGWpRwl5RFk9ZBA7M8ykoZxIyyrOOmr2RVhSL4e/oPJ5djxOM7YXFtsVWVoPJtNIhf15K4WqG01XAPK7K5eEgCbpi/rKVPh/+oTP1Bi2iYWQq8HWNcUShoZaxL2c5Y6RsZIBD20BZPmfdb8tmRqDY8ypyFJ7eJHTW6fKeaXVAZ6w==";

const GOLDEN_SNAPSHOT: BotSyncSnapshot = {
  schemaVersion: BOT_SYNC_SCHEMA_V1,
  exportedAtEpoch: 1_765_100_000,
  coworkers: [],
  groups: [],
  coworkerEngineBindings: [],
  conversations: [
    {
      id: "conv-1",
      title: "Eigna",
      coworkerId: "cw-general",
      preview: "Hello across devices",
      updatedAt: "12:00",
    },
  ],
  deletedBotIds: [],
  deletedGroupIds: [],
  messagesByConversation: {
    "conv-1": [
      {
        id: "m-golden-1",
        role: "user",
        content: "Hello across devices",
        timestamp: "12:00",
      },
    ],
  },
};

describe("botSync EGS1 zero-knowledge encryption & cross-device parity", () => {
  it("matches desktop-gpui/src/bot_sync.rs & OpenSSL HKDF-SHA384 + AES-256-GCM byte-for-byte", async () => {
    // 1. Verify WebCrypto primary path matches Desktop Rust golden vector.
    const key = await deriveBotSyncKey(GOLDEN_ORG_ID, GOLDEN_EMAIL);
    expect(bytesToHex(key)).toBe(GOLDEN_KEY_HEX);

    // Case-insensitive normalization yields byte-identical key.
    const keyUpper = await deriveBotSyncKey("ORG-EIGNA-1", "Alex@Example.COM");
    expect(bytesToHex(keyUpper)).toBe(GOLDEN_KEY_HEX);

    // 2. Verify independent OpenSSL HKDF-SHA384 matches byte-for-byte.
    const ikm = Buffer.concat([
      Buffer.from(GOLDEN_ORG_ID, "utf8"),
      Buffer.from([0x00]),
      Buffer.from(GOLDEN_EMAIL, "utf8"),
    ]);
    const salt = Buffer.from(BOT_SYNC_KDF_SALT_STR, "utf8");
    const info = Buffer.concat([
      Buffer.from(BOT_SYNC_KDF_INFO_PREFIX_STR, "utf8"),
      Buffer.from(GOLDEN_ORG_ID, "utf8"),
      Buffer.from(GOLDEN_EMAIL, "utf8"),
    ]);
    const opensslKey = Buffer.from(crypto.hkdfSync("sha384", ikm, salt, info, 32));
    expect(opensslKey.toString("hex")).toBe(GOLDEN_KEY_HEX);

    // 3. Deterministic EGS1 sealing produces the EXACT golden Base64 ciphertext.
    const sealed = await sealBotSyncSnapshotWithNonce(
      GOLDEN_ORG_ID,
      GOLDEN_EMAIL,
      GOLDEN_SNAPSHOT,
      GOLDEN_NONCE
    );
    expect(sealed).toBe(GOLDEN_WIRE_B64);

    // 4. Decrypting Desktop's exact golden EGS1 ciphertext recovers the exact snapshot.
    const opened = await openBotSyncSnapshot(
      "ORG-EIGNA-1",
      "Alex@Example.com",
      GOLDEN_WIRE_B64
    );
    expect(opened).toEqual(GOLDEN_SNAPSHOT);

    // 5. Verify pure-TS Hermes fallback matches WebCrypto & OpenSSL byte-for-byte!
    const pureKey = _pureTsCryptoForTests.hkdfSha384Pure(ikm, salt, info, 32);
    expect(bytesToHex(pureKey)).toBe(GOLDEN_KEY_HEX);

    const aad = botSyncAad(GOLDEN_ORG_ID, GOLDEN_EMAIL);
    const pt = new TextEncoder().encode(JSON.stringify(GOLDEN_SNAPSHOT));
    const pureSealed = _pureTsCryptoForTests.aes256GcmSealPure(
      pureKey,
      GOLDEN_NONCE,
      pt,
      aad
    );
    const pureWire = Buffer.concat([
      Buffer.from(BOT_SYNC_MAGIC_BYTES),
      Buffer.from(GOLDEN_NONCE),
      Buffer.from(pureSealed),
    ]).toString("base64");
    expect(pureWire).toBe(GOLDEN_WIRE_B64);

    const pureOpened = _pureTsCryptoForTests.aes256GcmOpenPure(
      pureKey,
      GOLDEN_NONCE,
      pureSealed,
      aad
    );
    expect(JSON.parse(new TextDecoder().decode(pureOpened))).toEqual(GOLDEN_SNAPSHOT);

    // Tampered tag fails closed in pure-TS fallback too.
    const tampered = new Uint8Array(pureSealed);
    tampered[tampered.length - 1] ^= 0xff;
    expect(() =>
      _pureTsCryptoForTests.aes256GcmOpenPure(pureKey, GOLDEN_NONCE, tampered, aad)
    ).toThrow(/Failed authenticating\/decrypting/);
  });

  it("produces zero-knowledge EGS1 blobs and fails closed on wrong org or email", async () => {
    let state = createInitialAppState();
    const created = createForgedCoworker(state, {
      name: "Video maker",
      role: "Short-form video director",
      instructions: "Top secret brand launch playbook.",
      outfitId: "b04",
      modelChoice: { kind: "eigna", modelId: "roman-video-v2" },
    });
    state = appendMessageToConversation(
      created.nextState,
      created.nextState.selectedConversationId,
      {
        id: "m-secret-1",
        role: "user",
        content: "Draft confidential campaign script at /Users/omar/secret/script.md",
        timestamp: "15:12",
      }
    );

    const snap = snapshotFromAppState(state);
    // Local disk paths are scrubbed before encryption.
    const convMsgs =
      snap.messagesByConversation?.[state.selectedConversationId] ?? [];
    expect(convMsgs[0].content).toBe(
      "Draft confidential campaign script at [local-file]"
    );

    const ctB64 = await sealBotSyncSnapshot("org-eigna-1", "alex@example.com", snap);
    const rawBytes = Buffer.from(ctB64, "base64");
    expect(rawBytes.subarray(0, 4).toString("ascii")).toBe("EGS1");
    const rawLossy = rawBytes.toString("latin1");
    expect(rawLossy).not.toContain("Video maker");
    expect(rawLossy).not.toContain("Top secret brand launch playbook");
    expect(rawLossy).not.toContain("confidential campaign script");

    // Wrong org_id or wrong email fails closed on AEAD authentication.
    await expect(
      openBotSyncSnapshot("org-other-2", "alex@example.com", ctB64)
    ).rejects.toThrow(/Failed authenticating\/decrypting/);
    await expect(
      openBotSyncSnapshot("org-eigna-1", "other@eigna.ai", ctB64)
    ).rejects.toThrow(/Failed authenticating\/decrypting/);
  });

  it("merges Desktop Bots, Groups, Cloud VM / Mac placements, and live messages without losing Mobile turns", async () => {
    // Desktop snapshot containing Video maker (Cloud VM Awake), Air Research (MacBook Air), a Group, and messages.
    const desktopSnap: BotSyncSnapshot = {
      schemaVersion: BOT_SYNC_SCHEMA_V1,
      exportedAtEpoch: 1_765_100_200,
      coworkers: [
        {
          id: "cw-general",
          name: "Eigna",
          role: "Personal orchestrator",
          status: "idle",
          responsibilities: ["Coordinate all your Bots cleanly."],
          ownerless: false,
          outfit_id: "b01",
          system_prompt: "You are Eigna.",
          model_id: "eigna-base",
          harness_id: null,
          reasoning_effort: "medium",
          speed_tier: "standard",
          runtime_mode: "local_free",
          cloud_vm_state: "local_only",
          is_orchestrator: true,
          pinned: true,
        },
        {
          id: "cw-forged-1",
          name: "Video maker",
          role: "Short-form video director",
          status: "working", // transient working state sanitized to idle
          responsibilities: ["Generate 9:16 vertical videos."],
          ownerless: false,
          outfit_id: "b04",
          system_prompt: "You direct brand videos.",
          model_id: "roman-video-v2",
          harness_id: null,
          reasoning_effort: "high",
          speed_tier: "fast",
          runtime_mode: "eigna_cloud",
          cloud_vm_state: "awake",
          is_orchestrator: false,
          pinned: true,
        },
        {
          id: "cw-peer-1",
          name: "Air Research",
          role: "Field Notes",
          status: "idle",
          responsibilities: ["Draft product notes."],
          ownerless: false,
          outfit_id: "b03",
          system_prompt: "Draft notes.",
          model_id: "eigna-base",
          harness_id: null,
          reasoning_effort: "medium",
          speed_tier: "standard",
          runtime_mode: "local_free",
          cloud_vm_state: "local_only",
          host_device_id: "dev-macbook-air",
          is_orchestrator: false,
          pinned: true,
        },
      ],
      groups: [
        {
          id: "grp-1",
          name: "Release Ops",
          memberBotIds: ["cw-general", "cw-forged-1"],
          pinned: true,
          createdAt: "15:00",
          activeConversationId: "conv-grp-1",
        },
      ],
      coworkerEngineBindings: [
        {
          agentId: "cw-forged-1",
          engineAccountId: EIGNA_ACCOUNT_ENGINE_ID,
          modelOverride: "roman-video-v2",
          reasoningEffort: "high",
          speedTier: "fast",
          updatedAt: null,
        },
      ],
      conversations: [
        {
          id: "conv-1",
          title: "Launch thread",
          coworkerId: "cw-general",
          preview: "Desktop reply here",
          updatedAt: "15:05",
        },
        {
          id: "conv-grp-1",
          title: "Release Ops",
          coworkerId: "cw-general",
          preview: "Ready to ship v0.13.0",
          updatedAt: "15:06",
          groupId: "grp-1",
        },
      ],
      deletedBotIds: [],
      deletedGroupIds: [],
      messagesByConversation: {
        "conv-1": [
          {
            id: "m-desk-1",
            role: "user",
            content: "Check status from MacBook Pro",
            timestamp: "15:04",
          },
          {
            id: "m-desk-2",
            role: "assistant",
            content: "Desktop reply here",
            timestamp: "15:05",
            engineBadge: "Eigna Base",
            thinkingTrace: "Checked workspace state.",
            senderBotId: "cw-general",
          },
        ],
        "conv-grp-1": [
          {
            id: "m-grp-1",
            role: "assistant",
            content: "Ready to ship v0.13.0",
            timestamp: "15:06",
            senderBotId: "cw-forged-1",
          },
        ],
      },
    };

    // Mobile starts with its own local message in conv-1.
    let mobileState = createInitialAppState();
    mobileState = appendMessageToConversation(mobileState, "conv-1", {
      id: "m-mob-1",
      role: "user",
      content: "Keep my mobile message safe",
      timestamp: "15:01",
    });

    const ct = await sealBotSyncSnapshot("org-eigna-1", "alex@example.com", desktopSnap);
    const decrypted = await openBotSyncSnapshot("org-eigna-1", "alex@example.com", ct);

    const { nextState, report } = mergeSyncedSnapshotIntoAppState(mobileState, decrypted);
    expect(report.addedBots).toBe(2);
    expect(report.addedGroups).toBe(1);
    expect(report.addedMessages).toBe(3);

    const videoBot = nextState.coworkers.find((c) => c.id === "cw-forged-1");
    expect(videoBot?.runtimeMode).toBe("eigna_cloud");
    expect(videoBot?.cloudVmState).toBe("awake");
    expect(videoBot?.modelChoice).toEqual({ kind: "eigna", modelId: "roman-video-v2" });

    const airBot = nextState.coworkers.find((c) => c.id === "cw-peer-1");
    expect(airBot?.hostDeviceId).toBe("dev-macbook-air");

    // Chronological order & zero dropped messages on conv-1.
    const conv1Msgs = nextState.messagesByConversation["conv-1"];
    expect(conv1Msgs.map((m) => m.id)).toEqual(["m-mob-1", "m-desk-1", "m-desk-2"]);
    expect(conv1Msgs[2].engineLabel).toBe("Eigna Base");
    expect(conv1Msgs[2].reasoningContent).toBe("Checked workspace state.");

    // Idempotent second merge adds 0 duplicate messages.
    const second = mergeSyncedSnapshotIntoAppState(nextState, decrypted);
    expect(second.report.addedMessages).toBe(0);
    expect(second.nextState.messagesByConversation["conv-1"]).toHaveLength(3);
  });

  it("resolves 409 Conflict via decrypt, merge, re-encrypt, and retry plus supports pullBotSyncIfNewer", async () => {
    // Server holds rev 1 from MacBook Pro (`Video maker` + message).
    let mbpState = createInitialAppState();
    mbpState = createForgedCoworker(mbpState, {
      name: "Video maker",
      role: "Video director",
      instructions: "Make videos.",
      outfitId: "b04",
      modelChoice: { kind: "eigna", modelId: "roman-video-v2" },
    }).nextState;
    const serverSnap = snapshotFromAppState(mbpState);
    const serverCt = await sealBotSyncSnapshot("org-eigna-1", "alex@example.com", serverSnap);

    // Mobile creates a Group locally while at stale revision 0.
    let mobState = createInitialAppState();
    mobState = createForgedCoworker(mobState, {
      name: "Field Scout",
      role: "Mobile research",
      instructions: "Capture notes on the go.",
      outfitId: "b06",
      modelChoice: { kind: "eigna", modelId: "eigna-base" },
    }).nextState;
    // Give Mobile bot distinct ID so both merge cleanly.
    mobState = {
      ...mobState,
      coworkers: mobState.coworkers.map((c) =>
        c.name === "Field Scout" ? { ...c, id: "cw-mobile-scout" } : c
      ),
    };
    mobState = createBotGroup(mobState, "Ops Squad", [
      "cw-general",
      "cw-mobile-scout",
    ]).nextState;
    const mobSnap = snapshotFromAppState(mobState);

    const recordedCalls: Array<{ method: string; url: string; body?: string }> = [];
    const responses: Response[] = [
      // 1. PUT rev 0 -> 409 Conflict with server rev 1 ciphertext
      mockJsonResponse(409, {
        error: { code: "revision_conflict", message: "revision_conflict" },
        exists: true,
        revision: 1,
        ciphertext_b64: serverCt,
      }),
      // 2. Retry PUT rev 1 -> 200 OK rev 2
      mockJsonResponse(200, {
        object: "eigna.bots.sync",
        exists: true,
        revision: 2,
        schema_version: BOT_SYNC_SCHEMA_V1,
      }),
    ];

    const fakeFetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
      recordedCalls.push({
        method: init?.method ?? "GET",
        url: String(input),
        body: typeof init?.body === "string" ? init.body : undefined,
      });
      return responses.shift()!;
    }) as typeof fetch;

    const auth = { sessionCookie: "eigna_session=test" };
    const pushed = await pushBotSyncWithRetry(
      "https://api.eigna.ai",
      auth,
      "org-eigna-1",
      "alex@example.com",
      "dev-mob-1",
      mobSnap,
      0,
      fakeFetch
    );

    expect(pushed.revision).toBe(2);
    expect(pushed.snapshot.coworkers.some((c) => c.name === "Video maker")).toBe(true);
    expect(pushed.snapshot.coworkers.some((c) => c.id === "cw-mobile-scout")).toBe(true);
    expect(pushed.snapshot.groups.some((g) => g.name === "Ops Squad")).toBe(true);
    expect(recordedCalls).toHaveLength(2);
    expect(JSON.parse(recordedCalls[0].body!).expected_revision).toBe(0);
    expect(JSON.parse(recordedCalls[1].body!).expected_revision).toBe(1);

    // Pull-if-newer skips decrypt when revision unchanged, and decrypts when newer.
    const pollResponses: Response[] = [
      mockJsonResponse(200, {
        exists: true,
        revision: 2,
        ciphertext_b64: serverCt,
      }),
      mockJsonResponse(200, {
        exists: true,
        revision: 3,
        ciphertext_b64: serverCt,
      }),
    ];
    const pollFetch = (async () => pollResponses.shift()!) as typeof fetch;

    const unchanged = await pullBotSyncIfNewer(
      "https://api.eigna.ai",
      auth,
      "org-eigna-1",
      "alex@example.com",
      2,
      pollFetch
    );
    expect(unchanged).toBeNull();

    const newer = await pullBotSyncIfNewer(
      "https://api.eigna.ai",
      auth,
      "org-eigna-1",
      "alex@example.com",
      2,
      pollFetch
    );
    expect(newer?.revision).toBe(3);
    expect(newer?.snapshot.coworkers.some((c) => c.name === "Video maker")).toBe(true);

    // pullAndReconcileBotSync uploads when server has no blob yet (exists: false).
    const bootstrapResponses: Response[] = [
      mockJsonResponse(200, { exists: false, revision: 0 }),
      mockJsonResponse(200, { exists: true, revision: 1, schema_version: BOT_SYNC_SCHEMA_V1 }),
    ];
    const bootstrapFetch = (async () => bootstrapResponses.shift()!) as typeof fetch;
    const outcome = await pullAndReconcileBotSync(
      "https://api.eigna.ai",
      auth,
      "org-eigna-1",
      "alex@example.com",
      "dev-mob-1",
      mobSnap,
      bootstrapFetch
    );
    expect(outcome.pushed).toBe(true);
    expect(outcome.revision).toBe(1);
  });

  it("locks Orchestrator Bot name, reconciles cross-org video model pins, and prevents deleted Bot resurrection on sync merge", () => {
    const baseState = createInitialAppState();
    const stateWithActiveOrgModels = {
      ...baseState,
      models: [
        {
          id: "eigna-base",
          name: "Eigna Base",
          kind: "base",
          status: "ready" as const,
          version: "v1",
          tier: "base" as const,
          autoLearningUnits: 0,
          autoLearningTarget: 100,
          business: null,
          variant: null,
          packKind: null,
          readiness: null,
          missing: [],
          servingState: null,
          protocolUri: null,
        },
        {
          id: "eigna-media-studio-video-v1",
          name: "Media Studio Video",
          kind: "media",
          status: "ready" as const,
          version: "v1",
          tier: "company" as const,
          business: "media",
          variant: null,
          packKind: "media",
          readiness: null,
          missing: [],
          servingState: null,
          protocolUri: null,
          autoLearningUnits: 0,
          autoLearningTarget: 100,
        },
      ],
    };

    const remoteSnap: BotSyncSnapshot = {
      schemaVersion: BOT_SYNC_SCHEMA_V1,
      exportedAtEpoch: 1700000100,
      coworkers: [
        {
          id: ORCHESTRATOR_BOT_ID,
          name: "Eigna",
          role: "Default orchestrator",
          status: "idle",
          responsibilities: ["Runs tasks"],
          ownerless: false,
          outfit_id: "b01",
          system_prompt: null,
          model_id: null,
          harness_id: null,
          reasoning_effort: "medium",
          speed_tier: "standard",
          runtime_mode: "local_free",
          cloud_vm_state: "local_only",
          is_orchestrator: true,
          pinned: true,
        },
        {
          id: "cw-video-maker",
          name: "Video maker",
          role: "Video producer",
          status: "idle",
          responsibilities: ["Generates clips"],
          ownerless: false,
          outfit_id: "b04",
          system_prompt: null,
          model_id: "wl-31-video-v2.1",
          harness_id: null,
          reasoning_effort: "medium",
          speed_tier: "standard",
          runtime_mode: "eigna_cloud",
          cloud_vm_state: "awake",
          is_orchestrator: false,
          pinned: true,
        },
      ],
      groups: [],
      coworkerEngineBindings: [
        {
          agentId: "cw-video-maker",
          engineAccountId: EIGNA_ACCOUNT_ENGINE_ID,
          modelOverride: "wl-31-video-v2.1",
          reasoningEffort: "medium",
          speedTier: "standard",
        },
      ],
      conversations: [
        {
          id: "conv-video-1",
          title: "Video clips",
          coworkerId: "cw-video-maker",
          preview: "Ready",
          updatedAt: "Now",
        },
      ],
      deletedBotIds: [ORCHESTRATOR_BOT_ID],
      deletedGroupIds: [],
    };

    const merged = mergeSyncedSnapshotIntoAppState(stateWithActiveOrgModels, remoteSnap);
    expect(
      merged.nextState.coworkers.find((c) => c.id === ORCHESTRATOR_BOT_ID)?.name
    ).toBe(ORCHESTRATOR_BOT_NAME);
    expect(merged.nextState.deletedBotIds).not.toContain(ORCHESTRATOR_BOT_ID);
    expect(
      merged.nextState.coworkers.find((c) => c.id === "cw-video-maker")?.modelChoice
    ).toEqual({ kind: "eigna", modelId: "eigna-media-studio-video-v1" });

    // Deleting the Bot locally records tombstone and prevents resurrection on subsequent merge.
    const afterDelete = deleteCoworker(merged.nextState, "cw-video-maker");
    expect(afterDelete.deleted).toBe(true);
    const reMerged = mergeSyncedSnapshotIntoAppState(afterDelete.nextState, remoteSnap);
    expect(reMerged.nextState.coworkers.some((c) => c.id === "cw-video-maker")).toBe(false);
    expect(reMerged.nextState.conversations.some((c) => c.id === "conv-video-1")).toBe(false);
    expect(reMerged.nextState.deletedBotIds).toContain("cw-video-maker");
  });

  it("round-trips custom_avatar_b64 across Desktop and Mobile EGS1 snapshots", () => {
    const sampleB64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+X2dIAAAAASUVORK5CYII=";
    const base = createInitialAppState();
    const remoteSnap: BotSyncSnapshot = {
      schemaVersion: BOT_SYNC_SCHEMA_V1,
      exportedAtEpoch: 1_776_999_999,
      coworkers: [
        {
          id: "cw-custom-look",
          name: "Prompted Bot",
          role: "Design Ops",
          status: "idle",
          responsibilities: ["Review mockups."],
          ownerless: false,
          outfit_id: "b04",
          custom_avatar_b64: sampleB64,
          system_prompt: "You are Prompted Bot.",
          model_id: null,
          harness_id: null,
          reasoning_effort: "medium",
          speed_tier: "standard",
          runtime_mode: "local_free",
          cloud_vm_state: "local_only",
          is_orchestrator: false,
          pinned: true,
        },
      ],
      groups: [],
      coworkerEngineBindings: [],
      conversations: [],
      deletedBotIds: [],
      deletedGroupIds: [],
    };

    const merged = mergeSyncedSnapshotIntoAppState(base, remoteSnap);
    const bot = merged.nextState.coworkers.find((c) => c.id === "cw-custom-look");
    expect(bot?.customAvatarB64).toBe(sampleB64);

    const reExported = snapshotFromAppState(merged.nextState);
    const wire = reExported.coworkers.find((c) => c.id === "cw-custom-look");
    expect(wire?.custom_avatar_b64).toBe(sampleB64);
  });
});
