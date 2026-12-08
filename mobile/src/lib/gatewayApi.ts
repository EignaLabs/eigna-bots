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
    const messages: ChatTurnMessage[] = [];
    const sys = params.systemPrompt?.trim() ?? "";
    if (!foldSystem && sys) {
      messages.push({ role: "system", content: sys });
    }
    let folded = false;
    for (const msg of params.history.slice(-24)) {
      if (msg.role === "system") continue;
      if (!msg.content.trim()) continue;
      if (foldSystem && !folded && msg.role === "user" && sys) {
        folded = true;
        messages.push({ role: "user", content: `Role context: ${sys}\n\n${msg.content}` });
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
