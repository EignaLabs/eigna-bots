import { AVATAR_CATALOG, type AvatarId } from "../data/avatarCatalog";
import {
  capDeletedBotTombstones,
  ensureOrchestratorBot,
  isImmutableOrchestratorBot,
  ORCHESTRATOR_BOT_ID,
  ORCHESTRATOR_BOT_NAME,
  reconcileStaleEignaModelPins,
  type AppState,
  type BotGroup,
  type BotHandoffEvent,
  type ChatMessage,
  type CloudVmPowerState,
  type ConversationSummary,
  type CoWorker,
  type CoWorkerModelChoice,
  type ReplyQuote,
  type SandboxRuntimeMode,
} from "./appState";
import { mergeWorkspaceDevices } from "./devices";
import { EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_VERSION } from "./eignaProtocol";
import { migrateLegacyRoutines, type RoutineSummary } from "./routines";
import {
  DEFAULT_REASONING_EFFORT,
  DEFAULT_SPEED_TIER,
  EIGNA_ORIGIN_HEADER,
  isReasoningEffort,
  isSpeedTier,
  type ReasoningEffort,
  type SpeedTier,
} from "./gatewayApi";

export const BOT_SYNC_PATH = "/v1/bots/sync";
export const BOT_SYNC_SCHEMA_V1 = "eigna_bots_sync_v1";
export const BOT_SYNC_MAGIC_BYTES = new Uint8Array([0x45, 0x47, 0x53, 0x31]); // "EGS1"
export const BOT_SYNC_NONCE_LEN = 12;
export const BOT_SYNC_TAG_LEN = 16;
export const BOT_SYNC_KDF_SALT_STR = "eigna.bots.sync.v1.aead";
export const BOT_SYNC_KDF_INFO_PREFIX_STR = "eigna.bots.sync.v1.key";
export const BOT_SYNC_MAX_CONFLICT_RETRIES = 2;
export const BOT_SYNC_MAX_CONVERSATIONS_WITH_MESSAGES = 32;
export const BOT_SYNC_MAX_MESSAGES_PER_CONVERSATION = 80;
export const BOT_SYNC_LIVE_POLL_INTERVAL_MS = 5_000;
export const EIGNA_ACCOUNT_ENGINE_ID = "eng-eigna-account";

const BOT_SYNC_MAX_MESSAGE_CONTENT_CHARS = 16_000;
const BOT_SYNC_MAX_THINKING_CHARS = 4_000;
const BOT_SYNC_MAX_CONVERSATIONS = 64;

const VALID_AVATAR_IDS = new Set<string>(AVATAR_CATALOG.map((item) => item.id));

/** Wire shape matching `desktop-gpui/src/api.rs` `CoWorker` (`snake_case` serde fields). */
export interface DesktopCoWorkerWire {
  id: string;
  name: string;
  role: string;
  status: string;
  responsibilities: string[];
  ownerless: boolean;
  outfit_id: string | null;
  custom_avatar_b64?: string | null;
  system_prompt: string | null;
  model_id: string | null;
  harness_id: string | null;
  reasoning_effort: ReasoningEffort;
  speed_tier: SpeedTier;
  runtime_mode: SandboxRuntimeMode;
  cloud_vm_state: CloudVmPowerState;
  host_device_id?: string | null;
  is_orchestrator: boolean;
  pinned: boolean;
  voice_id?: string | null;
  inherit_host_skills?: boolean;
}

/** Wire shape matching `desktop-gpui/src/api.rs` `BotGroup` (`camelCase`). */
export interface DesktopBotGroupWire {
  id: string;
  name: string;
  memberBotIds: string[];
  pinned: boolean;
  createdAt: string;
  activeConversationId?: string | null;
}

/** Wire shape matching `desktop-gpui/src/engines.rs` `AgentEngineBinding` (`camelCase`). */
export interface DesktopAgentEngineBindingWire {
  agentId: string;
  engineAccountId?: string | null;
  modelOverride?: string | null;
  reasoningEffort: ReasoningEffort;
  speedTier: SpeedTier;
  updatedAt?: string | null;
}

/** Wire shape matching `desktop-gpui/src/bot_sync.rs` `SyncedConversationSummary` (`camelCase`). */
export interface SyncedConversationSummaryWire {
  id: string;
  title: string;
  coworkerId: string;
  preview: string;
  updatedAt: string;
  groupId?: string | null;
}

/** Wire shape matching `desktop-gpui/src/api.rs` `ReplyQuote` (`snake_case`, tolerant on read). */
export interface DesktopReplyQuoteWire {
  message_id: string;
  sender_label: string;
  preview: string;
  snippet?: string;
  messageId?: string;
  senderLabel?: string;
}

/** Wire shape matching `desktop-gpui/src/bot_sync.rs` `SyncedChatMessage` (`camelCase`). */
export interface SyncedChatMessageWire {
  id: string;
  role: string;
  content: string;
  timestamp: string;
  senderBotId?: string;
  routingReceipt?: string;
  engineBadge?: string;
  engineLabel?: string;
  thinkingTrace?: string;
  reasoningContent?: string;
  replyTo?: DesktopReplyQuoteWire;
  handoffs?: BotHandoffEvent[];
}

/** Wire shape matching `desktop-gpui/src/routines.rs::RoutineSummary` (`camelCase`). */
export interface DesktopRoutineSummaryWire {
  id: string;
  agentId: string;
  botId?: string | null;
  groupId?: string | null;
  schedule: string;
  cron?: string | null;
  intervalMinutes?: number | null;
  timezone: string;
  instruction: string;
  title?: string | null;
  channel: {
    id: string;
    name?: string | null;
    title?: string | null;
    gone?: boolean;
  };
  enabled: boolean;
  nextRunAt: string;
  lastRun?: {
    status?: string | null;
    at?: string | null;
  } | null;
  lastRunEpochSecs?: number | null;
  lastSummary?: string | null;
}

/**
 * Strictly sanitized cross-device Bot, Group, Routine & Conversation snapshot sealed in `EGS1` AES-256-GCM.
 * Byte-for-byte wire compatible with `desktop-gpui/src/bot_sync.rs::BotSyncSnapshot`.
 */
export interface BotSyncSnapshot {
  schemaVersion: string;
  exportedAtEpoch: number;
  coworkers: DesktopCoWorkerWire[];
  groups: DesktopBotGroupWire[];
  coworkerEngineBindings: DesktopAgentEngineBindingWire[];
  conversations: SyncedConversationSummaryWire[];
  deletedBotIds: string[];
  deletedGroupIds: string[];
  routines?: DesktopRoutineSummaryWire[];
  deletedRoutineIds?: string[];
  messagesByConversation?: Record<string, SyncedChatMessageWire[]>;
}

export interface BotSyncAuth {
  sessionCookie?: string | null;
  apiKey?: string | null;
  delegationToken?: string | null;
}

export interface GetBotSyncResponse {
  object?: string;
  exists: boolean;
  revision: number;
  schema_version?: string | null;
  ciphertext_b64?: string | null;
  ciphertext_sha256?: string | null;
  updated_by_device_id?: string | null;
  updated_at?: string | null;
}

export interface PutBotSyncPayload {
  expected_revision: number;
  schema_version: string;
  ciphertext_b64: string;
  device_id?: string;
}

export interface PutBotSyncSaved {
  revision: number;
  schema_version?: string;
  ciphertext_sha256?: string;
  updated_by_device_id?: string;
  updated_at?: string;
}

export type PutBotSyncOutcome =
  | { kind: "saved"; saved: PutBotSyncSaved }
  | {
      kind: "conflict";
      exists: boolean;
      revision: number;
      ciphertext_b64: string | null;
    };

export interface BotSyncMergeReport {
  addedBots: number;
  updatedBots: number;
  removedBots: number;
  addedGroups: number;
  updatedGroups: number;
  removedGroups: number;
  addedRoutines: number;
  updatedRoutines: number;
  removedRoutines: number;
  addedMessages: number;
  updatedMessages: number;
  localHasExtraChanges: boolean;
}

export interface BotSyncReconcileOutcome {
  revision: number;
  remoteSnapshot: BotSyncSnapshot | null;
  pushed: boolean;
}

// ============================================================================
// Encoding Helpers
// ============================================================================

const utf8Encoder = new TextEncoder();
const utf8Decoder = new TextDecoder();

function utf8Bytes(str: string): Uint8Array<ArrayBuffer> {
  const encoded = utf8Encoder.encode(str);
  const out = new Uint8Array(new ArrayBuffer(encoded.byteLength));
  out.set(encoded);
  return out;
}

function concatBytes(...parts: ReadonlyArray<Uint8Array>): Uint8Array<ArrayBuffer> {
  let total = 0;
  for (const part of parts) {
    total += part.byteLength;
  }
  const out = new Uint8Array(new ArrayBuffer(total));
  let offset = 0;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.byteLength;
  }
  return out;
}

function copyToArrayBufferBytes(bytes: Uint8Array): Uint8Array<ArrayBuffer> {
  const out = new Uint8Array(new ArrayBuffer(bytes.byteLength));
  out.set(bytes);
  return out;
}

function bytesToBase64(bytes: Uint8Array): string {
  if (typeof Buffer !== "undefined") {
    return Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength).toString("base64");
  }
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    const slice = bytes.subarray(i, Math.min(i + chunk, bytes.length));
    for (let j = 0; j < slice.length; j += 1) {
      binary += String.fromCharCode(slice[j]);
    }
  }
  return globalThis.btoa(binary);
}

function base64ToBytes(raw: string): Uint8Array<ArrayBuffer> {
  const clean = raw.trim();
  if (!clean || clean.length % 4 === 1 || !/^[A-Za-z0-9+/]*={0,2}$/.test(clean)) {
    throw new Error("Invalid base64 bot sync ciphertext.");
  }
  if (typeof Buffer !== "undefined") {
    const buf = Buffer.from(clean, "base64");
    const out = new Uint8Array(new ArrayBuffer(buf.length));
    out.set(buf);
    return out;
  }
  const binary = globalThis.atob(clean);
  const out = new Uint8Array(new ArrayBuffer(binary.length));
  for (let i = 0; i < binary.length; i += 1) {
    out[i] = binary.charCodeAt(i);
  }
  return out;
}

// ============================================================================
// Pure-TS Fallback Crypto (FIPS 180-4 SHA-384 + RFC 5869 HKDF + FIPS 197/SP800-38D AES-256-GCM)
// Used only on RN Hermes runtimes lacking globalThis.crypto.subtle; WebCrypto is primary.
// ponytail: replace pure-TS fallback once Expo / RN ships native WebCrypto Subtle AES-GCM everywhere.
// ============================================================================

const SHA512_K_HI = new Uint32Array([
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
  0xca273ece, 0xd186b8c7, 0xeada7dd6, 0xf57d4f7f, 0x06f067aa, 0x0a637dc5, 0x113f9804, 0x1b710b35,
  0x28db77f5, 0x32caab7b, 0x3c9ebe0a, 0x431d67c4, 0x4cc5d4be, 0x597f299c, 0x5fcb6fab, 0x6c44198c,
]);

const SHA512_K_LO = new Uint32Array([
  0xd728ae22, 0x23ef65cd, 0xec4d3b2f, 0x8189dbbc, 0xf348b538, 0xb605d019, 0xaf194f9b, 0xda6d8118,
  0xa3030242, 0x45706fbe, 0x4ee4b28c, 0xd5ffb4e2, 0xf27b896f, 0x3b1696b1, 0x25c71235, 0xcf692694,
  0x9ef14ad2, 0x384f25e3, 0x8b8cd5b5, 0x77ac9c65, 0x592b0275, 0x6ea6e483, 0xbd41fbd4, 0x831153b5,
  0xee66dfab, 0x2db43210, 0x98fb213f, 0xbeef0ee4, 0x3da88fc2, 0x930aa725, 0xe003826f, 0x0a0e6e70,
  0x46d22ffc, 0x5c26c926, 0x5ac42aed, 0x9d95b3df, 0x8baf63de, 0x3c77b2a8, 0x47edaee6, 0x1482353b,
  0x4cf10364, 0xbc423001, 0xd0f89791, 0x0654be30, 0xd6ef5218, 0x5565a910, 0x5771202a, 0x32bbd1b8,
  0xb8d2d0c8, 0x5141ab53, 0xdf8eeb99, 0xe19b48a8, 0xc5c95a63, 0xe3418acb, 0x7763e373, 0xd6b2b8a3,
  0x5defb2fc, 0x43172f60, 0xa1f0ab72, 0x1a6439ec, 0x23631e28, 0xde82bde9, 0xb2c67915, 0xe372532b,
  0xea26619c, 0x21c0c207, 0xcde0eb1e, 0xee6ed178, 0x72176fba, 0xa2c898a6, 0xbef90dae, 0x131c471b,
  0x23047d84, 0x40c72493, 0x15c9bebc, 0x9c100d4c, 0xcb3e42b6, 0xfc657e2a, 0x3ad6faec, 0x4a475817,
]);

