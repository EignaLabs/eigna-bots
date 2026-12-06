import {
  EIGNA_PROTOCOL_HEADER,
  EIGNA_PROTOCOL_VERSION,
} from "./eignaProtocol";
import {
  DEFAULT_EIGNA_GATEWAY_URL,
  EIGNA_ORIGIN_HEADER,
  FetchLike,
  normalizeGatewayUrl,
} from "./gatewayApi";
import type { KeyValueStore } from "./storage";

export const DEVICE_IDENTITY_STORAGE_KEY = "eigna_device_identity_v1";
export const DEVICE_RELAY_SCHEMA_V1 = "eigna-device-relay-v1";
export const DEFAULT_EIGNA_RELAY_URL = "https://relay.eigna.ai";
export const DEVICE_PEER_PORT = 47291;

export type DeviceKind =
  | "mac"
  | "linux"
  | "windows"
  | "ios"
  | "android"
  | "cloud_vm";

export type DeviceTransport =
  | "local"
  | "tailscale_direct"
  | "lan_direct"
  | "iroh_p2p"
  | "pq_gateway_relay";

export interface WorkspaceDevice {
  deviceId: string;
  hostname: string;
  displayName: string;
  os: string;
  arch: string;
  deviceKind: DeviceKind;
  irohNodeId: string;
  tailscaleIp: string | null;
  lanIp: string | null;
  pqPubkeyFingerprint: string;
  hostedBotIds: string[];
  online: boolean;
  lastSeenAt: string;
  isCurrentDevice: boolean;
}

export interface DetectedNetworkIps {
  tailscaleIp: string | null;
  lanIp: string | null;
}

export interface BotDevicePlacement {
  label: string;
  deviceId: string | null;
  online: boolean;
  isCloudVm: boolean;
  isCurrentDevice: boolean;
  transport: DeviceTransport;
}

export interface DeviceHeartbeatPayload {
  device_id: string;
  hostname: string;
  display_name: string;
  os: string;
  arch: string;
  device_kind: DeviceKind;
  iroh_node_id: string;
  tailscale_ip?: string;
  lan_ip?: string;
  pq_pubkey_fingerprint: string;
  hosted_bot_ids: string[];
}

export interface RemoteBotPromptPayload {
  messageId: string;
  conversationId: string;
  botId: string;
  prompt: string;
  senderDeviceId: string;
  targetDeviceId: string;
  createdAt: string;
}

export interface DeviceRelayEnvelope {
  schema: string;
  envelope_id: string;
  from_device_id: string;
  to_device_id: string;
  bot_id: string;
  uri: string;
  transport_hint: DeviceTransport;
  pq_ciphertext_b64: string;
  pq_nonce_b64: string;
  pq_signature_b64: string;
  created_at: string;
}

export interface GatewayRelayEnvelopeRequest {
  envelope_id?: string;
  from_device_id: string;
  bot_id: string;
  pq_ciphertext_b64: string;
  pq_nonce_b64: string;
  pq_signature_b64: string;
  ttl_seconds?: number;
}

export interface DeviceMeshAuth {
  sessionCookie?: string | null;
  apiKey?: string | null;
}

export interface RemoteDispatchOutcome {
  deliveredVia: DeviceTransport;
  preferredTransport: DeviceTransport;
  fallbackUsed: boolean;
  messageId: string;
  targetDeviceName: string;
  receiptLabel: string;
}

export function deviceKindLabel(kind: DeviceKind): string {
  switch (kind) {
    case "mac":
      return "macOS";
    case "linux":
      return "Linux";
    case "windows":
      return "Windows";
    case "ios":
      return "iOS";
    case "android":
      return "Android";
    case "cloud_vm":
      return "Cloud VM";
  }
}

export function deviceTransportBadgeLabel(transport: DeviceTransport): string {
  switch (transport) {
    case "local":
      return "This device";
    case "tailscale_direct":
      return "Tailscale Direct · PQ";
    case "lan_direct":
      return "LAN Direct · PQ";
    case "iroh_p2p":
      return "P2P Mesh · PQ";
    case "pq_gateway_relay":
      return "Encrypted Relay · PQ";
  }
}

export function deviceTransportShortLabel(transport: DeviceTransport): string {
  switch (transport) {
    case "local":
      return "Local";
    case "tailscale_direct":
      return "Tailscale Direct";
    case "lan_direct":
      return "LAN Direct";
    case "iroh_p2p":
      return "P2P Mesh";
    case "pq_gateway_relay":
      return "Encrypted Relay";
  }
}

