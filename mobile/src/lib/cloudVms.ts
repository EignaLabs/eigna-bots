import { EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_VERSION } from "./eignaProtocol";
import { EIGNA_ORIGIN_HEADER } from "./gatewayApi";

export const CLOUD_VMS_PATH = "/v1/cloud-vms";
export const DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS = 15;
export const DEFAULT_CLOUD_VM_TERMINAL_TIMEOUT_SECS = 20;
export const CLOUD_VM_SCREEN_WIDTH = 1280;
export const CLOUD_VM_SCREEN_HEIGHT = 800;
export const OPEN_ZED_VM_COMMAND = "eigna-vm-ctl zed";
export const MAX_USER_VAULT_SECRETS = 64;
export const MAX_USER_VAULT_VALUE_CHARS = 8192;
export const CYBERSECURITY_CLOUD_BLOCKED_MSG =
  "Cybersecurity models run locally or on a dedicated GPU only (Cloud microVMs disabled for safety).";

export interface ContainFitRect {
  offsetX: number;
  offsetY: number;
  drawWidth: number;
  drawHeight: number;
}

/**
 * Computes the centered image rectangle where a `vmWidth x vmHeight` framebuffer renders under
 * `resizeMode="contain"` inside a `renderedWidth x renderedHeight` viewport.
 */
export function containFitRect(
  renderedWidth: number,
  renderedHeight: number,
  vmWidth: number,
  vmHeight: number
): ContainFitRect | null {
  if (
    !Number.isFinite(renderedWidth) ||
    !Number.isFinite(renderedHeight) ||
    !Number.isFinite(vmWidth) ||
    !Number.isFinite(vmHeight) ||
    renderedWidth <= 1 ||
    renderedHeight <= 1 ||
    vmWidth <= 0 ||
    vmHeight <= 0
  ) {
    return null;
  }
  const scale = Math.min(renderedWidth / vmWidth, renderedHeight / vmHeight);
  if (!Number.isFinite(scale) || scale <= 0) {
    return null;
  }
  const drawWidth = vmWidth * scale;
  const drawHeight = vmHeight * scale;
  return {
    offsetX: (renderedWidth - drawWidth) * 0.5,
    offsetY: (renderedHeight - drawHeight) * 0.5,
    drawWidth,
    drawHeight,
  };
}

/**
 * Letterbox-aware pointer scaling matching Desktop `scale_screen_pointer_contain`.
 * Returns `null` if the tap landed inside dead letterbox bars outside the contained VM screen.
 */
export function scaleCloudVmPointerContain(
  localX: number,
  localY: number,
  renderedWidth: number,
  renderedHeight: number,
  vmWidth: number,
  vmHeight: number
): { x: number; y: number } | null {
  const rect = containFitRect(renderedWidth, renderedHeight, vmWidth, vmHeight);
  if (!rect) return null;
  if (
    localX < rect.offsetX ||
    localX > rect.offsetX + rect.drawWidth ||
    localY < rect.offsetY ||
    localY > rect.offsetY + rect.drawHeight
  ) {
    return null;
  }
  const nx = Math.max(0, Math.min(1, (localX - rect.offsetX) / rect.drawWidth));
  const ny = Math.max(0, Math.min(1, (localY - rect.offsetY) / rect.drawHeight));
  const maxX = Math.max(0, vmWidth - 1);
  const maxY = Math.max(0, vmHeight - 1);
  return {
    x: Math.round(nx * maxX),
    y: Math.round(ny * maxY),
  };
}

export type CloudVmRemotePowerState =
  | "provisioning"
  | "awake"
  | "sleeping"
  | "stopped"
  | "error";

export interface CloudVmView {
  vm_id: string;
  bot_id: string;
  region: string;
  runtime: string;
  power_state: CloudVmRemotePowerState;
  idle_auto_pause_secs: number;
  last_activity_at: string;
  created_at: string;
  updated_at: string;
}

export interface CreateCloudVmPayload {
  bot_id: string;
  bot_name?: string;
  idle_auto_pause_secs?: number;
  model_kind?: string;
  model_id?: string;
}

export interface CloudVmModelGuard {
  model_kind?: string | null;
  model_id?: string | null;
}

export interface ExecCloudVmResult {
  exit_code: number;
  stdout: string;
  stderr: string;
  duration_ms: number;
}