function sha384Pure(message: Uint8Array): Uint8Array<ArrayBuffer> {
  const hHi = new Uint32Array([
    0xcbbb9d5d, 0x629a292a, 0x9159015a, 0x152fecd8,
    0x67332667, 0x8eb44a87, 0xdb0c2e0d, 0x47b5481d,
  ]);
  const hLo = new Uint32Array([
    0xc1059ed8, 0x367cd507, 0x3070dd17, 0xf70e5939,
    0xffc00b31, 0x68581511, 0x64f98fa7, 0xbefa4fa4,
  ]);

  const bitLen = message.length * 8;
  const paddedLen = Math.ceil((message.length + 17) / 128) * 128;
  const buf = new Uint8Array(paddedLen);
  buf.set(message);
  buf[message.length] = 0x80;
  const view = new DataView(buf.buffer);
  const bitLenHi = Math.floor(bitLen / 0x100000000);
  const bitLenLo = bitLen >>> 0;
  view.setUint32(paddedLen - 8, bitLenHi, false);
  view.setUint32(paddedLen - 4, bitLenLo, false);

  const wHi = new Uint32Array(80);
  const wLo = new Uint32Array(80);

  for (let off = 0; off < paddedLen; off += 128) {
    for (let i = 0; i < 16; i += 1) {
      wHi[i] = view.getUint32(off + i * 8, false);
      wLo[i] = view.getUint32(off + i * 8 + 4, false);
    }
    for (let i = 16; i < 80; i += 1) {
      const aH = wHi[i - 15];
      const aL = wLo[i - 15];
      const s0H =
        ((aH >>> 1) | (aL << 31)) ^ ((aH >>> 8) | (aL << 24)) ^ (aH >>> 7);
      const s0L =
        ((aL >>> 1) | (aH << 31)) ^
        ((aL >>> 8) | (aH << 24)) ^
        ((aL >>> 7) | (aH << 25));

      const bH = wHi[i - 2];
      const bL = wLo[i - 2];
      const s1H =
        ((bH >>> 19) | (bL << 13)) ^ ((bL >>> 29) | (bH << 3)) ^ (bH >>> 6);
      const s1L =
        ((bL >>> 19) | (bH << 13)) ^
        ((bH >>> 29) | (bL << 3)) ^
        ((bL >>> 6) | (bH << 26));

      const loSum =
        (wLo[i - 16] >>> 0) + (s0L >>> 0) + (wLo[i - 7] >>> 0) + (s1L >>> 0);
      const carry = Math.floor(loSum / 0x100000000);
      wLo[i] = loSum >>> 0;
      wHi[i] =
        ((wHi[i - 16] >>> 0) +
          (s0H >>> 0) +
          (wHi[i - 7] >>> 0) +
          (s1H >>> 0) +
          carry) >>>
        0;
    }

    let aH = hHi[0], aL = hLo[0];
    let bH = hHi[1], bL = hLo[1];
    let cH = hHi[2], cL = hLo[2];
    let dH = hHi[3], dL = hLo[3];
    let eH = hHi[4], eL = hLo[4];
    let fH = hHi[5], fL = hLo[5];
    let gH = hHi[6], gL = hLo[6];
    let hhH = hHi[7], hhL = hLo[7];

    for (let i = 0; i < 80; i += 1) {
      const S1H =
        ((eH >>> 14) | (eL << 18)) ^
        ((eH >>> 18) | (eL << 14)) ^
        ((eL >>> 9) | (eH << 23));
      const S1L =
        ((eL >>> 14) | (eH << 18)) ^
        ((eL >>> 18) | (eH << 14)) ^
        ((eH >>> 9) | (eL << 23));
      const chH = (eH & fH) ^ (~eH & gH);
      const chL = (eL & fL) ^ (~eL & gL);

      const t1LoSum =
        (hhL >>> 0) + (S1L >>> 0) + (chL >>> 0) + (SHA512_K_LO[i] >>> 0) + (wLo[i] >>> 0);
      const t1Carry = Math.floor(t1LoSum / 0x100000000);
      const t1L = t1LoSum >>> 0;
      const t1H =
        ((hhH >>> 0) +
          (S1H >>> 0) +
          (chH >>> 0) +
          (SHA512_K_HI[i] >>> 0) +
          (wHi[i] >>> 0) +
          t1Carry) >>>
        0;

      const S0H =
        ((aH >>> 28) | (aL << 4)) ^
        ((aL >>> 2) | (aH << 30)) ^
        ((aL >>> 7) | (aH << 25));
      const S0L =
        ((aL >>> 28) | (aH << 4)) ^
        ((aH >>> 2) | (aL << 30)) ^
        ((aH >>> 7) | (aL << 25));
      const majH = (aH & bH) ^ (aH & cH) ^ (bH & cH);
      const majL = (aL & bL) ^ (aL & cL) ^ (bL & cL);

      const t2LoSum = (S0L >>> 0) + (majL >>> 0);
      const t2Carry = Math.floor(t2LoSum / 0x100000000);
      const t2L = t2LoSum >>> 0;
      const t2H = ((S0H >>> 0) + (majH >>> 0) + t2Carry) >>> 0;

      hhH = gH; hhL = gL;
      gH = fH; gL = fL;
      fH = eH; fL = eL;

      const eLoSum = (dL >>> 0) + t1L;
      eL = eLoSum >>> 0;
      eH = ((dH >>> 0) + t1H + Math.floor(eLoSum / 0x100000000)) >>> 0;

      dH = cH; dL = cL;
      cH = bH; cL = bL;
      bH = aH; bL = aL;

      const aLoSum = t1L + t2L;
      aL = aLoSum >>> 0;
      aH = (t1H + t2H + Math.floor(aLoSum / 0x100000000)) >>> 0;
    }

    const addH = (idx: number, xH: number, xL: number) => {
      const loSum = (hLo[idx] >>> 0) + (xL >>> 0);
      hLo[idx] = loSum >>> 0;
      hHi[idx] = ((hHi[idx] >>> 0) + (xH >>> 0) + Math.floor(loSum / 0x100000000)) >>> 0;
    };
    addH(0, aH, aL);
    addH(1, bH, bL);
    addH(2, cH, cL);
    addH(3, dH, dL);
    addH(4, eH, eL);
    addH(5, fH, fL);
    addH(6, gH, gL);
    addH(7, hhH, hhL);
  }

  const out = new Uint8Array(new ArrayBuffer(48));
  const outView = new DataView(out.buffer);
  for (let i = 0; i < 6; i += 1) {
    outView.setUint32(i * 8, hHi[i], false);
    outView.setUint32(i * 8 + 4, hLo[i], false);
  }
  return out;
}

function hmacSha384Pure(key: Uint8Array, data: Uint8Array): Uint8Array<ArrayBuffer> {
  const blockSize = 128;
  const k = key.length > blockSize ? sha384Pure(key) : key;
  const oPad = new Uint8Array(blockSize);
  const iPad = new Uint8Array(blockSize);
  oPad.fill(0x5c);
  iPad.fill(0x36);
  for (let i = 0; i < k.length; i += 1) {
    oPad[i] ^= k[i];
    iPad[i] ^= k[i];
  }
  const inner = sha384Pure(concatBytes(iPad, data));
  return sha384Pure(concatBytes(oPad, inner));
}

function hkdfSha384Pure(
  ikm: Uint8Array,
  salt: Uint8Array,
  info: Uint8Array,
  length: number
): Uint8Array<ArrayBuffer> {
  const prk = hmacSha384Pure(salt, ikm);
  const out = new Uint8Array(new ArrayBuffer(length));
  let prev: Uint8Array = new Uint8Array(0);
  let pos = 0;
  let counter = 1;
  while (pos < length) {
    const t = hmacSha384Pure(prk, concatBytes(prev, info, new Uint8Array([counter])));
    const take = Math.min(t.length, length - pos);
    out.set(t.subarray(0, take), pos);
    pos += take;
    prev = t;
    counter += 1;
  }
  return out;
}

const AES_SBOX = new Uint8Array([
  0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
  0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
  0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
  0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
  0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
  0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
  0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
  0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
  0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
  0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
  0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
  0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
  0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
  0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
  0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
  0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
]);

const AES_RCON = new Uint8Array([0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40]);

function xtime(b: number): number {
  return ((b << 1) ^ (b & 0x80 ? 0x1b : 0)) & 0xff;
}

function aes256ExpandKey(key: Uint8Array): Uint8Array {
  const rk = new Uint8Array(240);
  rk.set(key.subarray(0, 32), 0);
  let rconIdx = 0;
  for (let i = 32; i < 240; i += 4) {
    let t0 = rk[i - 4];
    let t1 = rk[i - 3];
    let t2 = rk[i - 2];
    let t3 = rk[i - 1];
    if (i % 32 === 0) {
      const tmp = t0;
      t0 = AES_SBOX[t1] ^ AES_RCON[rconIdx++];
      t1 = AES_SBOX[t2];
      t2 = AES_SBOX[t3];
      t3 = AES_SBOX[tmp];
    } else if (i % 32 === 16) {
      t0 = AES_SBOX[t0];
      t1 = AES_SBOX[t1];
      t2 = AES_SBOX[t2];
      t3 = AES_SBOX[t3];
    }
    rk[i] = rk[i - 32] ^ t0;
    rk[i + 1] = rk[i - 31] ^ t1;
    rk[i + 2] = rk[i - 30] ^ t2;
    rk[i + 3] = rk[i - 29] ^ t3;
  }
  return rk;
}

function aes256EncryptBlock(rk: Uint8Array, input: Uint8Array): Uint8Array {
  const s = new Uint8Array(16);
  for (let i = 0; i < 16; i += 1) {
    s[i] = input[i] ^ rk[i];
  }
  for (let round = 1; round <= 14; round += 1) {
    const b0 = AES_SBOX[s[0]], b1 = AES_SBOX[s[5]], b2 = AES_SBOX[s[10]], b3 = AES_SBOX[s[15]];
    const b4 = AES_SBOX[s[4]], b5 = AES_SBOX[s[9]], b6 = AES_SBOX[s[14]], b7 = AES_SBOX[s[3]];
    const b8 = AES_SBOX[s[8]], b9 = AES_SBOX[s[13]], b10 = AES_SBOX[s[2]], b11 = AES_SBOX[s[7]];
    const b12 = AES_SBOX[s[12]], b13 = AES_SBOX[s[1]], b14 = AES_SBOX[s[6]], b15 = AES_SBOX[s[11]];

    const rkOff = round * 16;
    if (round < 14) {
      const cols = [
        [b0, b1, b2, b3],
        [b4, b5, b6, b7],
        [b8, b9, b10, b11],
        [b12, b13, b14, b15],
      ];
      for (let c = 0; c < 4; c += 1) {
        const [a0, a1, a2, a3] = cols[c];
        const t = a0 ^ a1 ^ a2 ^ a3;
        s[c * 4] = a0 ^ t ^ xtime(a0 ^ a1) ^ rk[rkOff + c * 4];
        s[c * 4 + 1] = a1 ^ t ^ xtime(a1 ^ a2) ^ rk[rkOff + c * 4 + 1];
        s[c * 4 + 2] = a2 ^ t ^ xtime(a2 ^ a3) ^ rk[rkOff + c * 4 + 2];
        s[c * 4 + 3] = a3 ^ t ^ xtime(a3 ^ a0) ^ rk[rkOff + c * 4 + 3];
      }
    } else {
      const shifted = [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14, b15];
      for (let i = 0; i < 16; i += 1) {
        s[i] = shifted[i] ^ rk[rkOff + i];
      }
    }
  }
  return s;
}

