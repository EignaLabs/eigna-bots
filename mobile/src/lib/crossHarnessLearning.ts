import { EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_VERSION } from "./eignaProtocol";
import {
  DEFAULT_EIGNA_MODEL_ID,
  EIGNA_ORIGIN_HEADER,
  FetchLike,
  normalizeGatewayUrl,
} from "./gatewayApi";
import type { KeyValueStore } from "./storage";

export const ROUTING_LANE_PUBLIC_EXTERNAL = "public_external_harness" as const;
export const TRAINING_PIPELINE_V_NEXT = "weight_space_programming_v_next" as const;
export const COLLECTOR_BUCKET_PATH = "/v1/collector/bucket";
const OBSERVATIONS_STORAGE_KEY = "eigna_learning_observations_v1";
const LEARNING_TOGGLE_STORAGE_KEY = "eigna_learn_from_external_v1";

export interface LearningObservation {
  id: string;
  orgId: string;
  targetEignaModelId: string;
  sourceHarness: string;
  scrubbedPrompt: string;
  scrubbedResponse: string;
  routingLane: typeof ROUTING_LANE_PUBLIC_EXTERNAL;
  trainingPipeline: typeof TRAINING_PIPELINE_V_NEXT;
  shareable: boolean;
  sharingReason: string;
  accepted: boolean;
  skipped: boolean;
  synced: boolean;
  redactionCount: number;
  messageId?: string;
  createdAt: string;
}

export interface ScrubbedResult {
  text: string;
  redactionCount: number;
  hadSecrets: boolean;
  hadPersonalOrPath: boolean;
  hadMedicalPhi: boolean;
}

/**
 * Deterministic Privacy Firewall scrubber ensuring zero raw secrets, API keys, JWT/bearer tokens,
 * passwords, PII, MRNs, or local user paths ever enter the next-version learning queue.
 */
export function scrubForLearning(input: string): ScrubbedResult {
  let text = input;
  let redactionCount = 0;
  let hadSecrets = false;
  let hadPersonalOrPath = false;
  let hadMedicalPhi = false;

  const replacePattern = (
    pattern: RegExp,
    prefix: string,
    onMatch: () => void
  ): void => {
    let idx = 0;
    text = text.replace(pattern, (match) => {
      if (match.includes("[EIGNA_")) return match;
      idx += 1;
      redactionCount += 1;
      onMatch();
      return `[EIGNA_${prefix}_${idx}]`;
    });
  };

  // PEM key blocks
  replacePattern(
    /-----BEGIN [A-Z0-9 ]+-----[\s\S]*?-----END [A-Z0-9 ]+-----/g,
    "SECRET",
    () => {
      hadSecrets = true;
    }
  );

  // Prefixed API keys & tokens
  replacePattern(
    /\b(?:(?:eigna_sk_|eigna_pq1_[A-Za-z0-9_-]{10,}|eigna_dlg_[A-Za-z0-9_-]{6,}|sk-ant-|sk-proj-|sk-or-v1-|xai-|ghp_|gho_|github_pat_|AKIA[A-Z0-9]{16}|AIza[A-Za-z0-9_-]{20,}|xox[bp]-|sk-[A-Za-z0-9_-]{16,})[A-Za-z0-9._-]*|eigna_[0-9a-fA-F]{64}\b)/g,
    "SECRET",
    () => {
      hadSecrets = true;
    }
  );

  // 256-bit hex private keys
  replacePattern(/\b0[xX][0-9a-fA-F]{64}\b/g, "WALLET_KEY", () => {
    hadSecrets = true;
  });

  // Bearer tokens & JWTs
  text = text.replace(
    /\b(Bearer\s+)([A-Za-z0-9._+\-/=]{12,})/gi,
    (full, scheme: string, val: string) => {
      if (val.startsWith("[EIGNA_")) return full;
      redactionCount += 1;
      hadSecrets = true;
      return `${scheme}[EIGNA_TOKEN_${redactionCount}]`;
    }
  );
  replacePattern(
    /\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\b/g,
    "TOKEN",
    () => {
      hadSecrets = true;
    }
  );

  // Inline key=value secret assignments
  text = text.replace(
    /\b(api_key|apikey|secret_key|access_token|auth_token|password|passwd|private_key|client_secret)=([^\s;,)\]}]{4,})/gi,
    (full, key: string, val: string) => {
      if (val.startsWith("[EIGNA_")) return full;
      redactionCount += 1;
      hadSecrets = true;
      return `${key}=[EIGNA_SECRET_KV_${redactionCount}]`;
    }
  );

  // Medical Record Numbers (MRN)
  replacePattern(/\bMRN[:\-#\s]*[A-Za-z0-9-]{4,}\b/gi, "PHI", () => {
    hadMedicalPhi = true;
  });

  // Emails
  replacePattern(
    /[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g,
    "EMAIL",
    () => {
      hadPersonalOrPath = true;
    }
  );

  // US SSNs
  replacePattern(/\b(?!000|666)\d{3}-\d{2}-\d{4}\b/g, "SSN", () => {
    hadPersonalOrPath = true;
  });

  // Local filesystem paths containing home or secret directories
  replacePattern(
    /(?:\/Users\/|\/home\/|\/private\/var\/|[A-Za-z]:\\Users\\|~\/\.ssh\/|~\/\.config\/|~\/\.aws\/|~\/\.gnupg\/)[A-Za-z0-9._\\/~:-]+/g,
    "PATH",
    () => {
      hadPersonalOrPath = true;
    }
  );

  return {
    text,
    redactionCount,
    hadSecrets,
    hadPersonalOrPath,
    hadMedicalPhi,
  };
}