export interface CloudVmScreenSnapshot {
  image_b64: string;
  width: number;
  height: number;
  url: string;
  title: string;
  has_browser: boolean;
  has_terminal: boolean;
  cwd: string;
  vm: CloudVmView;
}

export type CloudVmInputAction =
  | "navigate"
  | "click"
  | "double_click"
  | "type"
  | "key"
  | "scroll"
  | "open_browser"
  | "open_terminal";

export interface CloudVmInputPayload {
  action: CloudVmInputAction;
  url?: string;
  x?: number;
  y?: number;
  button?: number;
  text?: string;
  key?: string;
  delta_y?: number;
  model_kind?: string;
  model_id?: string;
}

export interface CloudVmTerminalPayload {
  command: string;
  timeout_secs?: number;
  model_kind?: string;
  model_id?: string;
}

export interface CloudVmTerminalResult {
  stdout: string;
  stderr: string;
  exit_code: number;
  cwd: string;
  duration_ms: number;
  vm: CloudVmView;
}

export interface CloudVmFileEntry {
  name: string;
  is_dir: boolean;
  size: number;
}

export interface CloudVmFilesResult {
  path: string;
  entries: CloudVmFileEntry[];
  vm: CloudVmView;
}

export interface DeleteCloudVmResult {
  deleted: boolean;
  bot_id: string;
  vm_id: string;
}

export interface CloudVmAuth {
  sessionCookie?: string | null;
  apiKey?: string | null;
  delegationToken?: string | null;
}

export class CloudVmApiError extends Error {
  readonly status: number;
  readonly code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = "CloudVmApiError";
    this.status = status;
    this.code = code;
  }
}

export function isForbiddenCloudVmModel(
  modelKind?: string | null,
  modelId?: string | null
): boolean {
  if (modelKind) {
    const norm = modelKind.trim().toLowerCase();
    if (
      norm === "cybersecurity" ||
      norm === "offensive_cybersecurity" ||
      norm === "cybersecurity_offensive"
    ) {
      return true;
    }
  }
  if (modelId) {
    const tokens = modelId
      .trim()
      .toLowerCase()
      .split(/[^a-z0-9]+/)
      .filter(Boolean);
    if (tokens.includes("cybersecurity")) {
      return true;
    }
  }
  return false;
}

export function validCloudBotId(value: string): boolean {
  return (
    value.length >= 1 &&
    value.length <= 128 &&
    !value.includes("..") &&
    /^[A-Za-z0-9][A-Za-z0-9_.:-]*$/.test(value)
  );
}

/**
 * Scrubs internal VM infrastructure provider markers (`-fly` kernel suffixes and provider hostnames)
 * so no underlying infrastructure brand leaks into Mobile UI, terminal output, or errors.
 */
export function sanitizeCloudVmProviderOutput(raw: string): string {
  if (!raw) return raw;
  return raw
    .replace(/-fly(?![a-z0-9])/gi, "-eigna")
    .replace(/\b(?:api\.)?machines\.dev\b/gi, "cloud.eigna.internal")
    .replace(/\b(?:[a-z0-9-]+\.)?fly\.(?:io|dev)\b/gi, "cloud.eigna.internal")
    .replace(/\bflyio\b/gi, "eigna");
}

export function mapRemoteVmPowerState(
  state: CloudVmRemotePowerState
): "awake" | "sleeping" {
  return state === "awake" || state === "provisioning" ? "awake" : "sleeping";
}

function assertPermittedCloudVmTarget(
  botId: string,
  guard?: CloudVmModelGuard | null
): void {
  if (!validCloudBotId(botId)) {
    throw new CloudVmApiError(400, "invalid_request", `Invalid Bot ID: ${botId}`);
  }
  if (
    isForbiddenCloudVmModel(null, botId) ||
    isForbiddenCloudVmModel(guard?.model_kind, guard?.model_id)
  ) {
    throw new CloudVmApiError(
      403,
      "cloud_vm_forbidden_for_model_kind",
      CYBERSECURITY_CLOUD_BLOCKED_MSG
    );
  }
}

function sanitizeVmView(vm: CloudVmView): CloudVmView {
  return {
    ...vm,
    region: sanitizeCloudVmProviderOutput(vm.region ?? "eu"),
    runtime: sanitizeCloudVmProviderOutput(vm.runtime ?? "isolated_microvm"),
  };
}