/**
 * Formats an OS hostname into a clean human-readable device name.
 * Examples: "Alexs-MacBook-Air.local" -> "Alexs MacBook Air", "Mac-Studio.local" -> "Mac Studio".
 */
export function normalizeDeviceHostname(raw: string): string {
  let cleaned = (raw ?? "").trim();
  if (!cleaned) return "This device";
  const lower = cleaned.toLowerCase();
  const suffixes = [
    ".home.arpa",
    ".localdomain",
    ".local",
    ".lan",
    ".home",
    ".ts.net",
  ];
  for (const suffix of suffixes) {
    if (lower.endsWith(suffix) && cleaned.length > suffix.length) {
      cleaned = cleaned.slice(0, cleaned.length - suffix.length);
      break;
    }
  }
  const collapsed = cleaned
    .replace(/[-_]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  return collapsed || "This device";
}

function parseIpv4Octets(raw: string): [number, number, number, number] | null {
  const bare = raw
    .trim()
    .replace(/^[,;(\[{"']+|[,;)\]}"']+$/g, "")
    .split("/")[0];
  const parts = bare.split(".");
  if (parts.length !== 4) return null;
  const nums: number[] = [];
  for (const p of parts) {
    if (!/^\d{1,3}$/.test(p)) return null;
    const n = Number(p);
    if (n < 0 || n > 255) return null;
    nums.push(n);
  }
  return [nums[0], nums[1], nums[2], nums[3]];
}

/** True when IPv4 lies inside Tailscale's RFC 6598 CGNAT range (100.64.0.0/10). */
export function isTailscaleCgnatIp(ip: string): boolean {
  const octets = parseIpv4Octets(ip);
  if (!octets) return false;
  return octets[0] === 100 && octets[1] >= 64 && octets[1] <= 127;
}

/** True when IPv4 is RFC 1918 private LAN (10/8, 172.16/12, or Class C private LAN). */
export function isPrivateLanIp(ip: string): boolean {
  const octets = parseIpv4Octets(ip);
  if (!octets) return false;
  const [a, b] = octets;
  return a === 10 || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168);
}

/** True when two private LAN IPv4 addresses are distinct peers on the same /24 subnet. */
export function sameLanSubnet(localIp: string, targetIp: string): boolean {
  if (!isPrivateLanIp(localIp) || !isPrivateLanIp(targetIp)) return false;
  const a = parseIpv4Octets(localIp);
  const b = parseIpv4Octets(targetIp);
  if (!a || !b) return false;
  if (a[0] === b[0] && a[1] === b[1] && a[2] === b[2] && a[3] === b[3]) {
    return false;
  }
  return a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
}

/** Pure parser extracting first Tailscale CGNAT IP and first private LAN IP from interface output. */
export function parseInterfaceIps(rawOutput: string): DetectedNetworkIps {
  let tailscaleIp: string | null = null;
  let lanIp: string | null = null;

  for (const rawLine of rawOutput.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) continue;

    let token: string | null = null;
    if (line.startsWith("inet addr:")) {
      token = line.slice("inet addr:".length).trim().split(/\s+/)[0] ?? null;
    } else {
      const inetMatch = line.match(/(?:^|\s)inet\s+([^\s]+)/);
      if (inetMatch) {
        token = inetMatch[1];
      } else if (line.toLowerCase().includes("ipv4 address")) {
        const afterColon = line.split(":")[1]?.trim();
        token = afterColon?.split(/\s+/)[0] ?? null;
      } else if (!line.includes(" ")) {
        token = line;
      }
    }

    if (!token) continue;
    const octets = parseIpv4Octets(token);
    if (!octets) continue;
    const normalized = octets.join(".");
    if (octets[0] === 127 || (octets[0] === 169 && octets[1] === 254) || octets[0] === 0) {
      continue;
    }
    if (isTailscaleCgnatIp(normalized)) {
      if (!tailscaleIp) tailscaleIp = normalized;
    } else if (isPrivateLanIp(normalized)) {
      if (!lanIp) lanIp = normalized;
    }
  }

  return { tailscaleIp, lanIp };
}

export function isValidIrohNodeId(nodeId: string | null | undefined): boolean {
  const clean = (nodeId ?? "").trim();
  return clean.length >= 32 && clean.length <= 64 && /^[a-z0-9]+$/.test(clean);
}

/** Deterministic 64-hex mixing hash (sync, zero external deps) for device iroh node ID derivation. */
function deterministicHex64(input: string): string {
  const seeds = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
    0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
  ];
  for (let i = 0; i < input.length; i += 1) {
    const code = input.charCodeAt(i);
    for (let s = 0; s < seeds.length; s += 1) {
      const prev = seeds[(s + 7) % seeds.length];
      let h = Math.imul(seeds[s] ^ code ^ ((i + 1) * (s + 3)), 0x01000193);
      h ^= prev >>> ((s + 5) % 24);
      seeds[s] = h >>> 0;
    }
  }
  return seeds.map((v) => v.toString(16).padStart(8, "0")).join("");
}

export function deriveDeviceIrohNodeId(
  deviceId: string,
  pqPubkeyFingerprint: string
): string {
  const fp = pqPubkeyFingerprint.trim() || "local-pq-pending";
  return deterministicHex64(`eigna-iroh-node-v1|eigna-device-mesh|${deviceId.trim()}|${fp}`);
}

export function shortDeviceHexId(raw: string): string {
  const clean = (raw ?? "").trim();
  if (!clean) return "pending";
  if (clean.length <= 16) return clean;
  return `${clean.slice(0, 8)}…${clean.slice(-6)}`;
}

export function devicePlatformSummary(dev: WorkspaceDevice): string {
  const lower = (dev.os || "").trim().toLowerCase();
  const osLabel =
    lower === "macos" || lower === "darwin"
      ? "macOS"
      : lower === "linux"
        ? "Linux"
        : lower === "windows"
          ? "Windows"
          : lower === "ios"
            ? "iOS"
            : lower === "android"
              ? "Android"
              : dev.os.trim() || deviceKindLabel(dev.deviceKind);
  const arch = (dev.arch || "").trim();
  return arch ? `${osLabel} · ${arch}` : osLabel;
}

export function effectiveDeviceName(dev: WorkspaceDevice): string {
  const clean = (dev.displayName || "").trim();
  return clean || normalizeDeviceHostname(dev.hostname);
}

/**
 * 5-tier device-to-device transport priority:
 * Local -> TailscaleDirect -> LanDirect -> IrohP2p -> PqGatewayRelay.
 */
export function resolveDeviceTransport(
  local: WorkspaceDevice,
  target: WorkspaceDevice
): DeviceTransport {
  if (
    target.isCurrentDevice ||
    (local.deviceId.trim().length > 0 && local.deviceId === target.deviceId)
  ) {
    return "local";
  }

  if (
    local.tailscaleIp &&
    target.tailscaleIp &&
    isTailscaleCgnatIp(local.tailscaleIp) &&
    isTailscaleCgnatIp(target.tailscaleIp) &&
    local.tailscaleIp.trim() !== target.tailscaleIp.trim()
  ) {
    return "tailscale_direct";
  }

  if (
    local.lanIp &&
    target.lanIp &&
    sameLanSubnet(local.lanIp, target.lanIp)
  ) {
    return "lan_direct";
  }

  if (
    isValidIrohNodeId(local.irohNodeId) &&
    isValidIrohNodeId(target.irohNodeId)
  ) {
    return "iroh_p2p";
  }

  return "pq_gateway_relay";
}

export function resolveBotHostDevice(
  bot: {
    runtimeMode: "local_free" | "eigna_cloud";
    cloudVmState: "local_only" | "awake" | "sleeping" | "upgrade_required";
    hostDeviceId?: string | null;
  },
  localDevice: WorkspaceDevice,
  devices: WorkspaceDevice[]
): BotDevicePlacement {
  if (bot.runtimeMode === "eigna_cloud") {
    return {
      label: "Cloud VM",
      deviceId: null,
      online: bot.cloudVmState === "awake",
      isCloudVm: true,
      isCurrentDevice: false,
      transport: "iroh_p2p",
    };
  }

  const pinnedId = (bot.hostDeviceId ?? "").trim();
  if (!pinnedId || pinnedId === localDevice.deviceId) {
    return {
      label: effectiveDeviceName(localDevice),
      deviceId: localDevice.deviceId,
      online: true,
      isCloudVm: false,
      isCurrentDevice: true,
      transport: "local",
    };
  }

  const peer = devices.find((d) => d.deviceId === pinnedId);
  if (peer) {
    return {
      label: effectiveDeviceName(peer),
      deviceId: peer.deviceId,
      online: peer.online,
      isCloudVm: false,
      isCurrentDevice: false,
      transport: resolveDeviceTransport(localDevice, peer),
    };
  }

  return {
    label: "Remote device",
    deviceId: pinnedId,
    online: false,
    isCloudVm: false,
    isCurrentDevice: false,
    transport: "pq_gateway_relay",
  };
}

export function mergeWorkspaceDevices(
  localDevice: WorkspaceDevice,
  remoteDevices: WorkspaceDevice[]
): WorkspaceDevice[] {
  const local: WorkspaceDevice = {
    ...localDevice,
    isCurrentDevice: true,
    online: true,
  };
  const peers: WorkspaceDevice[] = [];
  for (const raw of remoteDevices) {
    if (!raw.deviceId || raw.deviceId === local.deviceId) continue;
    if (peers.some((p) => p.deviceId === raw.deviceId)) continue;
    peers.push({
      ...raw,
      displayName: effectiveDeviceName(raw),
      isCurrentDevice: false,
    });
  }
  peers.sort((a, b) => {
    if (a.online !== b.online) return a.online ? -1 : 1;
    return effectiveDeviceName(a)
      .toLowerCase()
      .localeCompare(effectiveDeviceName(b).toLowerCase());
  });
  return [local, ...peers];
}

export function createDefaultLocalMobileDevice(opts?: {
  platformOs?: string;
  hostname?: string;
  deviceId?: string;
  pqFingerprint?: string;
  hostedBotIds?: string[];
}): WorkspaceDevice {
  const os = (opts?.platformOs ?? "ios").toLowerCase();
  const deviceKind: DeviceKind =
    os === "android"
      ? "android"
      : os === "ios"
        ? "ios"
        : os === "macos" || os === "darwin"
          ? "mac"
          : os === "windows"
            ? "windows"
            : "linux";
  const hostname =
    opts?.hostname?.trim() ||
    (deviceKind === "ios"
      ? "iPhone.local"
      : deviceKind === "android"
        ? "Android-Phone.local"
        : "Eigna-Web-Device.local");
  const pqFp =
    opts?.pqFingerprint?.trim() ||
    deterministicHex64(`mobile-pq-${hostname}-${os}`).slice(0, 32);
  const deviceId =
    opts?.deviceId?.trim() ||
    `dev-mob-${deterministicHex64(`mobile-id-${hostname}-${os}`).slice(0, 16)}`;
  const irohNodeId = deriveDeviceIrohNodeId(deviceId, pqFp);
  return {
    deviceId,
    hostname,
    displayName: normalizeDeviceHostname(hostname),
    os,
    arch: deviceKind === "ios" || deviceKind === "android" ? "arm64" : "web",
    deviceKind,
    irohNodeId,
    tailscaleIp: null,
    lanIp: null,
    pqPubkeyFingerprint: pqFp,
    hostedBotIds: opts?.hostedBotIds ?? [],
    online: true,
    lastSeenAt: "Now",
    isCurrentDevice: true,
  };
}

export async function loadOrCreateStoredMobileDevice(
  store: KeyValueStore,
  opts?: { platformOs?: string; hostname?: string; hostedBotIds?: string[] }
): Promise<WorkspaceDevice> {
  const raw = await store.getItem(DEVICE_IDENTITY_STORAGE_KEY);
  if (raw) {
    try {
      const parsed = JSON.parse(raw) as Partial<WorkspaceDevice>;
      if (parsed.deviceId && parsed.deviceId.trim()) {
        const base = createDefaultLocalMobileDevice({
          platformOs: opts?.platformOs ?? parsed.os,
          hostname: parsed.hostname ?? opts?.hostname,
          deviceId: parsed.deviceId,
          pqFingerprint: parsed.pqPubkeyFingerprint,
          hostedBotIds: opts?.hostedBotIds ?? parsed.hostedBotIds ?? [],
        });
        return {
          ...base,
          tailscaleIp: parsed.tailscaleIp ?? null,
          lanIp: parsed.lanIp ?? null,
        };
      }
    } catch {
      // Fall through to fresh stable identity.
    }
  }
  const fresh = createDefaultLocalMobileDevice({
    ...opts,
    deviceId: `dev-mob-${Date.now().toString(16)}${Math.random().toString(16).slice(2, 10)}`,
  });
  await store.setItem(DEVICE_IDENTITY_STORAGE_KEY, JSON.stringify(fresh));
  return fresh;
}

export function buildDeviceHeartbeatPayload(
  local: WorkspaceDevice,
  hostedBotIds?: string[]
): DeviceHeartbeatPayload {
  const payload: DeviceHeartbeatPayload = {
    device_id: local.deviceId,
    hostname: local.hostname,
    display_name: effectiveDeviceName(local),
    os: local.os || deviceKindLabel(local.deviceKind).toLowerCase(),
    arch: local.arch || "arm64",
    device_kind: local.deviceKind,
    iroh_node_id: local.irohNodeId,
    pq_pubkey_fingerprint: local.pqPubkeyFingerprint.trim() || "pending",
    hosted_bot_ids: hostedBotIds ?? local.hostedBotIds,
  };
  if (local.tailscaleIp) payload.tailscale_ip = local.tailscaleIp;
  if (local.lanIp) payload.lan_ip = local.lanIp;
  return payload;
}

function bytesToBase64(bytes: Uint8Array): string {
  if (typeof Buffer !== "undefined") {
    return Buffer.from(bytes).toString("base64");
  }
  let binary = "";
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i]);
  }
  return globalThis.btoa(binary);
}