export function computeSharingLabel(
  promptScrubbed: ScrubbedResult,
  responseScrubbed: ScrubbedResult,
  orgId: string
): { shareable: boolean; sharingReason: string } {
  const combined = `${promptScrubbed.text}\n${responseScrubbed.text}`.toLowerCase();

  if (
    promptScrubbed.hadMedicalPhi ||
    responseScrubbed.hadMedicalPhi ||
    combined.includes("biomedic") ||
    combined.includes("genomic") ||
    combined.includes("clinical trial") ||
    combined.includes("patient") ||
    combined.includes("radiology")
  ) {
    return {
      shareable: false,
      sharingReason: "licensed_clinical_or_biomedicine_non_shareable",
    };
  }

  if (
    combined.includes("pentest") ||
    combined.includes("exploit") ||
    combined.includes("zero-day") ||
    combined.includes("cybersecurity") ||
    combined.includes("red team")
  ) {
    return {
      shareable: false,
      sharingReason: "licensed_cybersecurity_non_shareable",
    };
  }

  if (promptScrubbed.hadSecrets || responseScrubbed.hadSecrets) {
    return {
      shareable: false,
      sharingReason: "contains_redacted_secrets_non_shareable",
    };
  }

  if (promptScrubbed.hadPersonalOrPath || responseScrubbed.hadPersonalOrPath) {
    return {
      shareable: false,
      sharingReason: "contains_personal_or_local_path_non_shareable",
    };
  }

  return {
    shareable: false,
    sharingReason:
      orgId.trim() && orgId.trim() !== "local"
        ? "private_org_workspace_non_shareable"
        : "private_workspace_default_non_shareable",
  };
}

export interface CaptureExternalTurnInput {
  orgId: string;
  targetEignaModelId: string;
  sourceHarness: string;
  rawPrompt: string;
  rawResponse: string;
  messageId?: string;
}

export function captureExternalHarnessTurn(
  captureEnabled: boolean,
  targetIsExternalHarness: boolean,
  input: CaptureExternalTurnInput
): LearningObservation | null {
  if (!captureEnabled || !targetIsExternalHarness) return null;
  const cleanPrompt = input.rawPrompt.trim();
  const cleanResponse = input.rawResponse.trim();
  if (!cleanPrompt || !cleanResponse) return null;

  const promptScrubbed = scrubForLearning(cleanPrompt);
  const responseScrubbed = scrubForLearning(cleanResponse);
  const { shareable, sharingReason } = computeSharingLabel(
    promptScrubbed,
    responseScrubbed,
    input.orgId
  );

  const now = Date.now();
  return {
    id: `obs-${now}-${promptScrubbed.text.length}`,
    orgId: input.orgId.trim() || "local-workspace",
    targetEignaModelId: input.targetEignaModelId.trim() || DEFAULT_EIGNA_MODEL_ID,
    sourceHarness: input.sourceHarness.trim(),
    scrubbedPrompt: promptScrubbed.text,
    scrubbedResponse: responseScrubbed.text,
    routingLane: ROUTING_LANE_PUBLIC_EXTERNAL,
    trainingPipeline: TRAINING_PIPELINE_V_NEXT,
    shareable,
    sharingReason,
    accepted: false,
    skipped: false,
    synced: false,
    redactionCount: promptScrubbed.redactionCount + responseScrubbed.redactionCount,
    messageId: input.messageId,
    createdAt: new Date(now).toISOString(),
  };
}

