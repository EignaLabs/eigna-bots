import {
  base64UrlEncode,
  EIGNA_SESSION_EXPIRED_MSG,
  EignaAccount,
  HandoffExchangeOutcome,
} from "./gatewayApi";
import type { KeyValueStore } from "./storage";

export const HQ_ENTITLEMENT_SCHEMA = "eigna-workspace-entitlement-v1";
const KEY_DEVICE_SECRET = "eigna_device_hmac_secret";
const KEY_ENTITLEMENT = "eigna_workspace_entitlement_v1";
const KEY_SESSION_COOKIE = "eigna_session_cookie";
const KEY_API_KEY = "eigna_api_key";

export interface HqEntitlementReceipt {
  schema: typeof HQ_ENTITLEMENT_SCHEMA;
  userId: string;
  email: string;
  orgId: string;
  orgSlug: string;
  orgName: string;
  approved: true;
  issuedAt: number;
  account: EignaAccount;
  mac: string;
}

export type ApprovalGateStatus =
  | { state: "locked"; reason: string | null }
  | { state: "denied"; code: string; message: string }
  | {
      state: "approved";
      account: EignaAccount;
      sessionCookie: string | null;
      offlineCached: boolean;
    };

async function computeHmacSha256(secretHex: string, payload: string): Promise<string> {
  const enc = new TextEncoder();
  const keyData = enc.encode(secretHex);
  const msgData = enc.encode(payload);

  if (globalThis.crypto?.subtle) {
    const key = await globalThis.crypto.subtle.importKey(
      "raw",
      keyData,
      { name: "HMAC", hash: "SHA-256" },
      false,
      ["sign"]
    );
    const sig = await globalThis.crypto.subtle.sign("HMAC", key, msgData);
    return base64UrlEncode(new Uint8Array(sig));
  }

  // Fallback for RN runtimes without WebCrypto Subtle: keyed SHA-256 via expo-crypto.
  const ExpoCrypto = await import("expo-crypto");
  return ExpoCrypto.digestStringAsync(
    ExpoCrypto.CryptoDigestAlgorithm.SHA256,
    `${secretHex}:${payload}`
  );
}

async function getOrCreateDeviceSecret(store: KeyValueStore): Promise<string> {
  const existing = await store.getItem(KEY_DEVICE_SECRET);
  if (existing && existing.length >= 32) {
    return existing;
  }
  const bytes = new Uint8Array(32);
  if (globalThis.crypto?.getRandomValues) {
    globalThis.crypto.getRandomValues(bytes);
  } else {
    const ExpoCrypto = await import("expo-crypto");
    const generated = ExpoCrypto.getRandomBytes(32);
    bytes.set(generated);
  }
  const secret = base64UrlEncode(bytes);
  await store.setItem(KEY_DEVICE_SECRET, secret);
  return secret;
}

function canonicalEntitlementPayload(fields: {
  userId: string;
  email: string;
  orgId: string;
  orgSlug: string;
  orgName: string;
  approved: boolean;
  issuedAt: number;
}): string {
  return [
    HQ_ENTITLEMENT_SCHEMA,
    fields.userId,
    fields.email.toLowerCase(),
    fields.orgId,
    fields.orgSlug.toLowerCase(),
    fields.orgName,
    fields.approved ? "approved" : "denied",
    String(fields.issuedAt),
  ].join("|");
}

/**
 * Evaluates a gateway handoff exchange outcome under the Strict Workspace Admin Approval Gate:
 * - Refused (`403 company_not_approved` / `denied`) -> locks workspace with zero offline bypass.
 * - Complete (`200` with `account.approved === true`) -> seals verified entitlement into SecureStore.
 */
export async function applyHandoffOutcomeToGate(
  store: KeyValueStore,
  outcome: HandoffExchangeOutcome,
  nowMs: number = Date.now()
): Promise<ApprovalGateStatus> {
  if (outcome.kind === "refused") {
    await clearApprovedEntitlement(store);
    return {
      state: "denied",
      code: outcome.code,
      message: outcome.message,
    };
  }

  if (outcome.kind === "pending") {
    return {
      state: "locked",
      reason:
        outcome.status === "onboarding_required"
          ? "Finish workspace setup at app.eigna.ai to unlock Eigna Bots."
          : null,
    };
  }

  if (!outcome.account.approved) {
    await clearApprovedEntitlement(store);
    return {
      state: "denied",
      code: "company_not_approved",
      message:
        "This account does not have access yet. Join the waitlist at eigna.ai/waitlist.",
    };
  }

  const cleanCookie = (outcome.sessionCookie ?? "").trim();
  if (!cleanCookie) {
    await clearApprovedEntitlement(store);
    return {
      state: "locked",
      reason: "Sign-in did not return an active session. Tap Sign in with Eigna to try again.",
    };
  }

  await sealApprovedEntitlement(store, outcome.account, cleanCookie, nowMs);
  return {
    state: "approved",
    account: outcome.account,
    sessionCookie: cleanCookie,
    offlineCached: false,
  };
}