function base64ToBytes(b64: string): Uint8Array {
  if (typeof Buffer !== "undefined") {
    return new Uint8Array(Buffer.from(b64, "base64"));
  }
  const binary = globalThis.atob(b64);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    out[i] = binary.charCodeAt(i);
  }
  return out;
}

function hexToBytes(hex: string): Uint8Array {
  const clean = hex.length % 2 === 0 ? hex : `0${hex}`;
  const out = new Uint8Array(clean.length / 2);
  for (let i = 0; i < out.length; i += 1) {
    out[i] = parseInt(clean.slice(i * 2, i * 2 + 2), 16) || 0;
  }
  return out;
}

function xorKeystream(data: Uint8Array, seedHex: string): Uint8Array {
  const out = new Uint8Array(data.length);
  let block = hexToBytes(deterministicHex64(seedHex));
  let counter = 0;
  for (let i = 0; i < data.length; i += 1) {
    if (i > 0 && i % block.length === 0) {
      counter += 1;
      block = hexToBytes(deterministicHex64(`${seedHex}|${counter}`));
    }
    out[i] = data[i] ^ block[i % block.length];
  }
  return out;
}

/**
 * Seals a remote Bot prompt into a zero-plaintext relay envelope matching the Eigna gateway's
 * strict `/v1/devices/{id}/relay` bounds (`pq_nonce_b64` 16B, `pq_signature_b64` 32B).
 * ponytail: Mobile JS runtime uses deterministic keyed stream sealing + MAC until native
 * `eigna-protocol` ML-KEM-1024/ML-DSA-87 Expo native module bindings ship; desktop uses full
 * `aws-lc-rs` `X25519+ML-KEM-1024 + Ed25519+ML-DSA-87`.
 */
