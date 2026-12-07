import { EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_VERSION } from "./eignaProtocol";
import { EIGNA_ORIGIN_HEADER } from "./gatewayApi";

export const CLOUD_VMS_PATH = "/v1/cloud-vms";
export const DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS = 15;
export const CYBERSECURITY_CLOUD_BLOCKED_MSG =
  "Cybersecurity models run locally or on a dedicated GPU only (Cloud microVMs disabled for safety).";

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

export interface ExecCloudVmResult {
  exit_code: number;
  stdout: string;
  stderr: string;
  duration_ms: number;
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
    message = (parsed?.error?.message ?? "").trim();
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
  return Array.isArray(body?.data) ? body.data : [];
}

export async function provisionCloudVm(
  gatewayUrl: string,
  auth: CloudVmAuth,
  payload: CreateCloudVmPayload,
  fetchFn: typeof fetch = fetch
): Promise<CloudVmView> {
  if (!validCloudBotId(payload.bot_id)) {
    throw new CloudVmApiError(400, "invalid_request", `Invalid Bot ID: ${payload.bot_id}`);
  }
  if (isForbiddenCloudVmModel(payload.model_kind, payload.model_id)) {
    throw new CloudVmApiError(
      403,
      "cloud_vm_forbidden_for_model_kind",
      CYBERSECURITY_CLOUD_BLOCKED_MSG
    );
  }
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}`;
  const resp = await fetchFn(url, {
    method: "POST",
    headers: buildHeaders(auth, true),
    body: JSON.stringify(payload),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  return (await resp.json()) as CloudVmView;
}

export async function wakeCloudVm(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  fetchFn: typeof fetch = fetch
): Promise<CloudVmView> {
  if (!validCloudBotId(botId)) {
    throw new CloudVmApiError(400, "invalid_request", `Invalid Bot ID: ${botId}`);
  }
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/wake`;
  const resp = await fetchFn(url, {
    method: "POST",
    headers: buildHeaders(auth, false),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  return (await resp.json()) as CloudVmView;
}

export async function pauseCloudVm(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  fetchFn: typeof fetch = fetch
): Promise<CloudVmView> {
  if (!validCloudBotId(botId)) {
    throw new CloudVmApiError(400, "invalid_request", `Invalid Bot ID: ${botId}`);
  }
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/pause`;
  const resp = await fetchFn(url, {
    method: "POST",
    headers: buildHeaders(auth, false),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  return (await resp.json()) as CloudVmView;
}

export async function execCloudVm(
  gatewayUrl: string,
  auth: CloudVmAuth,
  botId: string,
  command: string[],
  timeoutSecs: number = DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS,
  fetchFn: typeof fetch = fetch
): Promise<ExecCloudVmResult> {
  if (!validCloudBotId(botId)) {
    throw new CloudVmApiError(400, "invalid_request", `Invalid Bot ID: ${botId}`);
  }
  const url = `${gatewayBase(gatewayUrl)}${CLOUD_VMS_PATH}/${botId}/exec`;
  const resp = await fetchFn(url, {
    method: "POST",
    headers: buildHeaders(auth, true),
    body: JSON.stringify({ command, timeout_secs: timeoutSecs }),
  });
  if (!resp.ok) {
    throw await parseError(resp);
  }
  return (await resp.json()) as ExecCloudVmResult;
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