export function queuedForNextVersionCount(
  observations: readonly LearningObservation[]
): number {
  return observations.filter((o) => !o.skipped && !o.synced).length;
}

export function acceptedObservationCount(
  observations: readonly LearningObservation[]
): number {
  return observations.filter((o) => o.accepted && !o.skipped).length;
}

export function updateObservationFeedback(
  observations: readonly LearningObservation[],
  obsOrMsgId: string,
  accepted: boolean,
  skipped: boolean
): LearningObservation[] {
  return observations.map((o) => {
    if (o.id !== obsOrMsgId && o.messageId !== obsOrMsgId) return o;
    return {
      ...o,
      accepted,
      skipped,
      synced: accepted ? false : o.synced,
    };
  });
}

export async function saveLearningObservations(
  store: KeyValueStore,
  observations: readonly LearningObservation[]
): Promise<void> {
  await store.setItem(OBSERVATIONS_STORAGE_KEY, JSON.stringify(observations));
}

export async function loadLearningObservations(
  store: KeyValueStore
): Promise<LearningObservation[]> {
  const raw = await store.getItem(OBSERVATIONS_STORAGE_KEY);
  if (!raw) return [];
  try {
    const parsed = JSON.parse(raw) as unknown;
    return Array.isArray(parsed) ? (parsed as LearningObservation[]) : [];
  } catch {
    return [];
  }
}

export async function clearStoredLearningObservations(
  store: KeyValueStore
): Promise<void> {
  await store.deleteItem(OBSERVATIONS_STORAGE_KEY);
}

export async function saveLearningToggle(
  store: KeyValueStore,
  enabled: boolean
): Promise<void> {
  await store.setItem(LEARNING_TOGGLE_STORAGE_KEY, enabled ? "1" : "0");
}

export async function loadLearningToggle(store: KeyValueStore): Promise<boolean> {
  const raw = await store.getItem(LEARNING_TOGGLE_STORAGE_KEY);
  return raw === "1";
}

export interface BucketSyncReport {
  syncedIds: string[];
  failedCount: number;
  detail: string;
}

export async function syncObservationsToBucket(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  observations: readonly LearningObservation[],
  fetchImpl: FetchLike = fetch
): Promise<BucketSyncReport> {
  const pending = observations.filter((o) => !o.synced && !o.skipped);
  if (pending.length === 0) {
    return {
      syncedIds: [],
      failedCount: 0,
      detail: "No pending observations to sync.",
    };
  }

  const cookie = auth.sessionCookie?.trim();
  const apiKey = auth.apiKey?.trim();
  if (!cookie && !apiKey) {
    return {
      syncedIds: [],
      failedCount: pending.length,
      detail: `Kept ${pending.length} observation(s) queued locally. Sign in with Eigna to sync to your encrypted Bucket.`,
    };
  }

  const base = normalizeGatewayUrl(gatewayUrl);
  const headers: Record<string, string> = {
    Accept: "application/json",
    "Content-Type": "application/json",
    Origin: EIGNA_ORIGIN_HEADER,
    [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
  };
  if (cookie) {
    headers.Cookie = cookie;
  } else if (apiKey) {
    headers.Authorization = `Bearer ${apiKey}`;
  }

  const syncedIds: string[] = [];
  let failedCount = 0;

  for (const obs of pending) {
    try {
      const resp = await fetchImpl(`${base}${COLLECTOR_BUCKET_PATH}`, {
        method: "POST",
        headers,
        body: JSON.stringify({
          idempotency_key: `obs-${obs.id}`,
          source_url: `https://app.eigna.ai/collector/observations/${obs.id}`,
          observation: obs,
        }),
      });
      if (resp.ok) {
        syncedIds.push(obs.id);
      } else {
        failedCount += 1;
      }
    } catch {
      failedCount += 1;
    }
  }

  const detail =
    failedCount === 0
      ? `Synced ${syncedIds.length} observation(s) to your encrypted Bucket for next-version training.`
      : syncedIds.length === 0
        ? `Bucket offline: kept ${failedCount} observation(s) safely queued locally for retry.`
        : `Synced ${syncedIds.length} observation(s); ${failedCount} kept queued locally for retry.`;

  return { syncedIds, failedCount, detail };
}