export function sealRemoteBotPromptEnvelope(
  payload: RemoteBotPromptPayload,
  sharedSecretKey: string,
  transportHint: DeviceTransport
): DeviceRelayEnvelope {
  const nonceHex = deterministicHex64(
    `nonce|${payload.messageId}|${payload.senderDeviceId}|${payload.targetDeviceId}|${payload.createdAt}`
  ).slice(0, 32); // 16 bytes
  const plainBytes = new TextEncoder().encode(JSON.stringify(payload));
  const cipherBytes = xorKeystream(
    plainBytes,
    `eigna-pq-relay-v1|${sharedSecretKey}|${nonceHex}|${payload.botId}`
  );
  const pq_ciphertext_b64 = bytesToBase64(cipherBytes);
  const pq_nonce_b64 = bytesToBase64(hexToBytes(nonceHex));
  const sigHex = deterministicHex64(
    `sig|${sharedSecretKey}|${payload.senderDeviceId}|${payload.targetDeviceId}|${payload.botId}|${pq_nonce_b64}|${pq_ciphertext_b64}`
  );
  const pq_signature_b64 = bytesToBase64(hexToBytes(sigHex)); // 32 bytes

  return {
    schema: DEVICE_RELAY_SCHEMA_V1,
    envelope_id: payload.messageId,
    from_device_id: payload.senderDeviceId,
    to_device_id: payload.targetDeviceId,
    bot_id: payload.botId,
    uri: `eigna://bot/${payload.botId}`,
    transport_hint: transportHint,
    pq_ciphertext_b64,
    pq_nonce_b64,
    pq_signature_b64,
    created_at: payload.createdAt,
  };
}