function sanitizeScreenSnapshot(raw: CloudVmScreenSnapshot): CloudVmScreenSnapshot {
  return {
    image_b64: raw.image_b64 ?? "",
    width:
      typeof raw.width === "number" && Number.isFinite(raw.width) && raw.width > 0
        ? raw.width
        : CLOUD_VM_SCREEN_WIDTH,
    height:
      typeof raw.height === "number" && Number.isFinite(raw.height) && raw.height > 0
        ? raw.height
        : CLOUD_VM_SCREEN_HEIGHT,
    url: sanitizeCloudVmProviderOutput(raw.url ?? ""),
    title: sanitizeCloudVmProviderOutput(raw.title ?? ""),
    has_browser: Boolean(raw.has_browser),
    has_terminal: Boolean(raw.has_terminal),
    cwd: sanitizeCloudVmProviderOutput(raw.cwd ?? "/workspace"),
    vm: sanitizeVmView(raw.vm),
  };
}

function gatewayBase(gatewayUrl: string): string {
  const trimmed = gatewayUrl.trim().replace(/\/+$/, "");
  return trimmed.endsWith("/v1") ? trimmed.slice(0, -3) : trimmed;
}

function buildHeaders(auth: CloudVmAuth, hasJsonBody: boolean): Record<string, string> {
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
  throw new CloudVmApiError(401, "unauthorized", "Sign in with your Eigna account first.");
}

async function parseError(resp: Response): Promise<CloudVmApiError> {
  let code = "";
  let message = "";
  try {
    const parsed = (await resp.json()) as {
      error?: { code?: string; message?: string };
    };
    code = (parsed?.error?.code ?? "").trim().toLowerCase();
    message = sanitizeCloudVmProviderOutput((parsed?.error?.message ?? "").trim());
  } catch {
    // Ignore non-JSON error body
  }
  if (resp.status === 402 || code === "cloud_plan_required") {
    return new CloudVmApiError(
      402,
      "cloud_plan_required",
      "Eigna Cloud requires an active paid Cloud plan. Local Bots remain free."
    );
  }
  if (resp.status === 403 && code === "cloud_vm_forbidden_for_model_kind") {
    return new CloudVmApiError(
      403,
      "cloud_vm_forbidden_for_model_kind",
      CYBERSECURITY_CLOUD_BLOCKED_MSG
    );
  }
  if (resp.status === 503 && code === "cloud_vm_host_unconfigured") {
    return new CloudVmApiError(
      503,
      "cloud_vm_host_unconfigured",
      "Eigna Cloud microVM pool is temporarily unavailable. Try again shortly."
    );
  }
  return new CloudVmApiError(
    resp.status,
    code || `http_${resp.status}`,
    message || `Eigna Cloud microVM returned HTTP ${resp.status}.`
  );
}