function gf128Mul(x: Uint8Array, y: Uint8Array): Uint8Array<ArrayBuffer> {
  const z = new Uint8Array(new ArrayBuffer(16));
  const v = new Uint8Array(new ArrayBuffer(16));
  v.set(y.subarray(0, 16));
  for (let byteIdx = 0; byteIdx < 16; byteIdx += 1) {
    const xb = x[byteIdx];
    for (let bit = 7; bit >= 0; bit -= 1) {
      if ((xb >>> bit) & 1) {
        for (let i = 0; i < 16; i += 1) {
          z[i] ^= v[i];
        }
      }
      const lsb = v[15] & 1;
      for (let i = 15; i > 0; i -= 1) {
        v[i] = ((v[i] >>> 1) | ((v[i - 1] & 1) << 7)) & 0xff;
      }
      v[0] = (v[0] >>> 1) ^ (lsb ? 0xe1 : 0);
    }
  }
  return z;
}

function ghash(h: Uint8Array, aad: Uint8Array, ct: Uint8Array): Uint8Array {
  let y = new Uint8Array(16);
  const updatePadded = (data: Uint8Array) => {
    for (let off = 0; off < data.length; off += 16) {
      const end = Math.min(off + 16, data.length);
      for (let i = 0; i < end - off; i += 1) {
        y[i] ^= data[off + i];
      }
      y = gf128Mul(y, h);
    }
  };
  updatePadded(aad);
  updatePadded(ct);
  const lenBlock = new Uint8Array(16);
  const lenView = new DataView(lenBlock.buffer);
  const aadBits = aad.length * 8;
  const ctBits = ct.length * 8;
  lenView.setUint32(0, Math.floor(aadBits / 0x100000000), false);
  lenView.setUint32(4, aadBits >>> 0, false);
  lenView.setUint32(8, Math.floor(ctBits / 0x100000000), false);
  lenView.setUint32(12, ctBits >>> 0, false);
  for (let i = 0; i < 16; i += 1) {
    y[i] ^= lenBlock[i];
  }
  return gf128Mul(y, h);
}

function gcmCtrXor(rk: Uint8Array, j0: Uint8Array, input: Uint8Array): Uint8Array<ArrayBuffer> {
  const out = new Uint8Array(new ArrayBuffer(input.length));
  const counter = new Uint8Array(j0);
  const ctrView = new DataView(counter.buffer);
  let ctrVal = ctrView.getUint32(12, false);
  for (let off = 0; off < input.length; off += 16) {
    ctrVal = (ctrVal + 1) >>> 0;
    ctrView.setUint32(12, ctrVal, false);
    const ks = aes256EncryptBlock(rk, counter);
    const take = Math.min(16, input.length - off);
    for (let i = 0; i < take; i += 1) {
      out[off + i] = input[off + i] ^ ks[i];
    }
  }
  return out;
}

function aes256GcmSealPure(
  key: Uint8Array,
  nonce: Uint8Array,
  plaintext: Uint8Array,
  aad: Uint8Array
): Uint8Array<ArrayBuffer> {
  const rk = aes256ExpandKey(key);
  const h = aes256EncryptBlock(rk, new Uint8Array(16));
  const j0 = new Uint8Array(16);
  j0.set(nonce.subarray(0, 12), 0);
  j0[15] = 1;
  const ct = gcmCtrXor(rk, j0, plaintext);
  const s = ghash(h, aad, ct);
  const ej0 = aes256EncryptBlock(rk, j0);
  const tag = new Uint8Array(16);
  for (let i = 0; i < 16; i += 1) {
    tag[i] = s[i] ^ ej0[i];
  }
  return concatBytes(ct, tag);
}

function aes256GcmOpenPure(
  key: Uint8Array,
  nonce: Uint8Array,
  ciphertextWithTag: Uint8Array,
  aad: Uint8Array
): Uint8Array<ArrayBuffer> {
  if (ciphertextWithTag.length < BOT_SYNC_TAG_LEN) {
    throw new Error("Bot sync ciphertext is truncated.");
  }
  const ct = ciphertextWithTag.subarray(0, ciphertextWithTag.length - BOT_SYNC_TAG_LEN);
  const providedTag = ciphertextWithTag.subarray(ciphertextWithTag.length - BOT_SYNC_TAG_LEN);
  const rk = aes256ExpandKey(key);
  const h = aes256EncryptBlock(rk, new Uint8Array(16));
  const j0 = new Uint8Array(16);
  j0.set(nonce.subarray(0, 12), 0);
  j0[15] = 1;
  const s = ghash(h, aad, ct);
  const ej0 = aes256EncryptBlock(rk, j0);
  let diff = 0;
  for (let i = 0; i < 16; i += 1) {
    diff |= providedTag[i] ^ (s[i] ^ ej0[i]);
  }
  if (diff !== 0) {
    throw new Error("Failed authenticating/decrypting bot sync snapshot.");
  }
  return gcmCtrXor(rk, j0, ct);
}

async function generateNonceBytes(): Promise<Uint8Array<ArrayBuffer>> {
  const out = new Uint8Array(new ArrayBuffer(BOT_SYNC_NONCE_LEN));
  if (globalThis.crypto?.getRandomValues) {
    globalThis.crypto.getRandomValues(out);
    return out;
  }
  const ExpoCrypto = await import("expo-crypto");
  const raw = ExpoCrypto.getRandomBytes(BOT_SYNC_NONCE_LEN);
  out.set(raw.subarray(0, BOT_SYNC_NONCE_LEN));
  return out;
}

// ============================================================================
// EGS1 Identity, KDF & AEAD Framing (Byte-Compatible with desktop-gpui/src/bot_sync.rs)
// ============================================================================

export function normalizeSyncIdentity(
  orgId: string,
  email: string
): { orgNorm: string; emailNorm: string } {
  const orgNorm = (orgId ?? "").trim().toLowerCase();
  const emailNorm = (email ?? "").trim().toLowerCase();
  if (!orgNorm || !emailNorm) {
    throw new Error("Bot sync requires both signed-in org_id and account email.");
  }
  return { orgNorm, emailNorm };
}

export function botSyncAad(orgNorm: string, emailNorm: string): Uint8Array<ArrayBuffer> {
  return utf8Bytes(`eigna-bots-sync-v1:${orgNorm}:${emailNorm}`);
}

/**
 * Deterministically derives the 32-byte AES-256-GCM key via HKDF-SHA384 over
 * `(org_id.toLowerCase(), email.toLowerCase())` with salt `"eigna.bots.sync.v1.aead"`,
 * matching `desktop-gpui/src/bot_sync.rs::derive_bot_sync_key` byte-for-byte.
 */
// ponytail: deterministic account-scoped HKDF key for zero-friction cross-device symmetry;
// upgrade to WebAuthn Passkey PRF / iCloud Keychain hardware root once Passkey sync ships.
export async function deriveBotSyncKey(
  orgId: string,
  email: string
): Promise<Uint8Array<ArrayBuffer>> {
  const { orgNorm, emailNorm } = normalizeSyncIdentity(orgId, email);
  const salt = utf8Bytes(BOT_SYNC_KDF_SALT_STR);
  const orgBytes = utf8Bytes(orgNorm);
  const emailBytes = utf8Bytes(emailNorm);
  const ikm = concatBytes(orgBytes, new Uint8Array([0x00]), emailBytes);
  const info = concatBytes(utf8Bytes(BOT_SYNC_KDF_INFO_PREFIX_STR), orgBytes, emailBytes);

  if (globalThis.crypto?.subtle) {
    try {
      const baseKey = await globalThis.crypto.subtle.importKey(
        "raw",
        ikm,
        "HKDF",
        false,
        ["deriveBits"]
      );
      const bits = await globalThis.crypto.subtle.deriveBits(
        { name: "HKDF", hash: "SHA-384", salt, info },
        baseKey,
        256
      );
      return new Uint8Array(bits);
    } catch {
      // Fall through to pure-TS RFC 5869 HKDF-SHA384 if subtle lacks HKDF.
    }
  }
  return hkdfSha384Pure(ikm, salt, info, 32);
}

/**
 * Seals `snapshot` using an explicit 12-byte nonce (`b"EGS1" || nonce[12] || ct || tag[16]`).
 * Exported for deterministic golden vector verification against Desktop Rust.
 */
export async function sealBotSyncSnapshotWithNonce(
  orgId: string,
  email: string,
  snapshot: BotSyncSnapshot,
  nonceBytes: Uint8Array
): Promise<string> {
  if (nonceBytes.byteLength !== BOT_SYNC_NONCE_LEN) {
    throw new Error(`Bot sync nonce must be ${BOT_SYNC_NONCE_LEN} bytes.`);
  }
  const { orgNorm, emailNorm } = normalizeSyncIdentity(orgId, email);
  const keyBytes = await deriveBotSyncKey(orgNorm, emailNorm);
  const aadBytes = botSyncAad(orgNorm, emailNorm);
  const plaintext = utf8Bytes(JSON.stringify(snapshot));
  const nonce = copyToArrayBufferBytes(nonceBytes);

  let sealed: Uint8Array<ArrayBuffer>;
  if (globalThis.crypto?.subtle) {
    const aesKey = await globalThis.crypto.subtle.importKey(
      "raw",
      keyBytes,
      "AES-GCM",
      false,
      ["encrypt"]
    );
    const enc = await globalThis.crypto.subtle.encrypt(
      { name: "AES-GCM", iv: nonce, additionalData: aadBytes, tagLength: 128 },
      aesKey,
      plaintext
    );
    sealed = new Uint8Array(enc);
  } else {
    sealed = aes256GcmSealPure(keyBytes, nonce, plaintext, aadBytes);
  }

  const wire = concatBytes(BOT_SYNC_MAGIC_BYTES, nonce, sealed);
  return bytesToBase64(wire);
}

/**
 * Seals `snapshot` into base64-encoded binary AEAD ciphertext
 * (`b"EGS1" || nonce[12] || aes_256_gcm_ciphertext_with_tag`).
 */
export async function sealBotSyncSnapshot(
  orgId: string,
  email: string,
  snapshot: BotSyncSnapshot
): Promise<string> {
  const nonce = await generateNonceBytes();
  return sealBotSyncSnapshotWithNonce(orgId, email, snapshot, nonce);
}

/**
 * Decrypts and authenticates a base64-encoded `EGS1` bot sync ciphertext blob.
 */
export async function openBotSyncSnapshot(
  orgId: string,
  email: string,
  ciphertextB64: string
): Promise<BotSyncSnapshot> {
  const { orgNorm, emailNorm } = normalizeSyncIdentity(orgId, email);
  const wire = base64ToBytes(ciphertextB64);
  const minLen = BOT_SYNC_MAGIC_BYTES.length + BOT_SYNC_NONCE_LEN + BOT_SYNC_TAG_LEN;
  if (wire.length < minLen) {
    throw new Error("Bot sync ciphertext is truncated.");
  }
  for (let i = 0; i < BOT_SYNC_MAGIC_BYTES.length; i += 1) {
    if (wire[i] !== BOT_SYNC_MAGIC_BYTES[i]) {
      throw new Error("Unsupported bot sync ciphertext header.");
    }
  }

  const keyBytes = await deriveBotSyncKey(orgNorm, emailNorm);
  const aadBytes = botSyncAad(orgNorm, emailNorm);
  const nonce = copyToArrayBufferBytes(
    wire.subarray(BOT_SYNC_MAGIC_BYTES.length, BOT_SYNC_MAGIC_BYTES.length + BOT_SYNC_NONCE_LEN)
  );
  const ciphertextWithTag = copyToArrayBufferBytes(
    wire.subarray(BOT_SYNC_MAGIC_BYTES.length + BOT_SYNC_NONCE_LEN)
  );

  let plaintext: Uint8Array;
  if (globalThis.crypto?.subtle) {
    try {
      const aesKey = await globalThis.crypto.subtle.importKey(
        "raw",
        keyBytes,
        "AES-GCM",
        false,
        ["decrypt"]
      );
      const dec = await globalThis.crypto.subtle.decrypt(
        { name: "AES-GCM", iv: nonce, additionalData: aadBytes, tagLength: 128 },
        aesKey,
        ciphertextWithTag
      );
      plaintext = new Uint8Array(dec);
    } catch {
      throw new Error("Failed authenticating/decrypting bot sync snapshot.");
    }
  } else {
    plaintext = aes256GcmOpenPure(keyBytes, nonce, ciphertextWithTag, aadBytes);
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(utf8Decoder.decode(plaintext));
  } catch (err) {
    throw new Error(
      `Invalid JSON inside decrypted bot sync snapshot: ${
        err instanceof Error ? err.message : String(err)
      }`
    );
  }
  return normalizeDecodedSnapshot(parsed);
}