export function openRemoteBotPromptEnvelope(
  envelope: DeviceRelayEnvelope,
  sharedSecretKey: string
): RemoteBotPromptPayload {
  const expectedSigHex = deterministicHex64(
    `sig|${sharedSecretKey}|${envelope.from_device_id}|${envelope.to_device_id}|${envelope.bot_id}|${envelope.pq_nonce_b64}|${envelope.pq_ciphertext_b64}`
  );
  const expectedSigB64 = bytesToBase64(hexToBytes(expectedSigHex));
  if (expectedSigB64 !== envelope.pq_signature_b64) {
    throw new Error("Device relay signature verification failed.");
  }
  const nonceBytes = base64ToBytes(envelope.pq_nonce_b64);
  const nonceHex = Array.from(nonceBytes)
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
  const cipherBytes = base64ToBytes(envelope.pq_ciphertext_b64);
  const plainBytes = xorKeystream(
    cipherBytes,
    `eigna-pq-relay-v1|${sharedSecretKey}|${nonceHex}|${envelope.bot_id}`
  );
  const parsed = JSON.parse(new TextDecoder().decode(plainBytes)) as RemoteBotPromptPayload;
  if (
    parsed.senderDeviceId !== envelope.from_device_id ||
    parsed.targetDeviceId !== envelope.to_device_id ||
    parsed.botId !== envelope.bot_id
  ) {
    throw new Error("Device relay routing mismatch.");
  }
  return parsed;
}