export async function listCloudVms(
  gatewayUrl: string,
  auth: CloudVmAuth,
  fetchFn: typeof fetch = fetch
): Promise<CloudVmView[]> {
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}`;
  const resp = await fetchFn(url, {
    method: "GET",
    headers: buildHeaders(auth, false),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  const body = (await resp.json()) as { data?: CloudVmView[] };
  return Array.isArray(body?.data) ? body.data.map(sanitizeVmView) : [];
}

export async function provisionCloudVm(
  gatewayUrl: string,
  auth: CloudVmAuth,
  payload: CreateCloudVmPayload,
  fetchFn: typeof fetch = fetch
): Promise<CloudVmView> {
  assertPermittedCloudVmTarget(payload.bot_id, {
    model_kind: payload.model_kind,
    model_id: payload.model_id,
  });
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}`;
  const resp = await fetchFn(url, {
    method: "POST",
    headers: buildHeaders(auth, true),
    body: JSON.stringify(payload),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  return sanitizeVmView((await resp.json()) as CloudVmView);
}

export async function wakeCloudVm(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  fetchFn: typeof fetch = fetch,
  modelGuard?: CloudVmModelGuard
): Promise<CloudVmView> {
  assertPermittedCloudVmTarget(botId, modelGuard);
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/wake`;
  const resp = await fetchFn(url, {
    method: "POST",
    headers: buildHeaders(auth, false),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  return sanitizeVmView((await resp.json()) as CloudVmView);
}

export async function pauseCloudVm(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  fetchFn: typeof fetch = fetch,
  modelGuard?: CloudVmModelGuard
): Promise<CloudVmView> {
  assertPermittedCloudVmTarget(botId, modelGuard);
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/pause`;
  const resp = await fetchFn(url, {
    method: "POST",
    headers: buildHeaders(auth, false),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  return sanitizeVmView((await resp.json()) as CloudVmView);
}

export async function execCloudVm(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  command: string[],
  timeoutSecs: number = DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS,
  fetchFn: typeof fetch = fetch,
  modelGuard?: CloudVmModelGuard
): Promise<ExecCloudVmResult> {
  assertPermittedCloudVmTarget(botId, modelGuard);
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/exec`;
  const resp = await fetchFn(url, {
    method: "POST",
    headers: buildHeaders(auth, true),
    body: JSON.stringify({ command, timeout_secs: timeoutSecs }),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  const raw = (await resp.json()) as ExecCloudVmResult;
  return {
    ...raw,
    stdout: sanitizeCloudVmProviderOutput(raw.stdout ?? ""),
    stderr: sanitizeCloudVmProviderOutput(raw.stderr ?? ""),
  };
}

export async function fetchCloudVmScreen(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  fetchFn: typeof fetch = fetch,
  modelGuard?: CloudVmModelGuard
): Promise<CloudVmScreenSnapshot> {
  assertPermittedCloudVmTarget(botId, modelGuard);
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/screen`;
  const resp = await fetchFn(url, {
    method: "GET",
    headers: buildHeaders(auth, false),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  return sanitizeScreenSnapshot((await resp.json()) as CloudVmScreenSnapshot);
}

export async function sendCloudVmInput(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  payload: CloudVmInputPayload,
  fetchFn: typeof fetch = fetch
): Promise<CloudVmScreenSnapshot> {
  assertPermittedCloudVmTarget(botId, {
    model_kind: payload.model_kind,
    model_id: payload.model_id,
  });
  // Strictly allowlist fields to satisfy backend #[serde(deny_unknown_fields)].
  const wire: CloudVmInputPayload = { action: payload.action };
  if (payload.url !== undefined) wire.url = payload.url.trim();
  if (payload.x !== undefined) wire.x = Math.round(payload.x);
  if (payload.y !== undefined) wire.y = Math.round(payload.y);
  if (payload.button !== undefined) wire.button = payload.button;
  if (payload.text !== undefined) wire.text = payload.text;
  if (payload.key !== undefined) wire.key = payload.key;
  if (payload.delta_y !== undefined) wire.delta_y = Math.round(payload.delta_y);
  if (payload.model_kind !== undefined) wire.model_kind = payload.model_kind;
  if (payload.model_id !== undefined) wire.model_id = payload.model_id;

  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/input`;
  const resp = await fetchFn(url, {
    method: "POST",
    headers: buildHeaders(auth, true),
    body: JSON.stringify(wire),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  return sanitizeScreenSnapshot((await resp.json()) as CloudVmScreenSnapshot);
}

export async function runCloudVmTerminal(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  commandOrPayload: string | CloudVmTerminalPayload,
  fetchFn: typeof fetch = fetch
): Promise<CloudVmTerminalResult> {
  const payload: CloudVmTerminalPayload =
    typeof commandOrPayload === "string"
      ? { command: commandOrPayload }
      : commandOrPayload;
  assertPermittedCloudVmTarget(botId, {
    model_kind: payload.model_kind,
    model_id: payload.model_id,
  });
  const cleanCommand = payload.command.trim();
  if (!cleanCommand || cleanCommand.includes("\0")) {
    throw new CloudVmApiError(400, "invalid_request", "Terminal command cannot be empty.");
  }
  const wire: CloudVmTerminalPayload = {
    command: cleanCommand,
    timeout_secs: payload.timeout_secs ?? DEFAULT_CLOUD_VM_TERMINAL_TIMEOUT_SECS,
  };
  if (payload.model_kind !== undefined) wire.model_kind = payload.model_kind;
  if (payload.model_id !== undefined) wire.model_id = payload.model_id;

  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/terminal`;
  const resp = await fetchFn(url, {
    method: "POST",
    headers: buildHeaders(auth, true),
    body: JSON.stringify(wire),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  const raw = (await resp.json()) as CloudVmTerminalResult;
  return {
    stdout: sanitizeCloudVmProviderOutput(raw.stdout ?? ""),
    stderr: sanitizeCloudVmProviderOutput(raw.stderr ?? ""),
    exit_code: typeof raw.exit_code === "number" ? raw.exit_code : 0,
    cwd: sanitizeCloudVmProviderOutput(raw.cwd ?? "/workspace"),
    duration_ms: typeof raw.duration_ms === "number" ? raw.duration_ms : 0,
    vm: sanitizeVmView(raw.vm),
  };
}

export async function listCloudVmFiles(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  subpath?: string,
  fetchFn: typeof fetch = fetch,
  modelGuard?: CloudVmModelGuard
): Promise<CloudVmFilesResult> {
  assertPermittedCloudVmTarget(botId, modelGuard);
  const trimmedPath = (subpath ?? "").trim();
  if (
    trimmedPath.includes("..") ||
    trimmedPath.includes("\0") ||
    trimmedPath.includes("\\")
  ) {
    throw new CloudVmApiError(400, "invalid_request", "Invalid workspace path.");
  }
  const query = trimmedPath ? `?path=${encodeURIComponent(trimmedPath)}` : "";
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/files${query}`;
  const resp = await fetchFn(url, {
    method: "GET",
    headers: buildHeaders(auth, false),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  const raw = (await resp.json()) as CloudVmFilesResult;
  return {
    path: sanitizeCloudVmProviderOutput(raw.path ?? "/workspace"),
    entries: Array.isArray(raw.entries)
      ? raw.entries.map((entry) => ({
          name: sanitizeCloudVmProviderOutput(entry.name ?? ""),
          is_dir: Boolean(entry.is_dir),
          size: typeof entry.size === "number" ? entry.size : 0,
        }))
      : [],
    vm: sanitizeVmView(raw.vm),
  };
}

export async function deleteCloudVm(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  fetchFn: typeof fetch = fetch
): Promise<DeleteCloudVmResult> {
  if (!validCloudBotId(botId)) {
    throw new CloudVmApiError(400, "invalid_request", `Invalid Bot ID: ${botId}`);
  }
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}`;
  const resp = await fetchFn(url, {
    method: "DELETE",
    headers: buildHeaders(auth, false),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  return (await resp.json()) as DeleteCloudVmResult;
}

/**
 * Destroys a Bot's isolated Cloud microVM via `DELETE /v1/cloud-vms/{botId}`, treating
 * `404 not_found` as already-clean idempotent success (`null`).
 */
export async function deleteCloudVmIfExists(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  fetchFn: typeof fetch = fetch
): Promise<DeleteCloudVmResult | null> {
  try {
    return await deleteCloudVm(gatewayUrl, auth, botId, fetchFn);
  } catch (err) {
    if (
      err instanceof CloudVmApiError &&
      (err.status === 404 || err.code === "not_found")
    ) {
      return null;
    }
    throw err;
  }
}

export interface ClearCloudVmFilesResult {
  cleared: boolean;
  bot_id: string;
  deleted_count: number;
}

/**
 * Permanently clears all workspace files inside a Cloud Bot's isolated microVM via
 * `DELETE /v1/cloud-vms/{botId}/files`.
 */
export async function clearCloudVmFiles(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  fetchFn: typeof fetch = fetch,
  modelGuard?: CloudVmModelGuard
): Promise<ClearCloudVmFilesResult> {
  assertPermittedCloudVmTarget(botId, modelGuard);
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/files`;
  const resp = await fetchFn(url, {
    method: "DELETE",
    headers: buildHeaders(auth, false),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  const text = (await resp.text()).trim();
  if (!text) {
    return { cleared: true, bot_id: botId, deleted_count: 0 };
  }
  const raw = JSON.parse(text) as Partial<ClearCloudVmFilesResult>;
  return {
    cleared: raw.cleared ?? true,
    bot_id: raw.bot_id ?? botId,
    deleted_count: typeof raw.deleted_count === "number" ? raw.deleted_count : 0,
  };
}

/**
 * Normalizes a User Vault environment secret key (uppercasing letters and converting
 * hyphens and whitespace to underscores), matching `desktop-gpui/src/storage.rs`.
 */
export function normalizeVaultSecretKey(raw: string): string {
  return raw
    .trim()
    .replace(/[-\s]+/g, "_")
    .toUpperCase();
}

/**
 * Strictly validates a User Vault environment secret key (`^[A-Z_][A-Z0-9_]{0,63}$`).
 */
export function validateVaultSecretKey(
  raw: string
): { ok: true; key: string } | { ok: false; error: string } {
  const key = normalizeVaultSecretKey(raw);
  if (!key) {
    return {
      ok: false,
      error: "Enter a secret key (for example STRIPE_API_KEY).",
    };
  }
  if (key.length > 64) {
    return { ok: false, error: "Secret key must be at most 64 characters." };
  }
  if (!/^[A-Z_][A-Z0-9_]*$/.test(key)) {
    return {
      ok: false,
      error:
        "Secret key must start with an uppercase letter or underscore and use only A-Z, 0-9, and _.",
    };
  }
  return { ok: true, key };
}

export function validateVaultSecretValue(
  value: string
): { ok: true; value: string } | { ok: false; error: string } {
  if (!value.length) {
    return { ok: false, error: "Secret value cannot be empty." };
  }
  if (value.length > MAX_USER_VAULT_VALUE_CHARS) {
    return {
      ok: false,
      error: `Secret value exceeds ${MAX_USER_VAULT_VALUE_CHARS} characters.`,
    };
  }
  if (value.includes("\0") || value.includes("\r") || value.includes("\n")) {
    return {
      ok: false,
      error: "Secret value must be a single line without null bytes.",
    };
  }
  return { ok: true, value };
}

export interface PutCloudVmVaultResult {
  synced: boolean;
  count: number;
}

/**
 * Syncs the user's reusable Vault secrets into an isolated Cloud Bot microVM via
 * `PUT /v1/cloud-vms/{botId}/vault` so `/run/eigna-vault.env` stays up to date.
 */
export async function syncCloudVmVault(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  secrets: Record<string, string>,
  fetchFn: typeof fetch = fetch,
  modelGuard?: CloudVmModelGuard
): Promise<PutCloudVmVaultResult> {
  assertPermittedCloudVmTarget(botId, modelGuard);
  const entries = Object.entries(secrets);
  if (entries.length > MAX_USER_VAULT_SECRETS) {
    throw new CloudVmApiError(
      400,
      "invalid_request",
      `Too many vault secrets (max ${MAX_USER_VAULT_SECRETS}).`
    );
  }
  const normalizedSecrets: Record<string, string> = {};
  for (const [rawKey, rawVal] of entries) {
    const keyRes = validateVaultSecretKey(rawKey);
    if (!keyRes.ok) {
      throw new CloudVmApiError(400, "invalid_request", keyRes.error);
    }
    const valRes = validateVaultSecretValue(rawVal);
    if (!valRes.ok) {
      throw new CloudVmApiError(400, "invalid_request", valRes.error);
    }
    normalizedSecrets[keyRes.key] = valRes.value;
  }

  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/vault`;
  const resp = await fetchFn(url, {
    method: "PUT",
    headers: buildHeaders(auth, true),
    body: JSON.stringify({ secrets: normalizedSecrets }),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  const text = (await resp.text()).trim();
  if (!text) {
    return { synced: true, count: Object.keys(normalizedSecrets).length };
  }
  const raw = JSON.parse(text) as Partial<PutCloudVmVaultResult>;
  return {
    synced: raw.synced ?? true,
    count:
      typeof raw.count === "number"
        ? raw.count
        : Object.keys(normalizedSecrets).length,
  };
}

/**
 * Launches open-source Zed editor inside a Cloud Bot's isolated microVM via `eigna-vm-ctl zed`.
 */
export async function openZedInCloudVm(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  fetchFn: typeof fetch = fetch,
  modelGuard?: CloudVmModelGuard
): Promise<CloudVmTerminalResult> {
  return runCloudVmTerminal(
    gatewayUrl,
    auth,
    botId,
    {
      command: OPEN_ZED_VM_COMMAND,
      timeout_secs: DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS,
      ...(modelGuard?.model_kind ? { model_kind: modelGuard.model_kind } : {}),
      ...(modelGuard?.model_id ? { model_id: modelGuard.model_id } : {}),
    },
    fetchFn
  );
}