/** Internal pure-TS crypto exports solely for unit tests verifying Hermes fallback parity. */
export const _pureTsCryptoForTests = {
  sha384Pure,
  hkdfSha384Pure,
  aes256GcmSealPure,
  aes256GcmOpenPure,
};

// ============================================================================
// Path Scrubbing, Normalization & Snapshot Conversion
// ============================================================================

function isLocalFsToken(tok: string): boolean {
  const trimmed = tok.replace(/^[()[\]"'`]+|[()[\]"'`]+$/g, "");
  const isUnix =
    trimmed.startsWith("/Users/") ||
    trimmed.startsWith("/home/") ||
    trimmed.startsWith("/var/") ||
    trimmed.startsWith("/tmp/") ||
    trimmed.startsWith("~/");
  const isWin =
    trimmed.length >= 3 &&
    /^[A-Za-z]:[\\/]/.test(trimmed);
  return isUnix || isWin;
}

export function scrubLocalPaths(raw: string, maxChars: number): string {
  const tokens = (raw ?? "")
    .trim()
    .split(/\s+/)
    .filter(Boolean)
    .map((tok) => (isLocalFsToken(tok) ? "[local-file]" : tok));
  const joined = tokens.join(" ");
  const chars = Array.from(joined);
  if (chars.length > maxChars) {
    return `${chars.slice(0, Math.max(0, maxChars - 1)).join("")}…`;
  }
  return joined;
}

export function scrubLocalPathsPreservingLines(raw: string, maxChars: number): string {
  const outLines = (raw ?? "").split("\n").map((line) => {
    if (!line) return "";
    return line
      .split(" ")
      .map((part) => (isLocalFsToken(part) ? "[local-file]" : part))
      .join(" ");
  });
  const joined = outLines.join("\n");
  const chars = Array.from(joined);
  if (chars.length > maxChars) {
    return `${chars.slice(0, Math.max(0, maxChars - 1)).join("")}…`;
  }
  return joined;
}

function coerceAvatarId(raw?: string | null): AvatarId {
  const clean = (raw ?? "").trim();
  return VALID_AVATAR_IDS.has(clean) ? (clean as AvatarId) : "b01";
}

function coerceRuntimeMode(raw?: string | null): SandboxRuntimeMode {
  return raw === "eigna_cloud" ? "eigna_cloud" : "local_free";
}

function coerceCloudPowerState(raw?: string | null): CloudVmPowerState {
  if (
    raw === "local_only" ||
    raw === "awake" ||
    raw === "sleeping" ||
    raw === "upgrade_required"
  ) {
    return raw;
  }
  return "local_only";
}

function sanitizeSyncedCoworkerWire(cw: DesktopCoWorkerWire): DesktopCoWorkerWire {
  return {
    ...cw,
    status: cw.status === "working" ? "idle" : cw.status || "idle",
    responsibilities: Array.isArray(cw.responsibilities) ? [...cw.responsibilities] : [],
    ownerless: Boolean(cw.ownerless),
    outfit_id: cw.outfit_id ?? null,
    ...(cw.custom_avatar_b64 && cw.custom_avatar_b64.trim()
      ? { custom_avatar_b64: cw.custom_avatar_b64.trim() }
      : {}),
    system_prompt: cw.system_prompt ?? null,
    model_id: cw.model_id ?? null,
    harness_id: cw.harness_id ?? null,
    reasoning_effort: isReasoningEffort(cw.reasoning_effort)
      ? cw.reasoning_effort
      : DEFAULT_REASONING_EFFORT,
    speed_tier: isSpeedTier(cw.speed_tier) ? cw.speed_tier : DEFAULT_SPEED_TIER,
    runtime_mode: coerceRuntimeMode(cw.runtime_mode),
    cloud_vm_state: coerceCloudPowerState(cw.cloud_vm_state),
    ...(cw.host_device_id ? { host_device_id: cw.host_device_id } : {}),
    is_orchestrator: Boolean(cw.is_orchestrator),
    pinned: cw.pinned ?? true,
    ...(cw.voice_id && cw.voice_id.trim() ? { voice_id: cw.voice_id.trim() } : {}),
    inherit_host_skills: cw.inherit_host_skills ?? true,
  };
}

function sanitizeSyncedBindingWire(
  binding: DesktopAgentEngineBindingWire
): DesktopAgentEngineBindingWire | null {
  const rawEngine = binding.engineAccountId?.trim() || "";
  if (rawEngine && rawEngine !== EIGNA_ACCOUNT_ENGINE_ID) {
    return null;
  }
  const modelOverride = binding.modelOverride?.trim() || null;
  return {
    agentId: binding.agentId,
    engineAccountId: rawEngine ? EIGNA_ACCOUNT_ENGINE_ID : null,
    modelOverride,
    reasoningEffort: isReasoningEffort(binding.reasoningEffort)
      ? binding.reasoningEffort
      : DEFAULT_REASONING_EFFORT,
    speedTier: isSpeedTier(binding.speedTier) ? binding.speedTier : DEFAULT_SPEED_TIER,
    updatedAt: binding.updatedAt ?? null,
  };
}

function toSyncedChatMessageWire(msg: ChatMessage): SyncedChatMessageWire {
  const wire: SyncedChatMessageWire = {
    id: msg.id,
    role: msg.role,
    content: scrubLocalPathsPreservingLines(msg.content, BOT_SYNC_MAX_MESSAGE_CONTENT_CHARS),
    timestamp: msg.timestamp || "Now",
  };
  if (msg.senderBotId) wire.senderBotId = msg.senderBotId;
  if (msg.routingReceipt) wire.routingReceipt = scrubLocalPaths(msg.routingReceipt, 240);
  if (msg.engineLabel) wire.engineBadge = scrubLocalPaths(msg.engineLabel, 160);
  if (msg.reasoningContent) {
    wire.thinkingTrace = scrubLocalPathsPreservingLines(
      msg.reasoningContent,
      BOT_SYNC_MAX_THINKING_CHARS
    );
  }
  if (msg.replyTo) {
    wire.replyTo = {
      message_id: msg.replyTo.messageId,
      sender_label: msg.replyTo.senderLabel,
      preview: scrubLocalPaths(msg.replyTo.preview, 140),
    };
  }
  if (msg.handoffs && msg.handoffs.length > 0) {
    wire.handoffs = msg.handoffs.map((h) => ({
      ...h,
      summary: scrubLocalPaths(h.summary, 280),
    }));
  }
  return wire;
}

function fromSyncedChatMessageWire(wire: SyncedChatMessageWire): ChatMessage {
  const role: "user" | "assistant" = wire.role === "user" ? "user" : "assistant";
  const replyRaw = wire.replyTo;
  const replyTo: ReplyQuote | undefined = replyRaw
    ? {
        messageId: replyRaw.message_id ?? replyRaw.messageId ?? "",
        senderLabel: replyRaw.sender_label ?? replyRaw.senderLabel ?? "Bot",
        preview: replyRaw.preview ?? replyRaw.snippet ?? "",
      }
    : undefined;
  const engineLabel = wire.engineBadge ?? wire.engineLabel;
  const reasoningContent = wire.thinkingTrace ?? wire.reasoningContent;

  return {
    id: wire.id,
    role,
    content: wire.content ?? "",
    timestamp: wire.timestamp ?? "Now",
    ...(engineLabel ? { engineLabel } : {}),
    ...(wire.routingReceipt ? { routingReceipt: wire.routingReceipt } : {}),
    ...(reasoningContent ? { reasoningContent } : {}),
    ...(wire.handoffs && wire.handoffs.length > 0 ? { handoffs: wire.handoffs } : {}),
    ...(wire.senderBotId ? { senderBotId: wire.senderBotId } : {}),
    ...(replyTo && replyTo.messageId ? { replyTo } : {}),
  };
}

function normalizeDecodedSnapshot(raw: unknown): BotSyncSnapshot {
  if (!raw || typeof raw !== "object") {
    throw new Error("Decrypted bot sync snapshot is not an object.");
  }
  const obj = raw as Partial<BotSyncSnapshot>;
  const messagesRaw =
    obj.messagesByConversation && typeof obj.messagesByConversation === "object"
      ? obj.messagesByConversation
      : {};
  const messagesByConversation: Record<string, SyncedChatMessageWire[]> = {};
  for (const [convId, list] of Object.entries(messagesRaw)) {
    if (Array.isArray(list) && list.length > 0) {
      messagesByConversation[convId] = list.map((m) => ({
        id: String(m.id ?? ""),
        role: String(m.role ?? "assistant"),
        content: String(m.content ?? ""),
        timestamp: String(m.timestamp ?? "Now"),
        ...(m.senderBotId ? { senderBotId: m.senderBotId } : {}),
        ...(m.routingReceipt ? { routingReceipt: m.routingReceipt } : {}),
        ...(m.engineBadge || m.engineLabel
          ? { engineBadge: m.engineBadge ?? m.engineLabel }
          : {}),
        ...(m.thinkingTrace || m.reasoningContent
          ? { thinkingTrace: m.thinkingTrace ?? m.reasoningContent }
          : {}),
        ...(m.replyTo ? { replyTo: m.replyTo } : {}),
        ...(Array.isArray(m.handoffs) && m.handoffs.length > 0
          ? { handoffs: m.handoffs }
          : {}),
      }));
    }
  }

  const snap: BotSyncSnapshot = {
    schemaVersion: obj.schemaVersion || BOT_SYNC_SCHEMA_V1,
    exportedAtEpoch: typeof obj.exportedAtEpoch === "number" ? obj.exportedAtEpoch : 0,
    coworkers: Array.isArray(obj.coworkers)
      ? obj.coworkers.map(sanitizeSyncedCoworkerWire)
      : [],
    groups: Array.isArray(obj.groups) ? obj.groups.map((g) => ({ ...g })) : [],
    coworkerEngineBindings: Array.isArray(obj.coworkerEngineBindings)
      ? obj.coworkerEngineBindings
          .map(sanitizeSyncedBindingWire)
          .filter((b): b is DesktopAgentEngineBindingWire => Boolean(b))
      : [],
    conversations: Array.isArray(obj.conversations)
      ? obj.conversations.map((c) => ({
          id: c.id,
          title: c.title ?? "New conversation",
          coworkerId: c.coworkerId,
          preview: c.preview ?? "",
          updatedAt: c.updatedAt ?? "Now",
          ...(c.groupId ? { groupId: c.groupId } : {}),
        }))
      : [],
    deletedBotIds: Array.isArray(obj.deletedBotIds)
      ? obj.deletedBotIds.filter((id) => id && id !== "cw-general")
      : [],
    deletedGroupIds: Array.isArray(obj.deletedGroupIds)
      ? obj.deletedGroupIds.filter(Boolean)
      : [],
  };
  if (Array.isArray(obj.routines) && obj.routines.length > 0) {
    snap.routines = obj.routines.map(sanitizeSyncedRoutineWire);
  }
  if (Array.isArray(obj.deletedRoutineIds) && obj.deletedRoutineIds.length > 0) {
    snap.deletedRoutineIds = obj.deletedRoutineIds.filter(Boolean);
  }
  if (Object.keys(messagesByConversation).length > 0) {
    snap.messagesByConversation = messagesByConversation;
  }
  return snap;
}

function sanitizeSyncedRoutineWire(r: DesktopRoutineSummaryWire): DesktopRoutineSummaryWire {
  const groupId = r.groupId?.trim() || undefined;
  const botId = groupId ? undefined : (r.botId?.trim() || r.agentId?.trim() || ORCHESTRATOR_BOT_ID);
  return {
    id: String(r.id ?? ""),
    agentId: String(r.agentId ?? botId ?? ORCHESTRATOR_BOT_ID),
    ...(botId ? { botId } : {}),
    ...(groupId ? { groupId } : {}),
    schedule: String(r.schedule ?? "Scheduled"),
    ...(r.cron ? { cron: r.cron } : {}),
    ...(typeof r.intervalMinutes === "number" ? { intervalMinutes: r.intervalMinutes } : {}),
    timezone: String(r.timezone ?? "Local"),
    instruction: scrubLocalPaths(String(r.instruction ?? ""), 1000),
    ...(r.title ? { title: scrubLocalPaths(String(r.title), 120) } : {}),
    channel: {
      id: String(r.channel?.id ?? ""),
      ...(r.channel?.name ? { name: r.channel.name } : {}),
      ...(r.channel?.title ? { title: r.channel.title } : {}),
      gone: Boolean(r.channel?.gone),
    },
    enabled: r.enabled !== false,
    nextRunAt: String(r.nextRunAt ?? "Next scheduled slot"),
    ...(r.lastRun ? { lastRun: r.lastRun } : {}),
    ...(typeof r.lastRunEpochSecs === "number" ? { lastRunEpochSecs: r.lastRunEpochSecs } : {}),
    ...(r.lastSummary ? { lastSummary: scrubLocalPaths(String(r.lastSummary), 240) } : {}),
  };
}

function mobileRoutineToWire(r: RoutineSummary): DesktopRoutineSummaryWire {
  const groupId = r.groupId?.trim() || undefined;
  const botId = groupId ? undefined : (r.coworkerId?.trim() || ORCHESTRATOR_BOT_ID);
  return sanitizeSyncedRoutineWire({
    id: r.id,
    agentId: r.coworkerId || ORCHESTRATOR_BOT_ID,
    ...(botId ? { botId } : {}),
    ...(groupId ? { groupId } : {}),
    schedule: r.schedule,
    ...(r.cron ? { cron: r.cron } : {}),
    timezone: r.timezone || "Local",
    instruction: r.instruction,
    title: r.title,
    channel: {
      id: "",
      name: r.coworkerName,
      title: r.title,
      gone: false,
    },
    enabled: r.enabled,
    nextRunAt: r.nextRunAt || "Next scheduled slot",
    ...(r.lastRunAt || r.lastRunStatus
      ? { lastRun: { status: r.lastRunStatus ?? "ran", at: r.lastRunAt ?? null } }
      : {}),
    ...(typeof r.lastRunEpochSecs === "number" ? { lastRunEpochSecs: r.lastRunEpochSecs } : {}),
    ...(r.lastSummary ? { lastSummary: r.lastSummary } : {}),
  });
}

function wireRoutineToMobile(
  wire: DesktopRoutineSummaryWire,
  coworkers: readonly CoWorker[],
  groups: readonly BotGroup[]
): RoutineSummary {
  const groupId = wire.groupId?.trim() || null;
  const botId = groupId
    ? (wire.agentId?.trim() || ORCHESTRATOR_BOT_ID)
    : (wire.botId?.trim() || wire.agentId?.trim() || ORCHESTRATOR_BOT_ID);
  const groupName = groupId
    ? groups.find((g) => g.id === groupId)?.name ?? wire.channel?.name ?? "Group"
    : null;
  const botName =
    coworkers.find((c) => c.id === botId)?.name ?? wire.channel?.name ?? ORCHESTRATOR_BOT_NAME;
  return {
    id: wire.id,
    coworkerId: botId,
    coworkerName: groupName ?? botName,
    ...(groupId ? { groupId } : {}),
    title: wire.title?.trim() || wire.instruction.slice(0, 52),
    instruction: wire.instruction,
    schedule: wire.schedule,
    ...(wire.cron ? { cron: wire.cron } : {}),
    timezone: wire.timezone || "Local",
    enabled: wire.enabled !== false,
    nextRunAt: wire.nextRunAt || "Next scheduled slot",
    ...(wire.lastRun?.at ? { lastRunAt: wire.lastRun.at } : {}),
    ...(wire.lastRun?.status ? { lastRunStatus: wire.lastRun.status } : {}),
    ...(typeof wire.lastRunEpochSecs === "number"
      ? { lastRunEpochSecs: wire.lastRunEpochSecs }
      : {}),
    ...(wire.lastSummary ? { lastSummary: wire.lastSummary } : {}),
  };
}

function mobileCoworkerToWire(cw: CoWorker): DesktopCoWorkerWire {
  const modelId =
    cw.modelChoice.kind === "eigna" ? cw.modelChoice.modelId : null;
  const isOrchestrator = isImmutableOrchestratorBot(cw);
  const wire: DesktopCoWorkerWire = {
    id: cw.id,
    name: isOrchestrator ? ORCHESTRATOR_BOT_NAME : cw.name,
    role: cw.role,
    status: "idle",
    responsibilities: cw.summary.trim() ? [cw.summary.trim()] : [],
    ownerless: false,
    outfit_id: cw.outfitId,
    ...(cw.customAvatarB64 && cw.customAvatarB64.trim()
      ? { custom_avatar_b64: cw.customAvatarB64.trim() }
      : {}),
    system_prompt: cw.systemPrompt || null,
    model_id: modelId,
    harness_id: null,
    reasoning_effort: cw.reasoningEffort || DEFAULT_REASONING_EFFORT,
    speed_tier: cw.speedTier ?? DEFAULT_SPEED_TIER,
    runtime_mode: cw.runtimeMode,
    cloud_vm_state: cw.cloudVmState,
    ...(cw.hostDeviceId ? { host_device_id: cw.hostDeviceId } : {}),
    is_orchestrator: isOrchestrator,
    pinned: isOrchestrator ? true : (cw.pinned ?? true),
    ...(cw.voiceId && cw.voiceId.trim() ? { voice_id: cw.voiceId.trim() } : {}),
    inherit_host_skills: cw.inheritHostSkills ?? true,
  };
  return wire;
}

function wireCoworkerToMobile(
  wire: DesktopCoWorkerWire,
  binding?: DesktopAgentEngineBindingWire
): CoWorker {
  const isOrchestrator = Boolean(wire.is_orchestrator) || wire.id === ORCHESTRATOR_BOT_ID;
  const resolvedName = isOrchestrator ? ORCHESTRATOR_BOT_NAME : wire.name || "Bot";
  const boundModel = binding?.modelOverride?.trim() || wire.model_id?.trim() || null;
  const modelChoice: CoWorkerModelChoice = boundModel
    ? { kind: "eigna", modelId: boundModel }
    : { kind: "auto" };
  const summary =
    wire.responsibilities?.find((line) => line.trim().length > 0)?.trim() ||
    `${wire.role || "Workspace"} specialist.`;
  const effort = isReasoningEffort(binding?.reasoningEffort ?? wire.reasoning_effort)
    ? (binding?.reasoningEffort ?? wire.reasoning_effort)
    : DEFAULT_REASONING_EFFORT;
  const speedTier = isSpeedTier(binding?.speedTier ?? wire.speed_tier)
    ? (binding?.speedTier ?? wire.speed_tier)
    : DEFAULT_SPEED_TIER;

  return {
    id: wire.id,
    name: resolvedName,
    role: wire.role || "Assistant",
    summary,
    outfitId: coerceAvatarId(wire.outfit_id),
    ...(wire.custom_avatar_b64 && wire.custom_avatar_b64.trim()
      ? { customAvatarB64: wire.custom_avatar_b64.trim() }
      : {}),
    systemPrompt:
      wire.system_prompt?.trim() ||
      `You are ${resolvedName}, focused on ${wire.role || "workspace tasks"}.`,
    modelChoice,
    reasoningEffort: effort === "none" ? "low" : effort,
    speedTier,
    runtimeMode: coerceRuntimeMode(wire.runtime_mode),
    cloudVmState: coerceCloudPowerState(wire.cloud_vm_state),
    hostDeviceId: wire.host_device_id ?? null,
    isOrchestrator,
    pinned: isOrchestrator ? true : (wire.pinned ?? true),
    ...(wire.voice_id && wire.voice_id.trim() ? { voiceId: wire.voice_id.trim() } : {}),
    inheritHostSkills: wire.inherit_host_skills ?? true,
  };
}

/**
 * Captures a strictly sanitized zero-secret snapshot of Bots, Groups, Eigna model pins,
 * conversation headers, and bounded scrubbed conversation messages from Mobile `AppState`.
 */
export function snapshotFromAppState(state: AppState): BotSyncSnapshot {
  const coworkers = state.coworkers.map(mobileCoworkerToWire);
  const groups: DesktopBotGroupWire[] = state.groups.map((g) => ({
    id: g.id,
    name: g.name,
    memberBotIds: [...g.memberBotIds],
    pinned: g.pinned,
    createdAt: g.createdAt,
    ...(g.activeConversationId ? { activeConversationId: g.activeConversationId } : {}),
  }));

  const coworkerEngineBindings: DesktopAgentEngineBindingWire[] = [];
  for (const cw of state.coworkers) {
    if (cw.modelChoice.kind === "eigna") {
      coworkerEngineBindings.push({
        agentId: cw.id,
        engineAccountId: EIGNA_ACCOUNT_ENGINE_ID,
        modelOverride: cw.modelChoice.modelId,
        reasoningEffort: cw.reasoningEffort || DEFAULT_REASONING_EFFORT,
        speedTier: cw.speedTier ?? DEFAULT_SPEED_TIER,
        updatedAt: null,
      });
    } else if (cw.modelChoice.kind === "auto") {
      coworkerEngineBindings.push({
        agentId: cw.id,
        engineAccountId: null,
        modelOverride: null,
        reasoningEffort: cw.reasoningEffort || DEFAULT_REASONING_EFFORT,
        speedTier: cw.speedTier ?? DEFAULT_SPEED_TIER,
        updatedAt: null,
      });
    }
  }

  const conversations: SyncedConversationSummaryWire[] = state.conversations
    .slice(0, BOT_SYNC_MAX_CONVERSATIONS)
    .map((c) => ({
      id: c.id,
      title: scrubLocalPaths(c.title, 120),
      coworkerId: c.coworkerId,
      preview: scrubLocalPaths(c.preview, 140),
      updatedAt: c.updatedAt,
      ...(c.groupId ? { groupId: c.groupId } : {}),
    }));

  const deletedBotIds = Array.from(
    new Set((state.deletedBotIds ?? []).filter((id) => id && id !== "cw-general"))
  ).sort();
  const deletedGroupIds = Array.from(
    new Set((state.deletedGroupIds ?? []).filter(Boolean))
  ).sort();
  const routines = (state.routines ?? []).slice(0, 64).map(mobileRoutineToWire);
  const deletedRoutineIds = Array.from(
    new Set((state.deletedRoutineIds ?? []).filter(Boolean))
  )
    .sort()
    .slice(-128);

  const messagesByConversation: Record<string, SyncedChatMessageWire[]> = {};
  for (const conv of conversations.slice(0, BOT_SYNC_MAX_CONVERSATIONS_WITH_MESSAGES)) {
    const msgs = state.messagesByConversation[conv.id];
    if (!msgs || msgs.length === 0) continue;
    const recent = msgs.slice(-BOT_SYNC_MAX_MESSAGES_PER_CONVERSATION);
    const synced = recent.map(toSyncedChatMessageWire);
    if (synced.length > 0) {
      messagesByConversation[conv.id] = synced;
    }
  }

  const snapshot: BotSyncSnapshot = {
    schemaVersion: BOT_SYNC_SCHEMA_V1,
    exportedAtEpoch: Math.floor(Date.now() / 1000),
    coworkers,
    groups,
    coworkerEngineBindings,
    conversations,
    deletedBotIds,
    deletedGroupIds,
  };
  if (routines.length > 0) {
    snapshot.routines = routines;
  }
  if (deletedRoutineIds.length > 0) {
    snapshot.deletedRoutineIds = deletedRoutineIds;
  }
  if (Object.keys(messagesByConversation).length > 0) {
    snapshot.messagesByConversation = messagesByConversation;
  }
  return snapshot;
}

export function snapshotsSemanticallyEqual(
  a: BotSyncSnapshot,
  b: BotSyncSnapshot
): boolean {
  return (
    JSON.stringify({
      coworkers: a.coworkers,
      groups: a.groups,
      coworkerEngineBindings: a.coworkerEngineBindings,
      conversations: a.conversations,
      deletedBotIds: a.deletedBotIds,
      deletedGroupIds: a.deletedGroupIds,
      routines: a.routines ?? [],
      deletedRoutineIds: a.deletedRoutineIds ?? [],
      messagesByConversation: a.messagesByConversation ?? {},
    }) ===
    JSON.stringify({
      coworkers: b.coworkers,
      groups: b.groups,
      coworkerEngineBindings: b.coworkerEngineBindings,
      conversations: b.conversations,
      deletedBotIds: b.deletedBotIds,
      deletedGroupIds: b.deletedGroupIds,
      routines: b.routines ?? [],
      deletedRoutineIds: b.deletedRoutineIds ?? [],
      messagesByConversation: b.messagesByConversation ?? {},
    })
  );
}

// ============================================================================
// Deterministic Message & Snapshot Merging
// ============================================================================

function messageRichnessScore(msg: SyncedChatMessageWire): number {
  return (
    (msg.content?.length ?? 0) +
    (msg.handoffs?.length ?? 0) * 64 +
    (msg.thinkingTrace?.length ?? msg.reasoningContent?.length ?? 0) +
    (msg.routingReceipt ? 8 : 0)
  );
}

function isSameLogicalMessage(
  a: SyncedChatMessageWire,
  b: SyncedChatMessageWire
): boolean {
  if (a.role !== b.role) return false;
  if (a.content === b.content) return true;
  const aTrim = (a.content ?? "").trim();
  const bTrim = (b.content ?? "").trim();
  return (
    !aTrim || !bTrim || aTrim.startsWith(bTrim) || bTrim.startsWith(aTrim)
  );
}

function deterministicCollisionSuffix(msg: SyncedChatMessageWire): string {
  const hash = sha384Pure(utf8Bytes(`${msg.role}:${msg.content}:${msg.timestamp}`));
  return Array.from(hash.subarray(0, 4))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

export function mergeSyncedMessageLists(
  primary: readonly SyncedChatMessageWire[],
  secondary: readonly SyncedChatMessageWire[],
  preferPrimaryOnConflict: boolean
): SyncedChatMessageWire[] {
  const merged: SyncedChatMessageWire[] = primary.map((m) => ({ ...m }));
  const idToIdx = new Map<string, number>();
  merged.forEach((m, idx) => idToIdx.set(m.id, idx));

  for (const incoming of secondary) {
    const existingIdx = idToIdx.get(incoming.id);
    if (existingIdx !== undefined) {
      const existing = merged[existingIdx];
      if (isSameLogicalMessage(existing, incoming)) {
        const incomingRich = messageRichnessScore(incoming);
        const existingRich = messageRichnessScore(existing);
        const incomingWins =
          incomingRich > existingRich ||
          (!preferPrimaryOnConflict &&
            incomingRich === existingRich &&
            JSON.stringify(existing) !== JSON.stringify(incoming));
        if (incomingWins) {
          merged[existingIdx] = { ...incoming };
        }
      } else {
        const suffix = deterministicCollisionSuffix(incoming);
        const distinctId = `${incoming.id}-sync-${suffix}`;
        if (!idToIdx.has(distinctId)) {
          idToIdx.set(distinctId, merged.length);
          merged.push({ ...incoming, id: distinctId });
        }
      }
    } else {
      idToIdx.set(incoming.id, merged.length);
      merged.push({ ...incoming });
    }
  }

  if (merged.length > BOT_SYNC_MAX_MESSAGES_PER_CONVERSATION) {
    return merged.slice(merged.length - BOT_SYNC_MAX_MESSAGES_PER_CONVERSATION);
  }
  return merged;
}

/**
 * Union-merges two `BotSyncSnapshot`s cleanly without dropping Bots, Groups, or conversation turns.
 */
export function mergeBotSyncSnapshots(
  primary: BotSyncSnapshot,
  secondary: BotSyncSnapshot,
  preferPrimaryOnConflict: boolean
): BotSyncSnapshot {
  const deletedBots = new Set<string>(
    [...primary.deletedBotIds, ...secondary.deletedBotIds].filter(
      (id) => id && id !== "cw-general"
    )
  );
  const deletedGroups = new Set<string>(
    [...primary.deletedGroupIds, ...secondary.deletedGroupIds].filter(Boolean)
  );
  const deletedRoutines = new Set<string>(
    [...(primary.deletedRoutineIds ?? []), ...(secondary.deletedRoutineIds ?? [])].filter(Boolean)
  );

  const mergedBots: DesktopCoWorkerWire[] = [];
  const botIdx = new Map<string, number>();
  for (const cw of primary.coworkers) {
    if (deletedBots.has(cw.id)) continue;
    botIdx.set(cw.id, mergedBots.length);
    mergedBots.push(sanitizeSyncedCoworkerWire(cw));
  }
  for (const cw of secondary.coworkers) {
    if (deletedBots.has(cw.id)) continue;
    const idx = botIdx.get(cw.id);
    if (idx !== undefined) {
      if (!preferPrimaryOnConflict) {
        mergedBots[idx] = sanitizeSyncedCoworkerWire(cw);
      }
    } else {
      botIdx.set(cw.id, mergedBots.length);
      mergedBots.push(sanitizeSyncedCoworkerWire(cw));
    }
  }

  const mergedGroups: DesktopBotGroupWire[] = [];
  const groupIdx = new Map<string, number>();
  for (const g of primary.groups) {
    if (deletedGroups.has(g.id)) continue;
    groupIdx.set(g.id, mergedGroups.length);
    mergedGroups.push({ ...g, memberBotIds: [...g.memberBotIds] });
  }
  for (const g of secondary.groups) {
    if (deletedGroups.has(g.id)) continue;
    const idx = groupIdx.get(g.id);
    if (idx !== undefined) {
      if (!preferPrimaryOnConflict) {
        mergedGroups[idx] = { ...g, memberBotIds: [...g.memberBotIds] };
      }
    } else {
      groupIdx.set(g.id, mergedGroups.length);
      mergedGroups.push({ ...g, memberBotIds: [...g.memberBotIds] });
    }
  }

  const mergedBindings: DesktopAgentEngineBindingWire[] = [];
  const bindingIdx = new Map<string, number>();
  for (const b of primary.coworkerEngineBindings) {
    if (deletedBots.has(b.agentId)) continue;
    const clean = sanitizeSyncedBindingWire(b);
    if (!clean) continue;
    bindingIdx.set(clean.agentId, mergedBindings.length);
    mergedBindings.push(clean);
  }
  for (const b of secondary.coworkerEngineBindings) {
    if (deletedBots.has(b.agentId)) continue;
    const clean = sanitizeSyncedBindingWire(b);
    if (!clean) continue;
    const idx = bindingIdx.get(clean.agentId);
    if (idx !== undefined) {
      if (!preferPrimaryOnConflict) {
        mergedBindings[idx] = clean;
      }
    } else {
      bindingIdx.set(clean.agentId, mergedBindings.length);
      mergedBindings.push(clean);
    }
  }

  const mergedConvs: SyncedConversationSummaryWire[] = [];
  const convIdx = new Map<string, number>();
  const pushConv = (c: SyncedConversationSummaryWire, fromSecondary: boolean) => {
    if (deletedBots.has(c.coworkerId)) return;
    if (c.groupId && deletedGroups.has(c.groupId)) return;
    const idx = convIdx.get(c.id);
    if (idx !== undefined) {
      if (fromSecondary && !preferPrimaryOnConflict) {
        mergedConvs[idx] = { ...c };
      }
    } else if (mergedConvs.length < BOT_SYNC_MAX_CONVERSATIONS) {
      convIdx.set(c.id, mergedConvs.length);
      mergedConvs.push({ ...c });
    }
  };
  primary.conversations.forEach((c) => pushConv(c, false));
  secondary.conversations.forEach((c) => pushConv(c, true));

  const activeConvIds = new Set(
    mergedConvs.slice(0, BOT_SYNC_MAX_CONVERSATIONS_WITH_MESSAGES).map((c) => c.id)
  );
  const pMsgs = primary.messagesByConversation ?? {};
  const sMsgs = secondary.messagesByConversation ?? {};
  const allMsgConvIds = Array.from(
    new Set([...Object.keys(pMsgs), ...Object.keys(sMsgs)])
  ).sort();
  const mergedMessages: Record<string, SyncedChatMessageWire[]> = {};
  for (const convId of allMsgConvIds) {
    if (activeConvIds.size > 0 && !activeConvIds.has(convId)) continue;
    if (Object.keys(mergedMessages).length >= BOT_SYNC_MAX_CONVERSATIONS_WITH_MESSAGES) {
      break;
    }
    const combined = mergeSyncedMessageLists(
      pMsgs[convId] ?? [],
      sMsgs[convId] ?? [],
      preferPrimaryOnConflict
    );
    if (combined.length > 0) {
      mergedMessages[convId] = combined;
    }
  }

  const mergedRoutines: DesktopRoutineSummaryWire[] = [];
  const routineIdx = new Map<string, number>();
  const pushRoutine = (r: DesktopRoutineSummaryWire, fromSecondary: boolean) => {
    if (!r.id || deletedRoutines.has(r.id)) return;
    if (r.groupId && deletedGroups.has(r.groupId)) return;
    if (!r.groupId && deletedBots.has(r.botId || r.agentId)) return;
    const clean = sanitizeSyncedRoutineWire(r);
    const idx = routineIdx.get(clean.id);
    if (idx !== undefined) {
      const incomingNewer =
        (clean.lastRunEpochSecs ?? 0) > (mergedRoutines[idx].lastRunEpochSecs ?? 0);
      if ((fromSecondary && !preferPrimaryOnConflict) || incomingNewer) {
        mergedRoutines[idx] = clean;
      }
    } else if (mergedRoutines.length < 64) {
      routineIdx.set(clean.id, mergedRoutines.length);
      mergedRoutines.push(clean);
    }
  };
  (primary.routines ?? []).forEach((r) => pushRoutine(r, false));
  (secondary.routines ?? []).forEach((r) => pushRoutine(r, true));

  const deletedRoutineIdsArr = Array.from(deletedRoutines).sort().slice(-128);

  const result: BotSyncSnapshot = {
    schemaVersion: BOT_SYNC_SCHEMA_V1,
    exportedAtEpoch: Math.floor(Date.now() / 1000),
    coworkers: mergedBots,
    groups: mergedGroups,
    coworkerEngineBindings: mergedBindings,
    conversations: mergedConvs,
    deletedBotIds: capDeletedBotTombstones(Array.from(deletedBots)).sort(),
    deletedGroupIds: Array.from(deletedGroups).sort(),
  };
  if (mergedRoutines.length > 0) {
    result.routines = mergedRoutines;
  }
  if (deletedRoutineIdsArr.length > 0) {
    result.deletedRoutineIds = deletedRoutineIdsArr;
  }
  if (Object.keys(mergedMessages).length > 0) {
    result.messagesByConversation = mergedMessages;
  }
  return result;
}

/**
 * Deterministically merges a decrypted remote `BotSyncSnapshot` into Mobile `AppState`,
 * preserving local media attachments & active thread state while importing Bots, Groups,
 * host device/Cloud VM placements, conversations, and messages from MacBook Pro / Air.
 */
export function mergeSyncedSnapshotIntoAppState(
  state: AppState,
  remote: BotSyncSnapshot
): { nextState: AppState; report: BotSyncMergeReport } {
  const report: BotSyncMergeReport = {
    addedBots: 0,
    updatedBots: 0,
    removedBots: 0,
    addedGroups: 0,
    updatedGroups: 0,
    removedGroups: 0,
    addedRoutines: 0,
    updatedRoutines: 0,
    removedRoutines: 0,
    addedMessages: 0,
    updatedMessages: 0,
    localHasExtraChanges: false,
  };

  const localBefore = snapshotFromAppState(state);
  const remoteDeletedBots = new Set(
    remote.deletedBotIds.filter((id) => id && id !== "cw-general")
  );
  const localDeletedBots = new Set(
    (state.deletedBotIds ?? []).filter((id) => id && id !== "cw-general")
  );
  const remoteDeletedGroups = new Set(remote.deletedGroupIds.filter(Boolean));
  const localDeletedGroups = new Set((state.deletedGroupIds ?? []).filter(Boolean));
  const remoteDeletedRoutines = new Set((remote.deletedRoutineIds ?? []).filter(Boolean));
  const localDeletedRoutines = new Set((state.deletedRoutineIds ?? []).filter(Boolean));

  const deletedBotIds = capDeletedBotTombstones([
    ...localDeletedBots,
    ...remoteDeletedBots,
  ]).sort();
  const deletedGroupIds = Array.from(
    new Set([...localDeletedGroups, ...remoteDeletedGroups])
  ).sort();
  const deletedRoutineIds = Array.from(
    new Set([...localDeletedRoutines, ...remoteDeletedRoutines])
  )
    .sort()
    .slice(-128);
  const allDeletedBots = new Set(deletedBotIds);

  const bindingsByBotId = new Map<string, DesktopAgentEngineBindingWire>();
  for (const b of remote.coworkerEngineBindings) {
    const clean = sanitizeSyncedBindingWire(b);
    if (clean && !allDeletedBots.has(clean.agentId)) bindingsByBotId.set(clean.agentId, clean);
  }

  // Propagate remote tombstones (never deleting Orchestrator Bot).
  let nextCoworkers = state.coworkers.filter(
    (cw) => isImmutableOrchestratorBot(cw) || !remoteDeletedBots.has(cw.id)
  );
  report.removedBots = state.coworkers.length - nextCoworkers.length;

  let nextGroups = state.groups
    .filter((g) => !remoteDeletedGroups.has(g.id))
    .map((g) => ({
      ...g,
      memberBotIds: g.memberBotIds.filter((id) => !allDeletedBots.has(id)),
    }));
  report.removedGroups = state.groups.length - nextGroups.length;

  const removedConvIds = new Set(
    state.conversations
      .filter((c) => !c.groupId && allDeletedBots.has(c.coworkerId))
      .map((c) => c.id)
  );
  const nextConversations: ConversationSummary[] = state.conversations
    .filter((c) => !removedConvIds.has(c.id))
    .map((c) => ({ ...c }));
  const nextMessages: Record<string, ChatMessage[]> = {};
  for (const [cid, list] of Object.entries(state.messagesByConversation)) {
    if (removedConvIds.has(cid)) continue;
    nextMessages[cid] = list.map((m) => ({ ...m }));
  }
  const nextCloudVmsByBotId = { ...state.cloudVmsByBotId };
  for (const deletedId of allDeletedBots) {
    delete nextCloudVmsByBotId[deletedId];
  }

  // Union-merge Bots.
  for (const remoteCw of remote.coworkers) {
    const remoteImmutable =
      Boolean(remoteCw.is_orchestrator) || remoteCw.id === ORCHESTRATOR_BOT_ID;
    if (
      !remoteImmutable &&
      (localDeletedBots.has(remoteCw.id) || remoteDeletedBots.has(remoteCw.id))
    ) {
      continue;
    }
    const remoteBinding = bindingsByBotId.get(remoteCw.id);
    const converted = wireCoworkerToMobile(remoteCw, remoteBinding);
    const existingIdx = nextCoworkers.findIndex((c) => c.id === remoteCw.id);
    if (existingIdx >= 0) {
      const localCw = nextCoworkers[existingIdx];
      const immutable = isImmutableOrchestratorBot(localCw);
      // Preserve device-local third-party harness choice if already configured locally.
      const nextModelChoice: CoWorkerModelChoice =
        localCw.modelChoice.kind === "harness"
          ? localCw.modelChoice
          : converted.modelChoice;
      const updated: CoWorker = {
        ...localCw,
        name: immutable ? ORCHESTRATOR_BOT_NAME : converted.name,
        isOrchestrator: immutable ? true : converted.isOrchestrator,
        role: converted.role,
        summary: converted.summary || localCw.summary,
        outfitId: converted.outfitId,
        customAvatarB64:
          remoteCw.custom_avatar_b64 !== undefined
            ? remoteCw.custom_avatar_b64?.trim() || null
            : localCw.customAvatarB64 ?? null,
        systemPrompt: remoteCw.system_prompt?.trim()
          ? converted.systemPrompt
          : localCw.systemPrompt,
        modelChoice: nextModelChoice,
        reasoningEffort: converted.reasoningEffort,
        speedTier: converted.speedTier,
        runtimeMode: converted.runtimeMode,
        cloudVmState: converted.cloudVmState,
        hostDeviceId:
          remoteCw.host_device_id !== undefined
            ? remoteCw.host_device_id
            : localCw.hostDeviceId,
        pinned: immutable ? true : converted.pinned,
        voiceId:
          remoteCw.voice_id !== undefined
            ? remoteCw.voice_id?.trim() || null
            : localCw.voiceId ?? null,
        inheritHostSkills:
          remoteCw.inherit_host_skills !== undefined
            ? Boolean(remoteCw.inherit_host_skills)
            : localCw.inheritHostSkills ?? true,
      };
      if (JSON.stringify(updated) !== JSON.stringify(localCw)) {
        nextCoworkers[existingIdx] = updated;
        report.updatedBots += 1;
      }
    } else {
      nextCoworkers.push(converted);
      report.addedBots += 1;
      const hasConv = nextConversations.some(
        (c) => c.coworkerId === converted.id && !c.groupId
      );
      if (!hasConv) {
        const rc = remote.conversations.find(
          (c) => c.coworkerId === converted.id && !c.groupId
        );
        if (rc) {
          const convId = nextConversations.some((c) => c.id === rc.id)
            ? `${rc.id}-synced`
            : rc.id;
          nextConversations.push({
            id: convId,
            title: rc.title || "New conversation",
            coworkerId: converted.id,
            preview: rc.preview || "Synced across your devices.",
            updatedAt: rc.updatedAt || "Now",
            hasUnread: false,
          });
          if (!nextMessages[convId]) nextMessages[convId] = [];
        } else {
          const convId = `conv-sync-${converted.id}`;
          nextConversations.push({
            id: convId,
            title: "New conversation",
            coworkerId: converted.id,
            preview: "Synced across your devices.",
            updatedAt: "Now",
            hasUnread: false,
          });
          if (!nextMessages[convId]) nextMessages[convId] = [];
        }
      }
    }
  }

  // Union-merge Bot Groups.
  for (const rg of remote.groups) {
    if (localDeletedGroups.has(rg.id) || remoteDeletedGroups.has(rg.id)) continue;
    const idx = nextGroups.findIndex((g) => g.id === rg.id);
    if (idx >= 0) {
      const lg = nextGroups[idx];
      if (
        lg.name !== rg.name ||
        JSON.stringify(lg.memberBotIds) !== JSON.stringify(rg.memberBotIds) ||
        lg.pinned !== rg.pinned ||
        (rg.activeConversationId && lg.activeConversationId !== rg.activeConversationId)
      ) {
        nextGroups[idx] = {
          ...lg,
          name: rg.name,
          memberBotIds: [...rg.memberBotIds],
          pinned: rg.pinned,
          activeConversationId: rg.activeConversationId ?? lg.activeConversationId,
        };
        report.updatedGroups += 1;
      }
    } else {
      const addedGroup: BotGroup = {
        id: rg.id,
        name: rg.name,
        memberBotIds: [...rg.memberBotIds],
        pinned: rg.pinned,
        createdAt: rg.createdAt || "Synced",
        activeConversationId: rg.activeConversationId ?? null,
      };
      nextGroups.push(addedGroup);
      report.addedGroups += 1;
    }
  }

  // Union-merge conversations.
  for (const rc of remote.conversations) {
    if (localDeletedBots.has(rc.coworkerId) || remoteDeletedBots.has(rc.coworkerId)) {
      continue;
    }
    if (rc.groupId && (localDeletedGroups.has(rc.groupId) || remoteDeletedGroups.has(rc.groupId))) {
      continue;
    }
    if (!nextCoworkers.some((c) => c.id === rc.coworkerId)) continue;
    const existing = nextConversations.find((c) => c.id === rc.id);
    if (existing) {
      if (existing.title === "New conversation" && rc.title && rc.title !== "New conversation") {
        existing.title = rc.title;
      }
      if (
        rc.preview.trim() &&
        (!existing.preview.trim() ||
          existing.preview === "Ready when you are." ||
          existing.preview === "Synced across your devices.")
      ) {
        existing.preview = rc.preview;
      }
    } else {
      nextConversations.push({
        id: rc.id,
        title: rc.title || "New conversation",
        coworkerId: rc.coworkerId,
        preview: rc.preview || "Synced across your devices.",
        updatedAt: rc.updatedAt || "Now",
        hasUnread: false,
        groupId: rc.groupId ?? null,
      });
      if (!nextMessages[rc.id]) nextMessages[rc.id] = [];
    }
  }

  // Merge per-conversation messages deduplicated by id while preserving chronological order.
  const remoteMessagesMap = remote.messagesByConversation ?? {};
  for (const [convId, remoteMsgs] of Object.entries(remoteMessagesMap)) {
    if (!remoteMsgs || remoteMsgs.length === 0) continue;
    const matchingConv = remote.conversations.find((c) => c.id === convId);
    if (matchingConv) {
      if (
        localDeletedBots.has(matchingConv.coworkerId) ||
        remoteDeletedBots.has(matchingConv.coworkerId)
      ) {
        continue;
      }
      if (
        matchingConv.groupId &&
        (localDeletedGroups.has(matchingConv.groupId) ||
          remoteDeletedGroups.has(matchingConv.groupId))
      ) {
        continue;
      }
    }

    const localList = nextMessages[convId] ?? [];
    const localIdxById = new Map<string, number>();
    localList.forEach((m, idx) => localIdxById.set(m.id, idx));

    let convChanged = false;
    let addedInConv = 0;

    for (const rMsg of remoteMsgs) {
      const existingIdx = localIdxById.get(rMsg.id);
      if (existingIdx !== undefined) {
        const localMsg = localList[existingIdx];
        const localWire = toSyncedChatMessageWire(localMsg);
        if (isSameLogicalMessage(localWire, rMsg)) {
          if (messageRichnessScore(rMsg) > messageRichnessScore(localWire)) {
            const hydrated = fromSyncedChatMessageWire(rMsg);
            localList[existingIdx] = {
              ...hydrated,
              generatedMedia: localMsg.generatedMedia,
              attachedImageUris: localMsg.attachedImageUris,
            };
            report.updatedMessages += 1;
            convChanged = true;
          }
        } else {
          const suffix = deterministicCollisionSuffix(rMsg);
          const distinctId = `${rMsg.id}-sync-${suffix}`;
          if (!localIdxById.has(distinctId)) {
            const hydrated = fromSyncedChatMessageWire({ ...rMsg, id: distinctId });
            localIdxById.set(distinctId, localList.length);
            localList.push(hydrated);
            report.addedMessages += 1;
            addedInConv += 1;
            convChanged = true;
          }
        }
      } else {
        const hydrated = fromSyncedChatMessageWire(rMsg);
        localIdxById.set(hydrated.id, localList.length);
        localList.push(hydrated);
        report.addedMessages += 1;
        addedInConv += 1;
        convChanged = true;
      }
    }

    nextMessages[convId] = localList;
    if (convChanged && localList.length > 0) {
      const convSummary = nextConversations.find((c) => c.id === convId);
      if (convSummary) {
        const latest = localList[localList.length - 1];
        const previewLine = latest.content.replace(/\s+/g, " ").trim().slice(0, 96);
        if (previewLine) {
          convSummary.preview = previewLine;
        }
        if (latest.timestamp) {
          convSummary.updatedAt = latest.timestamp;
        }
        if (
          addedInConv > 0 &&
          !(state.route === "chat" && state.selectedConversationId === convId)
        ) {
          convSummary.hasUnread = true;
        }
      }
    }
  }

  // Ensure selected Bot & Group remain valid after tombstones.
  let selectedCoworkerId = state.selectedCoworkerId;
  if (!nextCoworkers.some((c) => c.id === selectedCoworkerId) && nextCoworkers.length > 0) {
    selectedCoworkerId = nextCoworkers[0].id;
  }
  const activeGroupId =
    state.activeGroupId && nextGroups.some((g) => g.id === state.activeGroupId)
      ? state.activeGroupId
      : null;

  const savedCloudBots = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud"
  ).length;
  const activeCloudVms = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud" && c.cloudVmState === "awake"
  ).length;

  const localHostedIds = nextCoworkers
    .filter((cw) => {
      if (cw.runtimeMode !== "local_free") return false;
      const pinned = (cw.hostDeviceId ?? "").trim();
      return !pinned || pinned === state.currentDevice.deviceId;
    })
    .map((c) => c.id);
  const nextCurrentDevice = {
    ...state.currentDevice,
    hostedBotIds: localHostedIds,
  };
  const nextWorkspaceDevices = mergeWorkspaceDevices(
    nextCurrentDevice,
    state.workspaceDevices.filter(
      (d) => !d.isCurrentDevice && d.deviceId !== nextCurrentDevice.deviceId
    )
  );

  // Merge synced Bot & Group routines (honoring tombstones + migrating legacy rows).
  const initialRoutines = migrateLegacyRoutines(state.routines ?? []);
  const nextRoutines: RoutineSummary[] = initialRoutines.filter((r) => {
    if (remoteDeletedRoutines.has(r.id)) return false;
    if (r.groupId) return !remoteDeletedGroups.has(r.groupId);
    return !remoteDeletedBots.has(r.coworkerId);
  });
  report.removedRoutines = Math.max(0, initialRoutines.length - nextRoutines.length);

  for (const incomingWire of remote.routines ?? []) {
    if (!incomingWire.id) continue;
    if (
      localDeletedRoutines.has(incomingWire.id) ||
      remoteDeletedRoutines.has(incomingWire.id)
    ) {
      continue;
    }
    if (incomingWire.groupId) {
      if (
        localDeletedGroups.has(incomingWire.groupId) ||
        remoteDeletedGroups.has(incomingWire.groupId)
      ) {
        continue;
      }
    } else {
      const bid = incomingWire.botId || incomingWire.agentId || ORCHESTRATOR_BOT_ID;
      if (localDeletedBots.has(bid) || remoteDeletedBots.has(bid)) {
        continue;
      }
    }
    const hydrated = wireRoutineToMobile(incomingWire, nextCoworkers, nextGroups);
    const existingIdx = nextRoutines.findIndex((r) => r.id === hydrated.id);
    if (existingIdx >= 0) {
      const existing = nextRoutines[existingIdx];
      if (JSON.stringify(existing) !== JSON.stringify(hydrated)) {
        const keepLocalRun =
          (existing.lastRunEpochSecs ?? 0) > (hydrated.lastRunEpochSecs ?? 0);
        nextRoutines[existingIdx] = keepLocalRun
          ? {
              ...hydrated,
              lastRunAt: existing.lastRunAt,
              lastRunStatus: existing.lastRunStatus,
              lastRunEpochSecs: existing.lastRunEpochSecs,
              lastSummary: existing.lastSummary,
            }
          : hydrated;
        report.updatedRoutines += 1;
      }
    } else {
      nextRoutines.push(hydrated);
      report.addedRoutines += 1;
    }
  }

  let nextState: AppState = {
    ...state,
    coworkers: nextCoworkers,
    groups: nextGroups,
    conversations: nextConversations,
    messagesByConversation: nextMessages,
    routines: nextRoutines,
    cloudVmsByBotId: nextCloudVmsByBotId,
    selectedCoworkerId,
    activeGroupId,
    deletedBotIds,
    deletedGroupIds,
    deletedRoutineIds,
    currentDevice: nextCurrentDevice,
    workspaceDevices: nextWorkspaceDevices,
    cloudQuota: {
      ...state.cloudQuota,
      savedCloudBots,
      activeCloudVms,
    },
  };
  nextState = ensureOrchestratorBot(nextState);
  const reconciled = reconcileStaleEignaModelPins(nextState);
  nextState = reconciled.nextState;
  if (reconciled.migratedCount > 0) {
    report.updatedBots += reconciled.migratedCount;
  }

  const afterSnap = snapshotFromAppState(nextState);
  report.localHasExtraChanges =
    !snapshotsSemanticallyEqual(afterSnap, remote) ||
    !localBefore.coworkers.every((cw) =>
      remote.coworkers.some((r) => r.id === cw.id)
    );

  return { nextState, report };
}

// ============================================================================
// Gateway HTTP Client (`/v1/bots/sync`)
// ============================================================================

function gatewayBase(gatewayUrl: string): string {
  const trimmed = (gatewayUrl ?? "").trim().replace(/\/+$/, "");
  return trimmed.endsWith("/v1") ? trimmed.slice(0, -3) : trimmed;
}

function buildBotSyncHeaders(
  auth: BotSyncAuth,
  hasJsonBody: boolean
): Record<string, string> {
  const headers: Record<string, string> = {
    Accept: "application/json",
    [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
  };
  if (hasJsonBody) {
    headers["Content-Type"] = "application/json";
  }
  const cookie = auth.sessionCookie?.trim();
  if (cookie) {
    headers.Cookie = cookie;
    headers.Origin = EIGNA_ORIGIN_HEADER;
    return headers;
  }
  const token = auth.apiKey?.trim() || auth.delegationToken?.trim();
  if (token) {
    headers.Authorization = `Bearer ${token}`;
    return headers;
  }
  throw new Error("Sign in with your Eigna account first.");
}

export async function getBotSync(
  gatewayUrl: string,
  auth: BotSyncAuth,
  fetchFn: typeof fetch = fetch
): Promise<GetBotSyncResponse> {
  const url = `${gatewayBase(gatewayUrl)}${BOT_SYNC_PATH}`;
  const resp = await fetchFn(url, {
    method: "GET",
    headers: buildBotSyncHeaders(auth, false),
  });
  if (!resp.ok) {
    throw new Error(`GET /v1/bots/sync failed (HTTP ${resp.status})`);
  }
  return (await resp.json()) as GetBotSyncResponse;
}

export async function putBotSync(
  gatewayUrl: string,
  auth: BotSyncAuth,
  payload: PutBotSyncPayload,
  fetchFn: typeof fetch = fetch
): Promise<PutBotSyncOutcome> {
  const url = `${gatewayBase(gatewayUrl)}${BOT_SYNC_PATH}`;
  const resp = await fetchFn(url, {
    method: "PUT",
    headers: buildBotSyncHeaders(auth, true),
    body: JSON.stringify(payload),
  });
  if (resp.ok) {
    const saved = (await resp.json()) as PutBotSyncSaved;
    return { kind: "saved", saved };
  }
  if (resp.status === 409) {
    const conflict = (await resp.json()) as {
      exists?: boolean;
      revision?: number;
      ciphertext_b64?: string | null;
    };
    return {
      kind: "conflict",
      exists: Boolean(conflict.exists),
      revision: typeof conflict.revision === "number" ? conflict.revision : 0,
      ciphertext_b64: conflict.ciphertext_b64 ?? null,
    };
  }
  throw new Error(`PUT /v1/bots/sync failed (HTTP ${resp.status})`);
}

/**
 * Pushes an encrypted `BotSyncSnapshot` with automatic `409 Conflict` decryption,
 * deterministic union-merge, re-encryption, and retry (up to 2 retries).
 */
export async function pushBotSyncWithRetry(
  gatewayUrl: string,
  auth: BotSyncAuth,
  orgId: string,
  email: string,
  deviceId: string | null | undefined,
  initialSnapshot: BotSyncSnapshot,
  initialExpectedRevision: number,
  fetchFn: typeof fetch = fetch
): Promise<{ revision: number; snapshot: BotSyncSnapshot }> {
  let currentSnapshot = initialSnapshot;
  let expectedRevision = Math.max(0, initialExpectedRevision);
  const cleanDeviceId = deviceId?.trim() || undefined;

  for (let attempt = 0; attempt <= BOT_SYNC_MAX_CONFLICT_RETRIES; attempt += 1) {
    const ciphertext_b64 = await sealBotSyncSnapshot(orgId, email, currentSnapshot);
    const payload: PutBotSyncPayload = {
      expected_revision: expectedRevision,
      schema_version: BOT_SYNC_SCHEMA_V1,
      ciphertext_b64,
      ...(cleanDeviceId ? { device_id: cleanDeviceId } : {}),
    };
    const outcome = await putBotSync(gatewayUrl, auth, payload, fetchFn);
    if (outcome.kind === "saved") {
      return { revision: outcome.saved.revision, snapshot: currentSnapshot };
    }
    if (attempt === BOT_SYNC_MAX_CONFLICT_RETRIES) {
      throw new Error(
        `Bot sync revision conflict persisted at rev ${outcome.revision} after retries.`
      );
    }
    if (outcome.exists && outcome.ciphertext_b64) {
      try {
        const serverSnap = await openBotSyncSnapshot(orgId, email, outcome.ciphertext_b64);
        currentSnapshot = mergeBotSyncSnapshots(currentSnapshot, serverSnap, true);
      } catch {
        // If server blob cannot be decrypted, still advance revision cleanly.
      }
    }
    expectedRevision = Math.max(0, outcome.revision);
  }
  throw new Error("Bot sync retry loop exited unexpectedly.");
}

/**
 * Pulls `GET /v1/bots/sync`, decrypts any existing remote blob, reconciles local changes,
 * and pushes back whenever the server has no blob yet or local has extra Bots/Groups/messages.
 */
export async function pullAndReconcileBotSync(
  gatewayUrl: string,
  auth: BotSyncAuth,
  orgId: string,
  email: string,
  deviceId: string | null | undefined,
  localSnapshot: BotSyncSnapshot,
  fetchFn: typeof fetch = fetch
): Promise<BotSyncReconcileOutcome> {
  const fetched = await getBotSync(gatewayUrl, auth, fetchFn);
  if (!fetched.exists) {
    const pushed = await pushBotSyncWithRetry(
      gatewayUrl,
      auth,
      orgId,
      email,
      deviceId,
      localSnapshot,
      0,
      fetchFn
    );
    return {
      revision: pushed.revision,
      remoteSnapshot: pushed.snapshot,
      pushed: true,
    };
  }

  if (!fetched.ciphertext_b64) {
    throw new Error("Server reported bot sync exists without ciphertext_b64.");
  }
  const remoteSnap = await openBotSyncSnapshot(orgId, email, fetched.ciphertext_b64);
  const merged = mergeBotSyncSnapshots(localSnapshot, remoteSnap, false);
  if (!snapshotsSemanticallyEqual(merged, remoteSnap)) {
    const pushed = await pushBotSyncWithRetry(
      gatewayUrl,
      auth,
      orgId,
      email,
      deviceId,
      merged,
      fetched.revision,
      fetchFn
    );
    return {
      revision: pushed.revision,
      remoteSnapshot: pushed.snapshot,
      pushed: true,
    };
  }

  return {
    revision: fetched.revision,
    remoteSnapshot: remoteSnap,
    pushed: false,
  };
}

/**
 * Lightweight 5-second live poll helper: returns `null` when server revision has not advanced
 * past `knownRevision`, avoiding redundant decryption and state updates.
 */
export async function pullBotSyncIfNewer(
  gatewayUrl: string,
  auth: BotSyncAuth,
  orgId: string,
  email: string,
  knownRevision: number,
  fetchFn: typeof fetch = fetch
): Promise<{ revision: number; snapshot: BotSyncSnapshot } | null> {
  const fetched = await getBotSync(gatewayUrl, auth, fetchFn);
  if (!fetched.exists || fetched.revision <= knownRevision) {
    return null;
  }
  if (!fetched.ciphertext_b64) {
    return null;
  }
  const snapshot = await openBotSyncSnapshot(orgId, email, fetched.ciphertext_b64);
  return { revision: fetched.revision, snapshot };
}