export async function sealApprovedEntitlement(
  store: KeyValueStore,
  account: EignaAccount,
  sessionCookie: string | null,
  nowMs: number = Date.now()
): Promise<HqEntitlementReceipt> {
  if (!account.approved) {
    throw new Error("Cannot issue entitlement receipt for an unapproved account.");
  }
  const secret = await getOrCreateDeviceSecret(store);
  const payload = canonicalEntitlementPayload({
    userId: account.userId,
    email: account.email,
    orgId: account.orgId,
    orgSlug: account.orgSlug,
    orgName: account.orgName,
    approved: true,
    issuedAt: nowMs,
  });
  const mac = await computeHmacSha256(secret, payload);
  const receipt: HqEntitlementReceipt = {
    schema: HQ_ENTITLEMENT_SCHEMA,
    userId: account.userId,
    email: account.email,
    orgId: account.orgId,
    orgSlug: account.orgSlug,
    orgName: account.orgName,
    approved: true,
    issuedAt: nowMs,
    account,
    mac,
  };

  await store.setItem(KEY_ENTITLEMENT, JSON.stringify(receipt));
  if (sessionCookie) {
    await store.setItem(KEY_SESSION_COOKIE, sessionCookie);
  }
  return receipt;
}

/**
 * Restores a previously verified workspace-approved entitlement from SecureStore so approved users
 * keep working seamlessly offline. Fails closed on missing, unapproved, or tampered data.
 */
export async function restoreApprovedEntitlement(
  store: KeyValueStore
): Promise<ApprovalGateStatus> {
  const rawReceipt = await store.getItem(KEY_ENTITLEMENT);
  const secret = await store.getItem(KEY_DEVICE_SECRET);
  if (!rawReceipt || !secret) {
    return { state: "locked", reason: null };
  }

  try {
    const parsed = JSON.parse(rawReceipt) as Partial<HqEntitlementReceipt>;
    if (
      parsed.schema !== HQ_ENTITLEMENT_SCHEMA ||
      parsed.approved !== true ||
      !parsed.account ||
      parsed.account.approved !== true ||
      !parsed.userId ||
      !parsed.email ||
      !parsed.orgId ||
      !parsed.mac ||
      typeof parsed.issuedAt !== "number"
    ) {
      return { state: "locked", reason: null };
    }

    if (
      parsed.account.userId !== parsed.userId ||
      parsed.account.email !== parsed.email ||
      parsed.account.orgId !== parsed.orgId
    ) {
      return { state: "locked", reason: null };
    }

    const expectedPayload = canonicalEntitlementPayload({
      userId: parsed.userId,
      email: parsed.email,
      orgId: parsed.orgId,
      orgSlug: parsed.orgSlug ?? "",
      orgName: parsed.orgName ?? "",
      approved: true,
      issuedAt: parsed.issuedAt,
    });
    const expectedMac = await computeHmacSha256(secret, expectedPayload);
    if (expectedMac !== parsed.mac) {
      return { state: "locked", reason: null };
    }

    const sessionCookie = (await store.getItem(KEY_SESSION_COOKIE))?.trim() ?? "";
    if (!sessionCookie) {
      return {
        state: "locked",
        reason: EIGNA_SESSION_EXPIRED_MSG,
      };
    }
    return {
      state: "approved",
      account: parsed.account,
      sessionCookie,
      offlineCached: true,
    };
  } catch {
    return { state: "locked", reason: null };
  }
}

/**
 * Clears cached workspace admin entitlement and session credentials, immediately re-locking the app.
 */
export async function clearApprovedEntitlement(store: KeyValueStore): Promise<void> {
  await store.deleteItem(KEY_ENTITLEMENT);
  await store.deleteItem(KEY_SESSION_COOKIE);
}

export async function saveApiKey(store: KeyValueStore, apiKey: string | null): Promise<void> {
  const clean = (apiKey ?? "").trim();
  if (!clean) {
    await store.deleteItem(KEY_API_KEY);
  } else {
    await store.setItem(KEY_API_KEY, clean);
  }
}

export async function loadApiKey(store: KeyValueStore): Promise<string | null> {
  return store.getItem(KEY_API_KEY);
}
