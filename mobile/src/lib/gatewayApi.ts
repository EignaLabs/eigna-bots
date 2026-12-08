import {
  buildModelUri,
  EIGNA_PROTOCOL_HEADER,
  EIGNA_PROTOCOL_VERSION,
  EIGNA_URI_HEADER,
} from "./eignaProtocol";
import {
  hasVideoEditTechnique,
  ModelCapabilities,
  parseEignaModelCapabilities,
} from "../modelCapabilities";
import {
  type BrandThemePalette,
  validateBrandThemePalette,
} from "../theme/tokens";

export const DEFAULT_EIGNA_GATEWAY_URL = "https://api.eigna.ai";
export const DEFAULT_EIGNA_MODEL_ID = "eigna-base";
export const EIGNA_APP_URL = "https://app.eigna.ai";
export const EIGNA_WAITLIST_URL = "https://eigna.ai/waitlist";
export const ACCESS_DENIED_TITLE = "Access Denied";
export const ACCESS_DENIED_DEFAULT_BODY =
  "This account does not have access yet. Join the waitlist at eigna.ai/waitlist.";
export const EIGNA_SESSION_EXPIRED_MSG =
  "Your Eigna session expired. Sign in with Eigna to continue.";

export function isEignaSessionExpiredError(err: unknown): boolean {
  if (err && typeof err === "object") {
    const maybeStatus = (err as { status?: unknown }).status;
    if (maybeStatus === 401) {
      return true;
    }
    const maybeCode = (err as { code?: unknown }).code;
    if (typeof maybeCode === "string" && maybeCode.toLowerCase() === "unauthorized") {
      return true;
    }
  }
  const raw =
    typeof err === "string"
      ? err
      : err instanceof Error
        ? err.message
        : "";
  const trimmed = raw.trim();
  if (!trimmed) return false;
  if (trimmed === EIGNA_SESSION_EXPIRED_MSG) return true;
  const lower = trimmed.toLowerCase();
  return (
    lower.includes("http 401") ||
    lower.includes("401 unauthorized") ||
    lower.includes("session expired") ||
    lower === "unauthorized" ||
    lower.endsWith(": unauthorized") ||
    lower.includes('"error":"unauthorized"') ||
    lower.includes('"error": "unauthorized"')
  );
}

export function sanitizeAccessDeniedCopy(raw?: string | null): string {
  const trimmed = (raw ?? "").trim();
  if (!trimmed || /\bhq\b/i.test(trimmed)) {
    return ACCESS_DENIED_DEFAULT_BODY;
  }
  return trimmed;
}
export const EIGNA_ORIGIN_HEADER = "https://app.eigna.ai";
export const EIGNA_HANDOFF_APP_ID = "corpo_web";
export const EIGNA_HANDOFF_RETURN_ID = "main";
export const HANDOFF_POLL_INTERVAL_MS = 2000;
export const PQ_API_KEY_PREFIX = "eigna_pq1_";
export const PQ_AUTH_SCHEME_V1 = "eigna-pq1";
export const PQ_AUTH_HEADER_NAMES = {
  auth: "x-eigna-pq-auth",
  keyId: "x-eigna-pq-key-id",
  timestamp: "x-eigna-pq-timestamp",
  nonce: "x-eigna-pq-nonce",
  sig: "x-eigna-pq-sig",
} as const;

export function isPqApiKey(apiKey?: string | null): boolean {
  return (apiKey ?? "").trim().startsWith(PQ_API_KEY_PREFIX);
}

export interface EignaPublicIdentity {
  suite: string;
  x25519_pk: string;
  mlkem1024_pk: string;
  ed25519_pk: string;
  mldsa87_pk: string;
}

export interface EignaEnvelope {
  schema: string;
  suite: string;
  kem: string;
  aead: string;
  sig: string;
  uri: string;
  aad: string;
  ephemeral_x25519_pk: string;
  mlkem_ct: string;
  nonce: string;
  ciphertext: string;
  ed25519_sig: string;
  mldsa_sig: string;
  sender_fingerprint: string;
}

export interface VaultPublicKeyRecord {
  suite: string;
  fingerprint: string;
  public_identity: EignaPublicIdentity;
  updated_at: string;
}

export interface VaultRecordSummary {
  record_id: string;
  kind: string;
  uri: string;
  owner_fingerprint: string;
  ciphertext_sha256: string;
  created_at: string;
  updated_at: string;
}

export interface VaultRecordFull extends VaultRecordSummary {
  envelope: EignaEnvelope;
}

export type VaultRecordKind =
  | "chat_text"
  | "note"
  | "image"
  | "radiograph"
  | "transcript"
  | "document_blob";

export type EignaModelTier = "base" | "company" | "custom";
export type ModelStatus = "ready" | "warming" | "learning" | "asleep";
export type ReasoningEffort =
  | "none"
  | "low"
  | "medium"
  | "high"
  | "xhigh"
  | "max"
  | "ultra";

export type SpeedTier = "standard" | "fast" | "ultrafast";

export const DEFAULT_REASONING_EFFORT: ReasoningEffort = "medium";
export const DEFAULT_SPEED_TIER: SpeedTier = "standard";

export const REASONING_EFFORT_OPTIONS: ReadonlyArray<{
  value: ReasoningEffort;
  label: string;
}> = [
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "xhigh", label: "XHigh" },
  { value: "max", label: "Max" },
  { value: "ultra", label: "Ultra" },
];

export function isReasoningEffort(value: unknown): value is ReasoningEffort {
  return (
    value === "none" ||
    value === "low" ||
    value === "medium" ||
    value === "high" ||
    value === "xhigh" ||
    value === "max" ||
    value === "ultra"
  );
}

export function isSpeedTier(value: unknown): value is SpeedTier {
  return value === "standard" || value === "fast" || value === "ultrafast";
}

export function reasoningEffortLabel(effort?: ReasoningEffort | null): string {
  switch (effort) {
    case "none":
      return "Off";
    case "low":
      return "Low";
    case "medium":
      return "Medium";
    case "high":
      return "High";
    case "xhigh":
      return "XHigh";
    case "max":
      return "Max";
    case "ultra":
      return "Ultra";
    default:
      return "Medium";
  }
}

export function reasoningEffortShortLabel(
  effort: ReasoningEffort,
  stopCount: number
): string {
  if (effort === "medium" && stopCount >= 5) {
    return "Med";
  }
  return reasoningEffortLabel(effort);
}

export function speedTierLabel(tier?: SpeedTier | null): string {
  switch (tier) {
    case "fast":
      return "Fast";
    case "ultrafast":
      return "Ultrafast";
    default:
      return "Standard";
  }
}

export function speedTierBoltCount(tier?: SpeedTier | null): number {
  switch (tier) {
    case "fast":
      return 1;
    case "ultrafast":
      return 2;
    default:
      return 0;
  }
}

export interface EignaMembership {
  orgId: string;
  orgSlug: string;
  orgDisplayName: string;
  orgSector: string;
  role: string;
}

export interface EignaAccount {
  userId: string;
  email: string;
  name: string | null;
  role: string;
  orgId: string;
  orgSlug: string;
  orgName: string;
  companyId: string | null;
  approved: boolean;
  memberships: EignaMembership[];
}

export interface ModelItem {
  id: string;
  name: string;
  kind: string;
  status: ModelStatus;
  version: string;
  tier: EignaModelTier;
  business: string | null;
  variant: string | null;
  packKind: string | null;
  readiness: string | null;
  missing: string[];
  servingState: string | null;
  protocolUri: string | null;
  autoLearningUnits: number;
  autoLearningTarget: number;
  capabilities?: ModelCapabilities;
}

export interface ChatTurnMessage {
  role: "user" | "assistant" | "system";
  content: string;
  attachedImageUris?: string[];
}

export type ChatWireContentPart =
  | { type: "text"; text: string }
  | { type: "image_url"; image_url: { url: string } };

export type ChatWireContent = string | ChatWireContentPart[];

export const MAX_CHAT_IMAGE_ATTACHMENTS = 4;
const ALLOWED_CHAT_IMAGE_DATA_URI_RE =
  /^data:image\/(png|jpeg|jpg|webp|gif);base64,[A-Za-z0-9+/=\s]+$/i;

/**
 * Serializes a user turn as plain text when no valid image data URIs are attached, or
 * as the standard multimodal content array (`text` + `image_url` data URIs) when images
 * are attached. Matches `desktop-gpui/src/executor.rs::build_user_message_content`.
 */
export function buildChatUserMessageContent(
  text: string,
  attachedImageUris?: readonly string[]
): ChatWireContent {
  if (!attachedImageUris || attachedImageUris.length === 0) {
    return text;
  }
  const imageParts: ChatWireContentPart[] = [];
  for (const raw of attachedImageUris.slice(0, MAX_CHAT_IMAGE_ATTACHMENTS)) {
    const clean = raw.trim();
    if (!clean) continue;
    if (ALLOWED_CHAT_IMAGE_DATA_URI_RE.test(clean)) {
      const normalized = clean.replace(/\s+/g, "");
      imageParts.push({
        type: "image_url",
        image_url: { url: normalized },
      });
    }
  }
  if (imageParts.length === 0) {
    return text;
  }
  const promptText = text.trim() ? text : "Analyze the attached image.";
  return [{ type: "text", text: promptText }, ...imageParts];
}

export interface PkcePair {
  verifier: string;
  challenge: string;
}