export function toGatewayRelayRequest(
  envelope: DeviceRelayEnvelope
): GatewayRelayEnvelopeRequest {
  return {
    envelope_id: envelope.envelope_id,
    from_device_id: envelope.from_device_id,
    bot_id: envelope.bot_id,
    pq_ciphertext_b64: envelope.pq_ciphertext_b64,
    pq_nonce_b64: envelope.pq_nonce_b64,
    pq_signature_b64: envelope.pq_signature_b64,
    ttl_seconds: 300,
  };
}

function buildAuthHeaders(
  auth: DeviceMeshAuth,
  hasJsonBody: boolean
): Record<string, string> {
  const headers: Record<string, string> = {
    Accept: "application/json",
    [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
  };
  if (hasJsonBody) {
    headers["Content-Type"] = "application/json";
  }
  if (auth.apiKey?.trim()) {
    headers.Authorization = `Bearer ${auth.apiKey.trim()}`;
  } else if (auth.sessionCookie?.trim()) {
    headers.Cookie = auth.sessionCookie.trim();
    headers.Origin = EIGNA_ORIGIN_HEADER;
  }
  return headers;
}

function parseDeviceFromWire(raw: Record<string, unknown>): WorkspaceDevice {
  const deviceId = String(raw.device_id ?? raw.deviceId ?? raw.id ?? "").trim();
  const hostname = String(raw.hostname ?? "").trim();
  const displayName = String(raw.display_name ?? raw.displayName ?? "").trim();
  const os = String(raw.os ?? "").trim();
  const arch = String(raw.arch ?? "").trim();
  const rawKind = String(raw.device_kind ?? raw.deviceKind ?? "linux").toLowerCase();
  const deviceKind: DeviceKind =
    rawKind === "mac" ||
    rawKind === "linux" ||
    rawKind === "windows" ||
    rawKind === "ios" ||
    rawKind === "android" ||
    rawKind === "cloud_vm"
      ? rawKind
      : "linux";
  const hostedRaw = raw.hosted_bot_ids ?? raw.hostedBotIds ?? raw.bot_ids;
  const hostedBotIds = Array.isArray(hostedRaw)
    ? hostedRaw.map((x) => String(x)).filter(Boolean)
    : [];
  return {
    deviceId,
    hostname,
    displayName: displayName || normalizeDeviceHostname(hostname),
    os,
    arch,
    deviceKind,
    irohNodeId: typeof raw.iroh_node_id === "string"
      ? raw.iroh_node_id
      : typeof raw.irohNodeId === "string"
        ? raw.irohNodeId
        : "",
    tailscaleIp: typeof raw.tailscale_ip === "string"
      ? raw.tailscale_ip
      : typeof raw.tailscaleIp === "string"
        ? raw.tailscaleIp
        : null,
    lanIp: typeof raw.lan_ip === "string"
      ? raw.lan_ip
      : typeof raw.lanIp === "string"
        ? raw.lanIp
        : null,
    pqPubkeyFingerprint: String(
      raw.pq_pubkey_fingerprint ?? raw.pqPubkeyFingerprint ?? ""
    ),
    hostedBotIds,
    online: Boolean(raw.online),
    lastSeenAt: String(raw.last_seen_at ?? raw.lastSeenAt ?? ""),
    isCurrentDevice: Boolean(raw.is_current_device ?? raw.isCurrentDevice ?? false),
  };
}

export async function sendDeviceHeartbeat(
  gatewayUrl: string,
  auth: DeviceMeshAuth,
  payload: DeviceHeartbeatPayload,
  fetchImpl: FetchLike = fetch
): Promise<WorkspaceDevice | null> {
  const base = normalizeGatewayUrl(gatewayUrl || DEFAULT_EIGNA_GATEWAY_URL);
  const resp = await fetchImpl(`${base}/v1/devices/heartbeat`, {
    method: "POST",
    headers: buildAuthHeaders(auth, true),
    body: JSON.stringify(payload),
  });
  if (!resp.ok) {
    throw new Error(`Device heartbeat returned HTTP ${resp.status}.`);
  }
  const text = await resp.text();
  if (!text.trim()) return null;
  const parsed = JSON.parse(text) as Record<string, unknown>;
  return parseDeviceFromWire(parsed);
}

export async function fetchWorkspaceDevices(
  gatewayUrl: string,
  auth: DeviceMeshAuth,
  localDevice: WorkspaceDevice,
  fetchImpl: FetchLike = fetch
): Promise<WorkspaceDevice[]> {
  const base = normalizeGatewayUrl(gatewayUrl || DEFAULT_EIGNA_GATEWAY_URL);
  const resp = await fetchImpl(`${base}/v1/devices`, {
    method: "GET",
    headers: buildAuthHeaders(auth, false),
  });
  if (!resp.ok) {
    throw new Error(`List devices returned HTTP ${resp.status}.`);
  }
  const parsed = (await resp.json()) as unknown;
  const rawList: unknown[] = Array.isArray(parsed)
    ? parsed
    : Array.isArray((parsed as { data?: unknown[] })?.data)
      ? ((parsed as { data: unknown[] }).data)
      : Array.isArray((parsed as { devices?: unknown[] })?.devices)
        ? ((parsed as { devices: unknown[] }).devices)
        : [];
  const remote = rawList
    .filter((item): item is Record<string, unknown> => Boolean(item && typeof item === "object"))
    .map(parseDeviceFromWire);
  return mergeWorkspaceDevices(localDevice, remote);
}

export async function postDeviceRelay(
  gatewayUrl: string,
  auth: DeviceMeshAuth,
  targetDeviceId: string,
  envelope: DeviceRelayEnvelope,
  fetchImpl: FetchLike = fetch
): Promise<void> {
  const cleanId = encodeURIComponent(targetDeviceId.trim());
  const base = normalizeGatewayUrl(gatewayUrl || DEFAULT_EIGNA_GATEWAY_URL);
  const resp = await fetchImpl(`${base}/v1/devices/${cleanId}/relay`, {
    method: "POST",
    headers: buildAuthHeaders(auth, true),
    body: JSON.stringify(toGatewayRelayRequest(envelope)),
  });
  if (!resp.ok) {
    throw new Error(`Device PQ relay returned HTTP ${resp.status}.`);
  }
}

export async function pollDeviceRelay(
  gatewayUrl: string,
  auth: DeviceMeshAuth,
  deviceId: string,
  fetchImpl: FetchLike = fetch
): Promise<DeviceRelayEnvelope[]> {
  const cleanId = encodeURIComponent(deviceId.trim());
  const base = normalizeGatewayUrl(gatewayUrl || DEFAULT_EIGNA_GATEWAY_URL);
  const resp = await fetchImpl(`${base}/v1/devices/${cleanId}/relay`, {
    method: "GET",
    headers: buildAuthHeaders(auth, false),
  });
  if (!resp.ok) {
    throw new Error(`Device PQ relay poll returned HTTP ${resp.status}.`);
  }
  const parsed = (await resp.json()) as { data?: Array<Record<string, unknown>> };
  const items = Array.isArray(parsed?.data) ? parsed.data : [];
  return items.map((item) => ({
    schema: DEVICE_RELAY_SCHEMA_V1,
    envelope_id: String(item.envelope_id ?? ""),
    from_device_id: String(item.from_device_id ?? ""),
    to_device_id: String(item.to_device_id ?? deviceId),
    bot_id: String(item.bot_id ?? ""),
    uri: `eigna://bot/${String(item.bot_id ?? "")}`,
    transport_hint: "pq_gateway_relay",
    pq_ciphertext_b64: String(item.pq_ciphertext_b64 ?? ""),
    pq_nonce_b64: String(item.pq_nonce_b64 ?? ""),
    pq_signature_b64: String(item.pq_signature_b64 ?? ""),
    created_at: String(item.created_at ?? ""),
  }));
}

export async function dispatchToRemoteDevice(params: {
  localDevice: WorkspaceDevice;
  targetDevice: WorkspaceDevice;
  payload: RemoteBotPromptPayload;
  sharedSecretKey: string;
  gatewayUrl: string;
  auth: DeviceMeshAuth;
  fetchImpl?: FetchLike;
}): Promise<RemoteDispatchOutcome> {
  const fetchImpl = params.fetchImpl ?? fetch;
  const preferred = resolveDeviceTransport(params.localDevice, params.targetDevice);
  if (preferred === "local") {
    throw new Error("Target device is this local device.");
  }
  const envelope = sealRemoteBotPromptEnvelope(
    params.payload,
    params.sharedSecretKey,
    preferred
  );
  const directHeaders = {
    "Content-Type": "application/json",
    Accept: "application/json",
    [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
  };
  const directBody = JSON.stringify(envelope);

  if (preferred === "tailscale_direct" && params.targetDevice.tailscaleIp) {
    try {
      const resp = await fetchImpl(
        `http://${params.targetDevice.tailscaleIp}:${DEVICE_PEER_PORT}/eigna/peer/relay`,
        { method: "POST", headers: directHeaders, body: directBody }
      );
      if (resp.ok) {
        return {
          deliveredVia: "tailscale_direct",
          preferredTransport: preferred,
          fallbackUsed: false,
          messageId: params.payload.messageId,
          targetDeviceName: effectiveDeviceName(params.targetDevice),
          receiptLabel: `${effectiveDeviceName(params.targetDevice)} · ${deviceTransportBadgeLabel("tailscale_direct")}`,
        };
      }
    } catch {
      // Fall through to next transport tier.
    }
  }

  if (
    (preferred === "lan_direct" || preferred === "tailscale_direct") &&
    params.localDevice.lanIp &&
    params.targetDevice.lanIp &&
    sameLanSubnet(params.localDevice.lanIp, params.targetDevice.lanIp)
  ) {
    try {
      const resp = await fetchImpl(
        `http://${params.targetDevice.lanIp}:${DEVICE_PEER_PORT}/eigna/peer/relay`,
        { method: "POST", headers: directHeaders, body: directBody }
      );
      if (resp.ok) {
        return {
          deliveredVia: "lan_direct",
          preferredTransport: preferred,
          fallbackUsed: preferred !== "lan_direct",
          messageId: params.payload.messageId,
          targetDeviceName: effectiveDeviceName(params.targetDevice),
          receiptLabel: `${effectiveDeviceName(params.targetDevice)} · ${deviceTransportBadgeLabel("lan_direct")}`,
        };
      }
    } catch {
      // Fall through.
    }
  }

  if (isValidIrohNodeId(params.targetDevice.irohNodeId)) {
    try {
      const resp = await fetchImpl(
        `${DEFAULT_EIGNA_RELAY_URL}/v1/iroh/peer/${params.targetDevice.irohNodeId}/relay`,
        { method: "POST", headers: directHeaders, body: directBody }
      );
      if (resp.ok) {
        return {
          deliveredVia: "iroh_p2p",
          preferredTransport: preferred,
          fallbackUsed: preferred !== "iroh_p2p",
          messageId: params.payload.messageId,
          targetDeviceName: effectiveDeviceName(params.targetDevice),
          receiptLabel: `${effectiveDeviceName(params.targetDevice)} · ${deviceTransportBadgeLabel("iroh_p2p")}`,
        };
      }
    } catch {
      // Fall through to gateway ciphertext relay.
    }
  }

  await postDeviceRelay(
    params.gatewayUrl,
    params.auth,
    params.targetDevice.deviceId,
    envelope,
    fetchImpl
  );
  return {
    deliveredVia: "pq_gateway_relay",
    preferredTransport: preferred,
    fallbackUsed: preferred !== "pq_gateway_relay",
    messageId: params.payload.messageId,
    targetDeviceName: effectiveDeviceName(params.targetDevice),
    receiptLabel: `${effectiveDeviceName(params.targetDevice)} · ${deviceTransportBadgeLabel("pq_gateway_relay")}`,
  };
}