export interface HandoffStartResponse {
  object: string;
  handoffId: string;
  status: string;
  authorizationUrl: string;
  expiresAt: string;
}

export type SessionCloudPlanTier =
  | "free_local"
  | "pro_cloud"
  | "team_power"
  | "enterprise_swiss"
  | "unlimited";

export type HandoffExchangeOutcome =
  | { kind: "pending"; status: string; expiresAt: string }
  | {
      kind: "complete";
      account: EignaAccount;
      sessionCookie: string | null;
      cloudPlan?: SessionCloudPlanTier | null;
    }
  | { kind: "refused"; code: string; message: string };

export interface ChatCompletionResult {
  reply: string;
  reasoningContent: string | null;
  modelId: string;
  modelWarming: boolean;
  protocolUri: string | null;
}

export type FetchLike = typeof fetch;

export function displayNameForAccount(account: EignaAccount): string {
  const trimmed = account.name?.trim();
  return trimmed && trimmed.length > 0 ? trimmed : account.email;
}

export function normalizeGatewayUrl(raw?: string | null): string {
  const clean = (raw ?? "").trim().replace(/\/+$/, "");
  return clean.length > 0 ? clean : DEFAULT_EIGNA_GATEWAY_URL;
}

export function normalizeEignaModelId(raw?: string | null): string {
  const clean = (raw ?? "").trim();
  if (!clean || clean === "eigna-default") {
    return DEFAULT_EIGNA_MODEL_ID;
  }
  return clean;
}

export function base64UrlEncode(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i]);
  }
  const b64 =
    typeof globalThis.btoa === "function"
      ? globalThis.btoa(binary)
      : Buffer.from(bytes).toString("base64");
  return b64.replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

async function sha256Bytes(data: Uint8Array): Promise<Uint8Array> {
  if (globalThis.crypto?.subtle) {
    const copy = new Uint8Array(data.byteLength);
    copy.set(data);
    const digest = await globalThis.crypto.subtle.digest("SHA-256", copy);
    return new Uint8Array(digest);
  }
  const ExpoCrypto = await import("expo-crypto");
  const text = new TextDecoder().decode(data);
  const hex = await ExpoCrypto.digestStringAsync(
    ExpoCrypto.CryptoDigestAlgorithm.SHA256,
    text,
    { encoding: ExpoCrypto.CryptoEncoding.HEX }
  );
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i += 1) {
    out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

async function randomBytes(length: number): Promise<Uint8Array> {
  const out = new Uint8Array(length);
  if (globalThis.crypto?.getRandomValues) {
    globalThis.crypto.getRandomValues(out);
    return out;
  }
  const ExpoCrypto = await import("expo-crypto");
  return ExpoCrypto.getRandomBytes(length);
}

/**
 * Computes `base64url_nopad(sha256(verifier))` for PKCE S256.
 */
export async function pkceS256Challenge(verifier: string): Promise<string> {
  const bytes = new TextEncoder().encode(verifier);
  const digest = await sha256Bytes(bytes);
  return base64UrlEncode(digest);
}

/**
 * Generates a fresh 64-character URL-safe PKCE verifier and matching S256 challenge.
 */
export async function generatePkceS256(): Promise<PkcePair> {
  const raw = await randomBytes(48);
  const verifier = base64UrlEncode(raw);
  const challenge = await pkceS256Challenge(verifier);
  return { verifier, challenge };
}

export function extractSessionCookie(setCookieHeaders: readonly string[]): string | null {
  let fallback: string | null = null;
  for (const raw of setCookieHeaders) {
    const pair = raw.split(";")[0]?.trim() ?? "";
    const eq = pair.indexOf("=");
    if (eq <= 0) continue;
    const name = pair.slice(0, eq).trim();
    const value = pair.slice(eq + 1).trim();
    if (!name || !value) continue;
    if (name === "__Host-eigna" || name === "eigna-local") {
      return pair;
    }
    if (!fallback) {
      fallback = pair;
    }
  }
  return fallback;
}

function readSetCookieList(headers: Headers): string[] {
  const anyHeaders = headers as Headers & { getSetCookie?: () => string[] };
  if (typeof anyHeaders.getSetCookie === "function") {
    return anyHeaders.getSetCookie();
  }
  const single = headers.get("set-cookie");
  return single ? [single] : [];
}

function normalizeMembership(raw: Record<string, unknown>): EignaMembership {
  return {
    orgId: String(raw.orgId ?? raw.org_id ?? ""),
    orgSlug: String(raw.orgSlug ?? raw.org_slug ?? ""),
    orgDisplayName: String(raw.orgDisplayName ?? raw.org_display_name ?? ""),
    orgSector: String(raw.orgSector ?? raw.org_sector ?? ""),
    role: String(raw.role ?? ""),
  };
}

function parseSessionIdentity(
  session: Record<string, unknown>,
  companyId: string | null,
  approved: boolean
): EignaAccount {
  const orgId = String(session.org_id ?? session.orgId ?? "").trim();
  const orgSlug = String(session.org_slug ?? session.orgSlug ?? "").trim();
  const orgName = String(
    session.org_display_name ?? session.orgDisplayName ?? orgSlug ?? "Workspace"
  ).trim();
  const orgSector = String(session.org_sector ?? session.orgSector ?? "").trim();

  const user = (session.user ?? {}) as Record<string, unknown>;
  const userId = String(user.id ?? "").trim();
  const email = String(user.email ?? "").trim();
  const nameRaw = typeof user.name === "string" ? user.name.trim() : "";
  const role = String(user.role ?? "").trim();

  if (!orgId || !email) {
    throw new Error("Session payload missed org_id or user email.");
  }

  const rawMemberships = Array.isArray(session.memberships)
    ? (session.memberships as Record<string, unknown>[])
    : [];
  const memberships = rawMemberships
    .map(normalizeMembership)
    .filter((m) => m.orgId.length > 0);
  if (memberships.length === 0) {
    memberships.push({
      orgId,
      orgSlug,
      orgDisplayName: orgName,
      orgSector,
      role,
    });
  }

  return {
    userId,
    email,
    name: nameRaw.length > 0 ? nameRaw : null,
    role,
    orgId,
    orgSlug,
    orgName,
    companyId,
    approved,
    memberships,
  };
}

export function parseHandoffStartResponse(rawText: string): HandoffStartResponse {
  const data = JSON.parse(rawText) as Record<string, unknown>;
  const object = String(data.object ?? "");
  const handoffId = String(data.handoff_id ?? "").trim();
  const authorizationUrl = String(data.authorization_url ?? "").trim();
  const status = String(data.status ?? "pending");
  const expiresAt = String(data.expires_at ?? "");

  if (object !== "auth.handoff") {
    throw new Error(`Unexpected handoff object: ${object}`);
  }
  if (!handoffId || !authorizationUrl) {
    throw new Error("Sign-in handoff response missed handoff_id or authorization_url.");
  }
  if (
    !authorizationUrl.startsWith("https://") &&
    !authorizationUrl.startsWith("http://127.0.0.1")
  ) {
    throw new Error("Sign-in authorization URL must use HTTPS.");
  }

  return {
    object,
    handoffId,
    status,
    authorizationUrl,
    expiresAt,
  };
}

export function parseHandoffExchangeResponse(
  status: number,
  rawText: string,
  setCookies: readonly string[]
): HandoffExchangeOutcome {
  if (status === 202) {
    const data = JSON.parse(rawText) as Record<string, unknown>;
    if (data.object !== "auth.handoff.pending") {
      throw new Error(`Unexpected pending handoff object: ${String(data.object ?? "")}`);
    }
    if (!String(data.handoff_id ?? "").trim()) {
      throw new Error("Pending handoff response missed handoff_id.");
    }
    return {
      kind: "pending",
      status: String(data.status ?? "pending"),
      expiresAt: String(data.expires_at ?? ""),
    };
  }

  if (status === 200) {
    const env = JSON.parse(rawText) as Record<string, unknown>;
    if (env.object !== "auth.handoff.session") {
      throw new Error(`Unexpected session object: ${String(env.object ?? "")}`);
    }
    const session = env.session as Record<string, unknown> | undefined;
    if (!session || typeof session !== "object") {
      throw new Error("Invalid sign-in session payload.");
    }
    const onboarding = env.onboarding as Record<string, unknown> | undefined;
    const companyId =
      onboarding && typeof onboarding.company_id === "string" ? onboarding.company_id : null;
    if (onboarding) {
      const onbOrgId = String(onboarding.org_id ?? "");
      const sessionOrgId = String(session.org_id ?? "");
      if (onbOrgId && onbOrgId !== sessionOrgId) {
        throw new Error("Gateway onboarding organization did not match session.");
      }
      const companySetup = String(onboarding.company_setup ?? "");
      const memberSetup = String(onboarding.member_setup ?? "");
      if (
        (companySetup && companySetup !== "complete") ||
        (memberSetup && memberSetup !== "complete")
      ) {
        return {
          kind: "pending",
          status: "onboarding_required",
          expiresAt: "",
        };
      }
    }

    const account = parseSessionIdentity(session, companyId, true);
    const sessionCookie = extractSessionCookie(setCookies);
    const cloudPlan = parseCloudPlanFromSession(rawText);
    return {
      kind: "complete",
      account,
      sessionCookie,
      cloudPlan,
    };
  }

  if (status === 403) {
    let code = "refused";
    let serverMessage = "";
    try {
      const parsed = JSON.parse(rawText) as { error?: { code?: string; message?: string } };
      if (parsed.error?.code) code = parsed.error.code;
      if (parsed.error?.message) serverMessage = parsed.error.message;
    } catch {
      // Fall back to default message.
    }

    let message: string;
    if (code === "expired") {
      message = "Browser sign-in expired. Tap Sign in with Eigna to try again.";
    } else if (code === "already_used") {
      message = "That sign-in link was already used. Start a fresh sign-in.";
    } else if (code === "company_not_approved" || code === "denied") {
      message = ACCESS_DENIED_DEFAULT_BODY;
    } else {
      message = sanitizeAccessDeniedCopy(serverMessage);
    }

    return { kind: "refused", code, message };
  }

  throw new Error(`Sign-in check returned HTTP ${status}. Try again in a moment.`);
}

export function parseSessionResponse(rawText: string): EignaAccount {
  const parsed = JSON.parse(rawText) as Record<string, unknown>;
  const session =
    parsed.session && typeof parsed.session === "object"
      ? (parsed.session as Record<string, unknown>)
      : parsed;
  return parseSessionIdentity(session, null, true);
}

/**
 * Parses `GET /v1/models` classifying Base / Company / Custom tiers and true readiness
 * (`ready`, `warming`, `asleep`), sorted canonically with `eigna-base` first.
 */
export function parseEignaModelsResponse(rawText: string): ModelItem[] {
  const parsed = JSON.parse(rawText) as unknown;
  let list: unknown[] | null = null;
  if (Array.isArray(parsed)) {
    list = parsed;
  } else if (parsed && typeof parsed === "object") {
    const obj = parsed as Record<string, unknown>;
    if (Array.isArray(obj.data)) list = obj.data;
    else if (Array.isArray(obj.models)) list = obj.models;
  }
  if (!list) {
    throw new Error("Unexpected /v1/models response format.");
  }

  const out: ModelItem[] = [];
  for (const rawItem of list) {
    if (!rawItem || typeof rawItem !== "object") continue;
    const item = rawItem as Record<string, unknown>;
    const id = String(item.id ?? item.name ?? "").trim();
    if (!id) continue;

    const business =
      typeof item.business === "string" && item.business.trim() ? item.business.trim() : null;
    const variant =
      typeof item.variant === "string" && item.variant.trim() ? item.variant.trim() : null;
    const packKind =
      typeof item.pack_kind === "string" && item.pack_kind.trim() ? item.pack_kind.trim() : null;
    const kindRaw = String(item.kind ?? item.business ?? item.owned_by ?? "eigna").trim();
    const version = typeof item.version === "string" && item.version.trim() ? item.version.trim() : "v1";
    const ownedBy =
      typeof item.owned_by === "string" && item.owned_by.trim() ? item.owned_by.trim() : null;

    let tier: EignaModelTier;
    const idLower = id.toLowerCase();
    const variantLower = (variant ?? "").toLowerCase();
    const kindLower = kindRaw.toLowerCase();
    const packLower = (packKind ?? "").toLowerCase();

    if (
      idLower === DEFAULT_EIGNA_MODEL_ID ||
      variantLower === "base" ||
      variantLower === "shared-base" ||
      kindLower === "base"
    ) {
      tier = "base";
    } else if (
      packLower === "custom" ||
      (kindLower === "org_delta" && version.toLowerCase() === "base-v1")
    ) {
      tier = "custom";
    } else {
      tier = "company";
    }

    let readiness: string | null = null;
    if (typeof item.readiness === "string" && item.readiness.trim()) {
      readiness = item.readiness.trim();
    } else if (item.readiness && typeof item.readiness === "object") {
      const stateVal = (item.readiness as Record<string, unknown>).state;
      if (typeof stateVal === "string" && stateVal.trim()) {
        readiness = stateVal.trim();
      }
    }

    let servingState: string | null = null;
    if (typeof item.serving_state === "string" && item.serving_state.trim()) {
      servingState = item.serving_state.trim();
    } else if (item.serving_state && typeof item.serving_state === "object") {
      const stateVal = (item.serving_state as Record<string, unknown>).state;
      if (typeof stateVal === "string" && stateVal.trim()) {
        servingState = stateVal.trim();
      }
    }

    const missing = Array.isArray(item.missing)
      ? item.missing
          .filter((m): m is string => typeof m === "string" && m.trim().length > 0)
          .map((m) => m.trim())
      : [];

    const hasWarming =
      (servingState !== null && servingState.toLowerCase().includes("warm")) ||
      missing.some((m) => m.toLowerCase().includes("warm") || m === "serving_busy");

    const hasAsleep =
      (servingState !== null && servingState.toLowerCase().includes("asleep")) ||
      missing.some((m) => {
        const ml = m.toLowerCase();
        return (
          ml.includes("asleep") ||
          ml.includes("gpu_endpoint") ||
          ml.includes("serving_binding") ||
          ml.includes("no_capacity")
        );
      });

    let status: ModelStatus;
    if (hasWarming) {
      status = "warming";
    } else if (hasAsleep) {
      status = "asleep";
    } else if (readiness !== null) {
      const rl = readiness.toLowerCase();
      if (rl === "ready") status = "ready";
      else if (rl.includes("warm") || rl.includes("pending")) status = "warming";
      else status = "asleep";
    } else {
      const rawStatus = typeof item.status === "string" ? item.status.toLowerCase() : "ready";
      if (rawStatus === "active" || rawStatus === "ready") status = "ready";
      else if (rawStatus === "warming") status = "warming";
      else if (rawStatus === "learning") status = "learning";
      else status = "asleep";
    }

    const nameRaw = typeof item.name === "string" ? item.name.trim() : "";
    const name = nameRaw || (idLower === DEFAULT_EIGNA_MODEL_ID ? "Eigna Base" : id);
    const protocolUri = buildModelUri(ownedBy, id, tier);
    const capabilities = parseEignaModelCapabilities(
      id,
      business ?? kindRaw,
      item.capabilities
    );
    const rawCapsObj =
      item.capabilities &&
      typeof item.capabilities === "object" &&
      !Array.isArray(item.capabilities)
        ? (item.capabilities as Record<string, unknown>)
        : null;
    const explicitVideoEditFalse =
      rawCapsObj !== null &&
      (rawCapsObj.video_edit === false ||
        rawCapsObj.video_editing === false ||
        rawCapsObj.videoEdit === false);
    if (!explicitVideoEditFalse && hasVideoEditTechnique(item.techniques)) {
      capabilities.videoEdit = true;
      if (
        rawCapsObj === null ||
        (typeof rawCapsObj.image_input !== "boolean" &&
          typeof rawCapsObj.imageIn !== "boolean" &&
          typeof rawCapsObj.vision !== "boolean")
      ) {
        capabilities.imageIn = true;
      }
    }

    out.push({
      id,
      name,
      kind: business ?? kindRaw,
      status,
      version,
      tier,
      business,
      variant,
      packKind,
      readiness,
      missing,
      servingState,
      protocolUri,
      autoLearningUnits: 0,
      autoLearningTarget: 100,
      capabilities,
    });
  }

  const tierRank: Record<EignaModelTier, number> = { base: 0, company: 1, custom: 2 };
  out.sort((a, b) => {
    const rankDiff = tierRank[a.tier] - tierRank[b.tier];
    if (rankDiff !== 0) return rankDiff;
    const aIsBase = a.id === DEFAULT_EIGNA_MODEL_ID ? 0 : 1;
    const bIsBase = b.id === DEFAULT_EIGNA_MODEL_ID ? 0 : 1;
    return aIsBase - bIsBase;
  });

  return out;
}

export function isModelWarmingResponse(status: number, body: string): boolean {
  if (status !== 503) return false;
  const lower = body.toLowerCase();
  return (
    lower.includes("model_not_ready") ||
    lower.includes("serving_warming") ||
    lower.includes("serving_asleep") ||
    lower.includes("serving_busy") ||
    lower.includes("gpu_endpoint") ||
    lower.includes("warming") ||
    lower.includes("asleep")
  );
}

export async function startEignaHandoff(
  gatewayUrl: string,
  codeChallenge: string,
  fetchImpl: FetchLike = fetch
): Promise<HandoffStartResponse> {
  const base = normalizeGatewayUrl(gatewayUrl);
  const resp = await fetchImpl(`${base}/auth/handoffs/start`, {
    method: "POST",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
    body: JSON.stringify({
      app_id: EIGNA_HANDOFF_APP_ID,
      return_id: EIGNA_HANDOFF_RETURN_ID,
      code_challenge: codeChallenge,
      code_challenge_method: "S256",
    }),
  });
  const body = await resp.text();
  if (resp.status !== 201) {
    throw new Error(`Eigna sign-in is unavailable right now (HTTP ${resp.status}).`);
  }
  return parseHandoffStartResponse(body);
}

export async function exchangeEignaHandoff(
  gatewayUrl: string,
  handoffId: string,
  codeVerifier: string,
  fetchImpl: FetchLike = fetch
): Promise<HandoffExchangeOutcome> {
  const base = normalizeGatewayUrl(gatewayUrl);
  const resp = await fetchImpl(`${base}/auth/handoffs/exchange`, {
    method: "POST",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
    body: JSON.stringify({
      handoff_id: handoffId,
      app_id: EIGNA_HANDOFF_APP_ID,
      code_verifier: codeVerifier,
    }),
  });
  const body = await resp.text();
  return parseHandoffExchangeResponse(resp.status, body, readSetCookieList(resp.headers));
}

function extractCloudPlanFromRecord(
  obj: Record<string, unknown> | undefined
): SessionCloudPlanTier | null {
  if (!obj || typeof obj !== "object") return null;
  const rawPlan =
    obj.cloud_plan ??
    obj.cloudPlan ??
    (obj.cloud_quota as Record<string, unknown> | undefined)?.plan ??
    (obj.cloudQuota as Record<string, unknown> | undefined)?.plan ??
    obj.plan;
  if (typeof rawPlan !== "string") return null;
  switch (rawPlan.trim().toLowerCase()) {
    case "free":
    case "free_local":
      return "free_local";
    case "pro":
    case "pro_cloud":
      return "pro_cloud";
    case "team":
    case "team_power":
      return "team_power";
    case "enterprise":
    case "enterprise_swiss":
      return "enterprise_swiss";
    case "unlimited":
      return "unlimited";
    default:
      return null;
  }
}

export function parseCloudPlanFromSession(
  rawText: string
): SessionCloudPlanTier | null {
  try {
    const parsed = JSON.parse(rawText) as Record<string, unknown>;
    return (
      extractCloudPlanFromRecord(parsed) ??
      extractCloudPlanFromRecord(
        parsed.session as Record<string, unknown> | undefined
      )
    );
  } catch {
    return null;
  }
}

export async function fetchEignaSessionWithPlan(
  gatewayUrl: string,
  sessionCookie: string,
  fetchImpl: FetchLike = fetch
): Promise<{
  account: EignaAccount;
  cloudPlan: SessionCloudPlanTier | null;
}> {
  const base = normalizeGatewayUrl(gatewayUrl);
  const resp = await fetchImpl(`${base}/auth/session`, {
    method: "GET",
    headers: {
      Accept: "application/json",
      Cookie: sessionCookie,
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
  });
  const body = await resp.text();
  if (resp.status !== 200) {
    throw new Error(`Eigna session returned HTTP ${resp.status}.`);
  }
  return {
    account: parseSessionResponse(body),
    cloudPlan: parseCloudPlanFromSession(body),
  };
}

export async function fetchEignaSession(
  gatewayUrl: string,
  sessionCookie: string,
  fetchImpl: FetchLike = fetch
): Promise<EignaAccount> {
  const { account } = await fetchEignaSessionWithPlan(
    gatewayUrl,
    sessionCookie,
    fetchImpl
  );
  return account;
}

export async function switchEignaOrg(
  gatewayUrl: string,
  sessionCookie: string,
  orgSlug: string,
  fetchImpl: FetchLike = fetch
): Promise<{
  account: EignaAccount;
  rotatedSessionCookie: string | null;
  cloudPlan: SessionCloudPlanTier | null;
}> {
  const slug = orgSlug.trim();
  if (!slug) {
    throw new Error("Organization slug cannot be empty.");
  }
  const base = normalizeGatewayUrl(gatewayUrl);
  const resp = await fetchImpl(`${base}/auth/switch-org`, {
    method: "POST",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
      Cookie: sessionCookie,
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
    body: JSON.stringify({ org_slug: slug }),
  });
  const body = await resp.text();
  if (resp.status !== 200) {
    throw new Error(`Could not switch company workspace (HTTP ${resp.status}).`);
  }
  const account = parseSessionResponse(body);
  const rotatedSessionCookie = extractSessionCookie(readSetCookieList(resp.headers));
  const cloudPlan = parseCloudPlanFromSession(body);
  return { account, rotatedSessionCookie, cloudPlan };
}

export async function fetchEignaModels(
  gatewayUrl: string,
  auth: {
    sessionCookie?: string | null;
    apiKey?: string | null;
    pqAuthHeaders?: Record<string, string> | null;
  },
  fetchImpl: FetchLike = fetch
): Promise<ModelItem[]> {
  const base = normalizeGatewayUrl(gatewayUrl);
  const url = base.endsWith("/v1") ? `${base}/models` : `${base}/v1/models`;
  const headers: Record<string, string> = {
    Accept: "application/json",
    Origin: EIGNA_ORIGIN_HEADER,
    [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
  };
  if (auth.pqAuthHeaders && Object.keys(auth.pqAuthHeaders).length > 0) {
    Object.assign(headers, auth.pqAuthHeaders);
    delete headers.Authorization;
  } else if (auth.apiKey?.trim()) {
    headers.Authorization = `Bearer ${auth.apiKey.trim()}`;
  } else if (auth.sessionCookie?.trim()) {
    headers.Cookie = auth.sessionCookie.trim();
  }

  const resp = await fetchImpl(url, { method: "GET", headers });
  const body = await resp.text();
  if (!resp.ok) {
    throw new Error(`Eigna models returned HTTP ${resp.status}.`);
  }
  return parseEignaModelsResponse(body);
}

function extractTextParts(content: unknown): string {
  if (typeof content === "string") return content;
  if (Array.isArray(content)) {
    return content
      .map((part) =>
        part && typeof part === "object" && typeof (part as { text?: unknown }).text === "string"
          ? (part as { text: string }).text
          : ""
      )
      .filter((s) => s.length > 0)
      .join("\n");
  }
  return "";
}

/**
 * Parses an Eigna `/v1/chat/completions` body supporting both standard JSON
 * (`choices[0].message.content` + `choices[0].message.reasoning_content`) and SSE streams
 * (`data: {"choices":[{"delta":{"content":"...","reasoning_content":"..."}}]}`).
 */
export function parseChatCompletionResponse(rawText: string): {
  reply: string;
  reasoningContent: string | null;
} {
  const trimmed = rawText.trim();
  if (!trimmed) {
    throw new Error("Eigna model returned an empty reply.");
  }

  if (trimmed.startsWith("data:") || trimmed.startsWith("event:")) {
    let contentBuf = "";
    let reasoningBuf = "";
    let sawChunk = false;

    for (const rawLine of trimmed.split(/\r?\n/)) {
      const line = rawLine.trim();
      if (!line.startsWith("data:")) continue;
      const payload = line.slice("data:".length).trim();
      if (!payload || payload === "[DONE]") continue;
      const chunk = JSON.parse(payload) as {
        error?: { message?: string };
        choices?: Array<{
          delta?: { content?: unknown; reasoning_content?: unknown };
          message?: { content?: unknown; reasoning_content?: unknown };
        }>;
      };
      if (chunk.error?.message) {
        throw new Error(chunk.error.message);
      }
      sawChunk = true;
      const choice = chunk.choices?.[0];
      const source = choice?.delta ?? choice?.message;
      if (source) {
        if (typeof source.reasoning_content === "string") {
          reasoningBuf += source.reasoning_content;
        }
        contentBuf += extractTextParts(source.content);
      }
    }

    if (!sawChunk) {
      throw new Error("Eigna model stream contained no completion chunks.");
    }
    const reply = contentBuf.trim();
    if (!reply) {
      throw new Error("Eigna model returned an empty reply.");
    }
    const reasoningClean = reasoningBuf.trim();
    return {
      reply,
      reasoningContent: reasoningClean.length > 0 ? reasoningClean : null,
    };
  }

  const parsed = JSON.parse(trimmed) as {
    choices?: Array<{ message?: { content?: unknown; reasoning_content?: unknown } }>;
    error?: { message?: string };
  };
  if (parsed.error?.message) {
    throw new Error(parsed.error.message);
  }
  const message = parsed.choices?.[0]?.message;
  const reply = extractTextParts(message?.content).trim();
  if (!reply) {
    throw new Error("Eigna model returned an empty reply.");
  }
  const reasoningRaw =
    typeof message?.reasoning_content === "string" ? message.reasoning_content.trim() : "";
  return {
    reply,
    reasoningContent: reasoningRaw.length > 0 ? reasoningRaw : null,
  };
}

export async function sendEignaChatCompletion(params: {
  gatewayUrl: string;
  modelId?: string | null;
  orgSlug?: string | null;
  tier?: EignaModelTier;
  reasoningEffort?: ReasoningEffort;
  systemPrompt?: string | null;
  history: readonly ChatTurnMessage[];
  auth: {
    sessionCookie?: string | null;
    apiKey?: string | null;
    pqAuthHeaders?: Record<string, string> | null;
  };
  fetchImpl?: FetchLike;
}): Promise<ChatCompletionResult> {
  const fetchImpl = params.fetchImpl ?? fetch;
  const base = normalizeGatewayUrl(params.gatewayUrl);
  const url = base.endsWith("/v1")
    ? `${base}/chat/completions`
    : `${base}/v1/chat/completions`;
  const modelId = normalizeEignaModelId(params.modelId);
  const tier: EignaModelTier =
    params.tier ?? (modelId === DEFAULT_EIGNA_MODEL_ID ? "base" : "company");
  const rawEffort: ReasoningEffort =
    params.reasoningEffort ?? DEFAULT_REASONING_EFFORT;
  const reasoningEffort: "low" | "medium" | "high" =
    rawEffort === "none" || rawEffort === "low"
      ? "low"
      : rawEffort === "medium"
        ? "medium"
        : "high";
  const protocolUri = buildModelUri(params.orgSlug, modelId, tier);

  const headers: Record<string, string> = {
    Accept: "application/json",
    "Content-Type": "application/json",
    Origin: EIGNA_ORIGIN_HEADER,
    [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
  };
  if (protocolUri) {
    headers[EIGNA_URI_HEADER] = protocolUri;
  }
  if (params.auth.pqAuthHeaders && Object.keys(params.auth.pqAuthHeaders).length > 0) {
    Object.assign(headers, params.auth.pqAuthHeaders);
    delete headers.Authorization;
  } else if (params.auth.apiKey?.trim()) {
    headers.Authorization = `Bearer ${params.auth.apiKey.trim()}`;
  } else if (params.auth.sessionCookie?.trim()) {
    headers.Cookie = params.auth.sessionCookie.trim();
  } else {
    throw new Error("Sign in with Eigna to use Eigna models.");
  }

  const buildPayload = (foldSystem: boolean) => {
    const messages: Array<{ role: "user" | "assistant" | "system"; content: ChatWireContent }> = [];
    const sys = params.systemPrompt?.trim() ?? "";
    if (!foldSystem && sys) {
      messages.push({ role: "system", content: sys });
    }
    let folded = false;
    for (const msg of params.history.slice(-24)) {
      if (msg.role === "system") continue;
      const hasImages =
        msg.role === "user" &&
        Array.isArray(msg.attachedImageUris) &&
        msg.attachedImageUris.length > 0;
      if (!msg.content.trim() && !hasImages) continue;
      if (foldSystem && !folded && msg.role === "user" && sys) {
        folded = true;
        const foldedText = msg.content.trim()
          ? `Role context: ${sys}\n\n${msg.content}`
          : `Role context: ${sys}\n\nAnalyze the attached image.`;
        messages.push({
          role: "user",
          content: buildChatUserMessageContent(foldedText, msg.attachedImageUris),
        });
      } else if (msg.role === "user") {
        messages.push({
          role: "user",
          content: buildChatUserMessageContent(msg.content, msg.attachedImageUris),
        });
      } else {
        messages.push({ role: msg.role, content: msg.content });
      }
    }
    return { model: modelId, messages, reasoning_effort: reasoningEffort };
  };

  let resp = await fetchImpl(url, {
    method: "POST",
    headers,
    body: JSON.stringify(buildPayload(false)),
  });
  let body = await resp.text();

  if (resp.status === 400 && params.systemPrompt?.trim() && body.toLowerCase().includes("system")) {
    resp = await fetchImpl(url, {
      method: "POST",
      headers,
      body: JSON.stringify(buildPayload(true)),
    });
    body = await resp.text();
  }

  if (isModelWarmingResponse(resp.status, body)) {
    return {
      reply:
        "Your company model is waking up (~12 min). Switch to Eigna Base to keep working now.",
      reasoningContent: null,
      modelId,
      modelWarming: true,
      protocolUri,
    };
  }

  if (!resp.ok) {
    throw new Error(`Eigna gateway returned HTTP ${resp.status}.`);
  }

  const parsed = parseChatCompletionResponse(body);
  return {
    reply: parsed.reply,
    reasoningContent: parsed.reasoningContent,
    modelId,
    modelWarming: false,
    protocolUri,
  };
}

const VAULT_RECORD_ID_RE = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;
const VAULT_KIND_RE = /^[a-z][a-z0-9_-]{0,63}$/;
const PUBLIC_IDENTITY_KEYS = [
  "suite",
  "x25519_pk",
  "mlkem1024_pk",
  "ed25519_pk",
  "mldsa87_pk",
] as const;

export function isValidVaultRecordId(recordId: string): boolean {
  return VAULT_RECORD_ID_RE.test(recordId) && !recordId.includes("..");
}

function assertVaultSessionCookie(sessionCookie: string): string {
  const clean = sessionCookie.trim();
  if (!clean) {
    throw new Error("Session cookie is required for zero-knowledge vault sync.");
  }
  return clean;
}

function assertPublicIdentityOnly(publicIdentity: EignaPublicIdentity): void {
  const keys = Object.keys(publicIdentity as unknown as Record<string, unknown>);
  if (
    keys.length !== PUBLIC_IDENTITY_KEYS.length ||
    !PUBLIC_IDENTITY_KEYS.every((k) => keys.includes(k))
  ) {
    throw new Error("Public identity must contain only the five public PQ fields.");
  }
  if (publicIdentity.suite !== "eigna-v1") {
    throw new Error(`Unsupported vault key suite: ${publicIdentity.suite}`);
  }
}

export async function registerVaultPublicKey(
  gatewayUrl: string,
  sessionCookie: string,
  publicIdentity: EignaPublicIdentity,
  fetchImpl: FetchLike = fetch
): Promise<VaultPublicKeyRecord> {
  const cookie = assertVaultSessionCookie(sessionCookie);
  assertPublicIdentityOnly(publicIdentity);
  const base = normalizeGatewayUrl(gatewayUrl);
  const resp = await fetchImpl(`${base}/v1/vault/public-key`, {
    method: "PUT",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
      Cookie: cookie,
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
    body: JSON.stringify({ public_identity: publicIdentity }),
  });
  const body = await resp.text();
  if (resp.status !== 200) {
    throw new Error(`Vault public-key registration returned HTTP ${resp.status}.`);
  }
  return JSON.parse(body) as VaultPublicKeyRecord;
}

export async function fetchVaultPublicKey(
  gatewayUrl: string,
  sessionCookie: string,
  fetchImpl: FetchLike = fetch
): Promise<VaultPublicKeyRecord | null> {
  const cookie = assertVaultSessionCookie(sessionCookie);
  const base = normalizeGatewayUrl(gatewayUrl);
  const resp = await fetchImpl(`${base}/v1/vault/public-key`, {
    method: "GET",
    headers: {
      Accept: "application/json",
      Cookie: cookie,
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
  });
  if (resp.status === 404) {
    return null;
  }
  const body = await resp.text();
  if (resp.status !== 200) {
    throw new Error(`Vault public-key fetch returned HTTP ${resp.status}.`);
  }
  return JSON.parse(body) as VaultPublicKeyRecord;
}

export async function putVaultEncryptedRecord(
  gatewayUrl: string,
  sessionCookie: string,
  recordId: string,
  kind: VaultRecordKind,
  envelope: EignaEnvelope,
  fetchImpl: FetchLike = fetch
): Promise<VaultRecordSummary> {
  const cookie = assertVaultSessionCookie(sessionCookie);
  if (!isValidVaultRecordId(recordId)) {
    throw new Error(`Invalid vault record_id: ${recordId}`);
  }
  if (!VAULT_KIND_RE.test(kind)) {
    throw new Error(`Invalid vault record kind: ${kind}`);
  }
  if (envelope.schema !== "eigna-envelope-v1" || envelope.suite !== "eigna-v1") {
    throw new Error("Vault records require a sealed eigna-envelope-v1 ciphertext envelope.");
  }
  const base = normalizeGatewayUrl(gatewayUrl);
  const resp = await fetchImpl(`${base}/v1/vault/records/${recordId}`, {
    method: "PUT",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
      Cookie: cookie,
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
    body: JSON.stringify({ kind, envelope }),
  });
  const body = await resp.text();
  if (resp.status !== 200) {
    throw new Error(`Vault record upload returned HTTP ${resp.status}.`);
  }
  return JSON.parse(body) as VaultRecordSummary;
}

export async function listVaultEncryptedRecords(
  gatewayUrl: string,
  sessionCookie: string,
  options?: { kind?: VaultRecordKind; limit?: number },
  fetchImpl: FetchLike = fetch
): Promise<VaultRecordSummary[]> {
  const cookie = assertVaultSessionCookie(sessionCookie);
  const base = normalizeGatewayUrl(gatewayUrl);
  const params: string[] = [];
  if (options?.kind) {
    params.push(`kind=${encodeURIComponent(options.kind)}`);
  }
  if (typeof options?.limit === "number") {
    const clamped = Math.max(1, Math.min(100, Math.floor(options.limit)));
    params.push(`limit=${clamped}`);
  }
  const query = params.length > 0 ? `?${params.join("&")}` : "";
  const resp = await fetchImpl(`${base}/v1/vault/records${query}`, {
    method: "GET",
    headers: {
      Accept: "application/json",
      Cookie: cookie,
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
  });
  const body = await resp.text();
  if (resp.status !== 200) {
    throw new Error(`Vault record list returned HTTP ${resp.status}.`);
  }
  const parsed = JSON.parse(body) as { object?: string; data?: VaultRecordSummary[] };
  if (parsed.object !== "list" || !Array.isArray(parsed.data)) {
    throw new Error("Unexpected vault record list payload.");
  }
  return parsed.data;
}

export async function getVaultEncryptedRecord(
  gatewayUrl: string,
  sessionCookie: string,
  recordId: string,
  fetchImpl: FetchLike = fetch
): Promise<VaultRecordFull | null> {
  const cookie = assertVaultSessionCookie(sessionCookie);
  if (!isValidVaultRecordId(recordId)) {
    throw new Error(`Invalid vault record_id: ${recordId}`);
  }
  const base = normalizeGatewayUrl(gatewayUrl);
  const resp = await fetchImpl(`${base}/v1/vault/records/${recordId}`, {
    method: "GET",
    headers: {
      Accept: "application/json",
      Cookie: cookie,
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
  });
  if (resp.status === 404) {
    return null;
  }
  const body = await resp.text();
  if (resp.status !== 200) {
    throw new Error(`Vault record fetch returned HTTP ${resp.status}.`);
  }
  return JSON.parse(body) as VaultRecordFull;
}

export async function deleteVaultEncryptedRecord(
  gatewayUrl: string,
  sessionCookie: string,
  recordId: string,
  fetchImpl: FetchLike = fetch
): Promise<boolean> {
  const cookie = assertVaultSessionCookie(sessionCookie);
  if (!isValidVaultRecordId(recordId)) {
    throw new Error(`Invalid vault record_id: ${recordId}`);
  }
  const base = normalizeGatewayUrl(gatewayUrl);
  const resp = await fetchImpl(`${base}/v1/vault/records/${recordId}`, {
    method: "DELETE",
    headers: {
      Accept: "application/json",
      Cookie: cookie,
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
  });
  if (resp.status === 404) {
    return false;
  }
  const body = await resp.text();
  if (resp.status !== 200) {
    throw new Error(`Vault record delete returned HTTP ${resp.status}.`);
  }
  const parsed = JSON.parse(body) as { deleted?: boolean; record_id?: string };
  return parsed.deleted === true && parsed.record_id === recordId;
}

// ============================================================================
// Organization Brand Theme (`/v1/settings/theme`)
// ============================================================================

export const SETTINGS_THEME_PATH = "/v1/settings/theme";

export interface OrgThemeState {
  org_id: string;
  theme: BrandThemePalette | null;
}

export type OrgThemeErrorKind =
  | "unauthorized"
  | "forbidden"
  | "conflict"
  | "invalid"
  | "other";

export class OrgThemeApiError extends Error {
  readonly status: number;
  readonly kind: OrgThemeErrorKind;

  constructor(status: number, kind: OrgThemeErrorKind, message: string) {
    super(message);
    this.name = "OrgThemeApiError";
    this.status = status;
    this.kind = kind;
  }
}

function gatewayRootBase(gatewayUrl: string): string {
  const base = normalizeGatewayUrl(gatewayUrl);
  return base.endsWith("/v1") ? base.slice(0, -3) : base;
}

function buildGatewayAuthHeaders(
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  hasJsonBody: boolean
): Record<string, string> {
  const headers: Record<string, string> = {
    Accept: "application/json",
    Origin: EIGNA_ORIGIN_HEADER,
    [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
  };
  if (hasJsonBody) {
    headers["Content-Type"] = "application/json";
  }
  const cookie = auth.sessionCookie?.trim();
  if (cookie) {
    headers.Cookie = cookie;
    return headers;
  }
  const key = auth.apiKey?.trim();
  if (key) {
    headers.Authorization = `Bearer ${key}`;
    return headers;
  }
  throw new Error(EIGNA_SESSION_EXPIRED_MSG);
}

export function parseOrgThemeStateResponse(rawText: string): OrgThemeState {
  const parsed = JSON.parse(rawText) as {
    org_id?: unknown;
    theme?: BrandThemePalette | null;
  };
  const orgId = typeof parsed.org_id === "string" ? parsed.org_id : "";
  if (!parsed.theme) {
    return { org_id: orgId, theme: null };
  }
  const check = validateBrandThemePalette(parsed.theme);
  if (!check.ok) {
    throw new OrgThemeApiError(400, "invalid", check.error);
  }
  return { org_id: orgId, theme: check.value };
}

function parseOrgThemeHttpError(status: number, rawBody: string): OrgThemeApiError {
  let code = "";
  try {
    const parsed = JSON.parse(rawBody) as { error?: { code?: string } };
    code = (parsed.error?.code ?? "").trim().toLowerCase();
  } catch {
    // Ignore non-JSON error bodies.
  }
  if (status === 401) {
    return new OrgThemeApiError(401, "unauthorized", EIGNA_SESSION_EXPIRED_MSG);
  }
  if (status === 403) {
    return new OrgThemeApiError(
      403,
      "forbidden",
      "Only organization admins can change the company theme."
    );
  }
  if (status === 409 || code === "theme_conflict") {
    return new OrgThemeApiError(
      409,
      "conflict",
      "Another admin updated this organization's theme. Loaded the latest colors; review and save again."
    );
  }
  if (status === 400) {
    return new OrgThemeApiError(
      400,
      "invalid",
      "Invalid theme palette. Use #RRGGBB hex colors."
    );
  }
  return new OrgThemeApiError(
    status,
    "other",
    `Organization theme request failed (HTTP ${status}).`
  );
}

/**
 * Fetches the active organization's live brand theme via `GET /v1/settings/theme`.
 */
export async function fetchOrgBrandTheme(
  gatewayUrl: string,
  sessionCookie: string,
  fetchImpl: FetchLike = fetch
): Promise<OrgThemeState> {
  const cookie = sessionCookie.trim();
  if (!cookie) {
    throw new OrgThemeApiError(401, "unauthorized", EIGNA_SESSION_EXPIRED_MSG);
  }
  const url = `${gatewayRootBase(gatewayUrl)}${SETTINGS_THEME_PATH}`;
  const resp = await fetchImpl(url, {
    method: "GET",
    headers: {
      Accept: "application/json",
      Cookie: cookie,
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
  });
  const body = await resp.text();
  if (!resp.ok) {
    throw parseOrgThemeHttpError(resp.status, body);
  }
  return parseOrgThemeStateResponse(body);
}

/**
 * Saves or resets (`theme: null`) the active organization's brand theme via
 * `PUT /v1/settings/theme` with optimistic concurrency (`expected`).
 */
export async function putOrgBrandTheme(
  gatewayUrl: string,
  sessionCookie: string,
  theme: BrandThemePalette | null,
  expected: BrandThemePalette | null,
  fetchImpl: FetchLike = fetch
): Promise<OrgThemeState> {
  const cookie = sessionCookie.trim();
  if (!cookie) {
    throw new OrgThemeApiError(401, "unauthorized", EIGNA_SESSION_EXPIRED_MSG);
  }
  let validatedTheme: BrandThemePalette | null = null;
  if (theme) {
    const check = validateBrandThemePalette(theme);
    if (!check.ok) {
      throw new OrgThemeApiError(400, "invalid", check.error);
    }
    validatedTheme = check.value;
  }
  let validatedExpected: BrandThemePalette | null = null;
  if (expected) {
    const check = validateBrandThemePalette(expected);
    if (!check.ok) {
      throw new OrgThemeApiError(400, "invalid", check.error);
    }
    validatedExpected = check.value;
  }

  const url = `${gatewayRootBase(gatewayUrl)}${SETTINGS_THEME_PATH}`;
  const resp = await fetchImpl(url, {
    method: "PUT",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
      Cookie: cookie,
      Origin: EIGNA_ORIGIN_HEADER,
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
    },
    body: JSON.stringify({
      theme: validatedTheme,
      expected: validatedExpected,
    }),
  });
  const body = await resp.text();
  if (!resp.ok) {
    throw parseOrgThemeHttpError(resp.status, body);
  }
  return parseOrgThemeStateResponse(body);
}

// ============================================================================
// Custom Bot Avatar Generation (`POST /v1/bots/avatar`)
// ============================================================================

export const BOTS_AVATAR_PATH = "/v1/bots/avatar";

export interface GenerateBotAvatarResponse {
  image_b64: string;
  mime_type: string;
}

function stripDataUriBase64(raw: string): string {
  const trimmed = raw.trim();
  if (trimmed.startsWith("data:")) {
    const idx = trimmed.indexOf(";base64,");
    if (idx !== -1) {
      return trimmed.slice(idx + ";base64,".length).trim();
    }
  }
  return trimmed;
}

export async function generateBotAvatar(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  prompt: string,
  fetchImpl: FetchLike = fetch
): Promise<GenerateBotAvatarResponse> {
  const cleanPrompt = prompt.trim().slice(0, 400);
  if (!cleanPrompt) {
    throw new Error("Describe your Bot's look before generating.");
  }
  const url = `${gatewayRootBase(gatewayUrl)}${BOTS_AVATAR_PATH}`;
  const resp = await fetchImpl(url, {
    method: "POST",
    headers: buildGatewayAuthHeaders(auth, true),
    body: JSON.stringify({ prompt: cleanPrompt }),
  });
  const body = await resp.text();
  if (resp.status === 401) {
    throw new Error(EIGNA_SESSION_EXPIRED_MSG);
  }
  if (!resp.ok) {
    throw new Error(`Avatar generation returned HTTP ${resp.status}.`);
  }
  const parsed = JSON.parse(body) as {
    image_b64?: string;
    mime_type?: string;
  };
  const cleanB64 = stripDataUriBase64(parsed.image_b64 ?? "");
  if (!cleanB64) {
    throw new Error("Avatar generation returned an empty image.");
  }
  return {
    image_b64: cleanB64,
    mime_type: parsed.mime_type?.trim() || "image/png",
  };
}

// ============================================================================
// Duplex Bot Voice (`kata-voice-duplex-v1`), Voice Catalog & Owner Voice Cloning
// ============================================================================

export const BOT_VOICES_PATH = "/v1/bots/voices";
export const BOT_VOICES_CLONE_PATH = "/v1/bots/voices/clone";
export const BOT_VOICE_SPEECH_PATH = "/v1/bots/voice/speech";
export const BOT_VOICE_DUPLEX_PATH = "/v1/bots/voice/duplex";
export const DEFAULT_DUPLEX_MODEL_ID = "kata-voice-duplex-v1";
export const BUILTIN_VOICE_ARIA = "eigna-aria";
export const BUILTIN_VOICE_ATLAS = "eigna-atlas";
export const DEFAULT_VOICE_PREVIEW_LINE =
  "Hello, this is your Eigna Bot voice ready for live duplex conversation.";

export const MIN_CLONE_AUDIO_BYTES = 1024;
export const MAX_CLONE_AUDIO_BYTES = 8 * 1024 * 1024;

export interface BotVoiceProfile {
  id: string;
  name: string;
  origin: "builtin" | "cloned";
  language: string;
  description: string;
}

export const BUILTIN_BOT_VOICES: readonly BotVoiceProfile[] = [
  {
    id: BUILTIN_VOICE_ARIA,
    name: "Aria",
    origin: "builtin",
    language: "Multilingual",
    description: "Warm, articulate studio voice",
  },
  {
    id: BUILTIN_VOICE_ATLAS,
    name: "Atlas",
    origin: "builtin",
    language: "Multilingual",
    description: "Calm, grounded studio baritone",
  },
];

export interface BotSpeechResponse {
  audio_b64: string;
  mime_type: string;
  voice_id: string;
  voice_engine?: string | null;
}

export interface DuplexVoiceTurnResponse {
  text: string;
  audio_b64: string;
  mime_type: string;
  voice_id: string;
  model: string;
}

function estimateBase64Bytes(cleanB64: string): number {
  const noWs = cleanB64.replace(/\s+/g, "");
  if (!noWs) return 0;
  const padding = noWs.endsWith("==") ? 2 : noWs.endsWith("=") ? 1 : 0;
  return Math.max(0, Math.floor((noWs.length * 3) / 4) - padding);
}

function extractGatewayVoiceError(status: number, body: string): string {
  if (status === 401) {
    return EIGNA_SESSION_EXPIRED_MSG;
  }
  try {
    const parsed = JSON.parse(body) as {
      error?: { code?: string; message?: string };
    };
    const msg = (parsed.error?.message ?? parsed.error?.code ?? "").trim();
    switch (msg) {
      case "voice_studio_unavailable":
        return "Voice studio is temporarily unavailable. Try again shortly.";
      case "voice_duplex_unavailable":
        return "Duplex voice service is temporarily unavailable. Try again shortly.";
      case "rate_limited":
        return "Voice rate limit reached. Wait a moment and retry.";
      case "audio_too_large":
        return "Audio sample is too large (max 8 MB).";
      case "invalid_audio":
        return "Audio sample must be at least 1 KB of valid audio.";
      case "invalid_voice_name":
        return "Enter a valid voice name (1 to 64 characters).";
      case "forbidden_voice":
        return "Selected voice is not authorized for this workspace.";
      default:
        if (msg) return `Voice request failed (HTTP ${status}): ${msg}`;
    }
  } catch {
    // Ignore non-JSON body.
  }
  return `Voice request failed (HTTP ${status}).`;
}

/**
 * Fetches built-in (`Aria`, `Atlas`) plus org-cloned voices from `GET /v1/bots/voices`.
 */
export async function fetchBotVoices(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  fetchImpl: FetchLike = fetch
): Promise<BotVoiceProfile[]> {
  const url = `${gatewayRootBase(gatewayUrl)}${BOT_VOICES_PATH}`;
  const resp = await fetchImpl(url, {
    method: "GET",
    headers: buildGatewayAuthHeaders(auth, false),
  });
  const body = await resp.text();
  if (!resp.ok) {
    throw new Error(extractGatewayVoiceError(resp.status, body));
  }
  const parsed = JSON.parse(body) as { voices?: Array<Record<string, unknown>> };
  const list = Array.isArray(parsed.voices) ? parsed.voices : [];
  if (list.length === 0) {
    return BUILTIN_BOT_VOICES.map((v) => ({ ...v }));
  }
  return list
    .map((item): BotVoiceProfile => {
      const originRaw = String(item.origin ?? "builtin").toLowerCase();
      return {
        id: String(item.id ?? "").trim(),
        name: String(item.name ?? "Voice").trim(),
        origin: originRaw === "cloned" ? "cloned" : "builtin",
        language: String(item.language ?? "Multilingual").trim() || "Multilingual",
        description:
          typeof item.description === "string" && item.description.trim()
            ? item.description.trim()
            : originRaw === "cloned"
              ? "Custom organization voice"
              : "Studio voice",
      };
    })
    .filter((v) => v.id.length > 0);
}

/**
 * Clones an owner voice sample via `POST /v1/bots/voices/clone`.
 */
export async function cloneOwnerVoice(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  params: {
    name: string;
    audioB64: string;
    refText?: string | null;
    language?: string | null;
  },
  fetchImpl: FetchLike = fetch
): Promise<BotVoiceProfile> {
  const cleanName = params.name.replace(/\s+/g, " ").trim().slice(0, 64);
  if (!cleanName) {
    throw new Error("Enter a voice name before cloning.");
  }
  const cleanAudioB64 = stripDataUriBase64(params.audioB64).replace(/\s+/g, "");
  const approxBytes = estimateBase64Bytes(cleanAudioB64);
  if (approxBytes < MIN_CLONE_AUDIO_BYTES) {
    throw new Error("Upload a voice clip of at least 3 seconds (min 1 KB).");
  }
  if (approxBytes > MAX_CLONE_AUDIO_BYTES) {
    throw new Error("Voice sample exceeds the 8 MB limit. Trim to 6 to 15 seconds.");
  }
  const payload: Record<string, unknown> = {
    name: cleanName,
    audio_b64: cleanAudioB64,
  };
  const cleanRef = params.refText?.trim().slice(0, 1000);
  if (cleanRef) payload.ref_text = cleanRef;
  const cleanLang = params.language?.trim().slice(0, 32);
  if (cleanLang) payload.language = cleanLang;

  const url = `${gatewayRootBase(gatewayUrl)}${BOT_VOICES_CLONE_PATH}`;
  const resp = await fetchImpl(url, {
    method: "POST",
    headers: buildGatewayAuthHeaders(auth, true),
    body: JSON.stringify(payload),
  });
  const body = await resp.text();
  if (resp.status !== 200 && resp.status !== 201) {
    throw new Error(extractGatewayVoiceError(resp.status, body));
  }
  const parsed = JSON.parse(body) as {
    id?: string;
    name?: string;
    origin?: string;
    language?: string;
  };
  const id = (parsed.id ?? "").trim();
  if (!id) {
    throw new Error("Invalid /v1/bots/voices/clone response.");
  }
  return {
    id,
    name: (parsed.name ?? cleanName).trim() || cleanName,
    origin: parsed.origin?.toLowerCase() === "builtin" ? "builtin" : "cloned",
    language: (parsed.language ?? "Multilingual").trim() || "Multilingual",
    description: "Custom organization voice",
  };
}

/**
 * Synthesizes spoken WAV audio for a preview or chat message via `POST /v1/bots/voice/speech`.
 */
export async function synthesizeBotSpeech(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  params: {
    text: string;
    voiceId?: string | null;
    language?: string | null;
    speed?: number;
  },
  fetchImpl: FetchLike = fetch
): Promise<BotSpeechResponse> {
  const cleanText = params.text.trim().slice(0, 1200);
  if (!cleanText) {
    throw new Error("Nothing to speak for this message.");
  }
  const voiceId = params.voiceId?.trim() || BUILTIN_VOICE_ARIA;
  const payload: Record<string, unknown> = {
    text: cleanText,
    voice_id: voiceId,
  };
  const cleanLang = params.language?.trim().slice(0, 32);
  if (cleanLang) payload.language = cleanLang;
  if (
    typeof params.speed === "number" &&
    Number.isFinite(params.speed) &&
    params.speed >= 0.5 &&
    params.speed <= 1.5
  ) {
    payload.speed = params.speed;
  }

  const url = `${gatewayRootBase(gatewayUrl)}${BOT_VOICE_SPEECH_PATH}`;
  const resp = await fetchImpl(url, {
    method: "POST",
    headers: buildGatewayAuthHeaders(auth, true),
    body: JSON.stringify(payload),
  });
  const body = await resp.text();
  if (!resp.ok) {
    throw new Error(extractGatewayVoiceError(resp.status, body));
  }
  const parsed = JSON.parse(body) as {
    audio_b64?: string;
    mime_type?: string;
    voice_id?: string;
    voice_engine?: string | null;
  };
  const audioB64 = stripDataUriBase64(parsed.audio_b64 ?? "");
  if (!audioB64) {
    throw new Error("Voice studio returned empty audio.");
  }
  return {
    audio_b64: audioB64,
    mime_type: parsed.mime_type?.trim() || "audio/wav",
    voice_id: parsed.voice_id?.trim() || voiceId,
    voice_engine: parsed.voice_engine ?? null,
  };
}

/**
 * Runs a live Duplex Voice turn via `POST /v1/bots/voice/duplex` returning both text and WAV audio.
 */
export async function runDuplexVoiceTurn(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  params: {
    botName: string;
    instructions?: string | null;
    voiceId?: string | null;
    language?: string | null;
    messages: ReadonlyArray<{ role: "user" | "assistant" | "system"; content: string }>;
  },
  fetchImpl: FetchLike = fetch
): Promise<DuplexVoiceTurnResponse> {
  const cleanName = params.botName.replace(/\s+/g, " ").trim().slice(0, 80) || "Eigna Bot";
  const voiceId = params.voiceId?.trim() || BUILTIN_VOICE_ARIA;
  const boundedMessages = params.messages
    .filter((m) => (m.role === "user" || m.role === "assistant") && m.content.trim().length > 0)
    .slice(-20)
    .map((m) => ({
      role: m.role as "user" | "assistant",
      content: m.content.trim().slice(0, 4000),
    }));
  if (boundedMessages.length === 0) {
    throw new Error("Enter a message before starting a duplex voice turn.");
  }
  const payload: Record<string, unknown> = {
    bot_name: cleanName,
    voice_id: voiceId,
    messages: boundedMessages,
  };
  const cleanInstructions = params.instructions?.trim().slice(0, 1000);
  if (cleanInstructions) payload.instructions = cleanInstructions;
  const cleanLang = params.language?.trim().slice(0, 32);
  if (cleanLang) payload.language = cleanLang;

  const url = `${gatewayRootBase(gatewayUrl)}${BOT_VOICE_DUPLEX_PATH}`;
  const resp = await fetchImpl(url, {
    method: "POST",
    headers: buildGatewayAuthHeaders(auth, true),
    body: JSON.stringify(payload),
  });
  const body = await resp.text();
  if (!resp.ok) {
    throw new Error(extractGatewayVoiceError(resp.status, body));
  }
  const parsed = JSON.parse(body) as {
    text?: string;
    audio_b64?: string;
    mime_type?: string;
    voice_id?: string;
    model?: string;
  };
  const replyText = (parsed.text ?? "").trim();
  if (!replyText) {
    throw new Error("Duplex voice returned an empty reply.");
  }
  return {
    text: replyText,
    audio_b64: stripDataUriBase64(parsed.audio_b64 ?? ""),
    mime_type: parsed.mime_type?.trim() || "audio/wav",
    voice_id: parsed.voice_id?.trim() || voiceId,
    model: parsed.model?.trim() || DEFAULT_DUPLEX_MODEL_ID,
  };
}

// ── 1-Click Browser OAuth Plugins (`/v1/plugins/oauth/*`) ─────────────────────────────────────────

export const MOBILE_PLUGIN_OAUTH_REDIRECT_URI = "eigna-bots://oauth/callback";
export const PLUGIN_OAUTH_PROVIDERS_PATH = "/v1/plugins/oauth/providers";
export const PLUGIN_OAUTH_EXCHANGE_PATH = "/v1/plugins/oauth/exchange";

export interface PluginOAuthProviderInfo {
  slug: string;
  name: string;
  configured: boolean;
  callback_url: string;
  scopes: string[];
}

export interface PluginOAuthStartResponse {
  authorize_url: string;
  state: string;
  expires_in_secs: number;
}

export interface PluginOAuthExchangeResponse {
  provider: string;
  access_token: string;
  refresh_token?: string | null;
  expires_in_secs?: number | null;
  scope?: string | null;
  account_label: string;
}

export interface PluginOAuthRefreshResponse {
  access_token: string;
  refresh_token?: string | null;
  expires_in_secs?: number | null;
  scope?: string | null;
}

export type ParsedPluginOAuthCallback =
  | {
      kind: "handoff";
      handoffCode: string;
      provider: string;
      account: string | null;
    }
  | {
      kind: "error";
      error: string;
      provider: string | null;
    };

export class PluginOAuthNotConfiguredError extends Error {
  readonly provider: string;
  readonly callbackUrl: string | null;

  constructor(provider: string, callbackUrl: string | null, message?: string) {
    const display = oauthProviderDisplay(provider);
    super(
      message ||
        `1-click browser connect for ${display} is not enabled on this server yet. Use Advanced below to connect manually.`
    );
    this.name = "PluginOAuthNotConfiguredError";
    this.provider = provider;
    this.callbackUrl = callbackUrl;
  }
}

export function oauthProviderDisplay(slug: string): string {
  switch (slug.trim().toLowerCase()) {
    case "gmail":
    case "google":
      return "Google";
    case "github":
      return "GitHub";
    case "slack":
      return "Slack";
    case "linear":
      return "Linear";
    case "stripe":
      return "Stripe";
    default:
      return "Provider";
  }
}

export function oauthProviderCtaLabel(slug: string): string {
  return `Continue with ${oauthProviderDisplay(slug)}`;
}

/**
 * Parses `eigna-bots://oauth/callback?handoff_code=...&provider=...&account=...`
 * (or `?error=...&provider=...`) deep-link callbacks returned by the Eigna OAuth broker.
 */
export function parsePluginOAuthCallbackUrl(
  rawUrl: string
): ParsedPluginOAuthCallback | null {
  const trimmed = (rawUrl ?? "").trim();
  if (!trimmed.toLowerCase().startsWith("eigna-bots://oauth/callback")) {
    return null;
  }
  const qIdx = trimmed.indexOf("?");
  if (qIdx < 0) return null;
  const params = new URLSearchParams(trimmed.slice(qIdx + 1));
  const error = params.get("error")?.trim() ?? "";
  const provider = params.get("provider")?.trim().toLowerCase() ?? "";
  if (error) {
    return {
      kind: "error",
      error,
      provider: provider || null,
    };
  }
  const handoffCode = params.get("handoff_code")?.trim() ?? "";
  if (!handoffCode) return null;
  const account = params.get("account")?.trim() || null;
  return {
    kind: "handoff",
    handoffCode,
    provider: provider || "plugin",
    account,
  };
}

function parsePluginOAuthError(
  status: number,
  body: string,
  providerHint?: string
): Error {
  try {
    const parsed = JSON.parse(body) as {
      error?: string | { code?: string; message?: string };
      provider?: string;
      callback_url?: string;
      message?: string;
    };
    const errCode =
      typeof parsed.error === "string"
        ? parsed.error
        : parsed.error?.code ?? "";
    const msg =
      parsed.message?.trim() ||
      (typeof parsed.error === "object" ? parsed.error?.message?.trim() : "") ||
      "";
    if (status === 503 && errCode === "oauth_provider_not_configured") {
      const prov = parsed.provider || providerHint || "plugin";
      const display = oauthProviderDisplay(prov);
      return new PluginOAuthNotConfiguredError(
        prov,
        parsed.callback_url ?? null,
        `1-click browser connect for ${display} is not enabled on this server yet. Use Advanced below to connect manually.`
      );
    }
    if (status === 401 || status === 403) {
      return new Error(msg || EIGNA_SESSION_EXPIRED_MSG);
    }
    if (msg) return new Error(msg);
  } catch {
    // ignore non-JSON body
  }
  if (status === 401 || status === 403) {
    return new Error(EIGNA_SESSION_EXPIRED_MSG);
  }
  return new Error(`OAuth broker returned HTTP ${status}.`);
}

export async function fetchPluginOAuthProviders(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  fetchImpl: FetchLike = fetch
): Promise<PluginOAuthProviderInfo[]> {
  const url = `${gatewayRootBase(gatewayUrl)}${PLUGIN_OAUTH_PROVIDERS_PATH}`;
  const resp = await fetchImpl(url, {
    method: "GET",
    headers: buildGatewayAuthHeaders(auth, false),
  });
  const body = await resp.text();
  if (!resp.ok) {
    throw parsePluginOAuthError(resp.status, body);
  }
  const parsed = JSON.parse(body) as { providers?: PluginOAuthProviderInfo[] };
  return Array.isArray(parsed.providers) ? parsed.providers : [];
}

export async function startPluginOAuth(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  provider: string,
  redirectUri: string = MOBILE_PLUGIN_OAUTH_REDIRECT_URI,
  fetchImpl: FetchLike = fetch
): Promise<PluginOAuthStartResponse> {
  const slug = provider.trim().toLowerCase();
  const url = `${gatewayRootBase(gatewayUrl)}/v1/plugins/oauth/${encodeURIComponent(slug)}/start`;
  const resp = await fetchImpl(url, {
    method: "POST",
    headers: buildGatewayAuthHeaders(auth, true),
    body: JSON.stringify({ redirect_uri: redirectUri }),
  });
  const body = await resp.text();
  if (!resp.ok) {
    throw parsePluginOAuthError(resp.status, body, slug);
  }
  return JSON.parse(body) as PluginOAuthStartResponse;
}

export async function exchangePluginOAuthHandoff(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  handoffCode: string,
  fetchImpl: FetchLike = fetch
): Promise<PluginOAuthExchangeResponse> {
  const url = `${gatewayRootBase(gatewayUrl)}${PLUGIN_OAUTH_EXCHANGE_PATH}`;
  const resp = await fetchImpl(url, {
    method: "POST",
    headers: buildGatewayAuthHeaders(auth, true),
    body: JSON.stringify({ handoff_code: handoffCode.trim() }),
  });
  const body = await resp.text();
  if (!resp.ok) {
    throw parsePluginOAuthError(resp.status, body);
  }
  return JSON.parse(body) as PluginOAuthExchangeResponse;
}

export async function refreshPluginOAuthToken(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  provider: string,
  refreshToken: string,
  fetchImpl: FetchLike = fetch
): Promise<PluginOAuthRefreshResponse> {
  const slug = provider.trim().toLowerCase();
  const url = `${gatewayRootBase(gatewayUrl)}/v1/plugins/oauth/${encodeURIComponent(slug)}/refresh`;
  const resp = await fetchImpl(url, {
    method: "POST",
    headers: buildGatewayAuthHeaders(auth, true),
    body: JSON.stringify({ refresh_token: refreshToken.trim() }),
  });
  const body = await resp.text();
  if (!resp.ok) {
    throw parsePluginOAuthError(resp.status, body, slug);
  }
  return JSON.parse(body) as PluginOAuthRefreshResponse;
}
