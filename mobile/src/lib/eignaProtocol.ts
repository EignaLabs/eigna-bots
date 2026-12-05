/**
 * Canonical TypeScript implementation of the `eigna://` URI Scheme (v1).
 * Matches `/backend/eigna-protocol/docs/URI-SCHEME.md` and `vendor/eigna-protocol/src/uri.rs`.
 */

export const EIGNA_PROTOCOL_HEADER = "X-Eigna-Protocol";
export const EIGNA_PROTOCOL_VERSION = "eigna/1";
export const EIGNA_URI_HEADER = "X-Eigna-Uri";
export const MAX_SEGMENT_LEN = 128;

export type EignaResourceKind =
  | "base"
  | "org"
  | "bot"
  | "vm"
  | "handoff"
  | "vault"
  | "plugin";

export type EignaUri =
  | { kind: "base"; modelId: string }
  | { kind: "org"; orgId: string; modelId: string }
  | { kind: "bot"; coworkerId: string }
  | { kind: "vm"; vmId: string }
  | { kind: "handoff"; handoffId: string }
  | { kind: "vault"; vaultId: string }
  | { kind: "plugin"; slug: string };

export type UriErrorCode =
  | "Empty"
  | "ContainsWhitespaceOrControl"
  | "ContainsBackslash"
  | "PercentEncodingNotAllowed"
  | "InvalidScheme"
  | "FragmentNotAllowed"
  | "QueryNotAllowed"
  | "InvalidPathStructure"
  | "EmptySegment"
  | "UserinfoNotAllowed"
  | "PortNotAllowed"
  | "PathTraversal"
  | "SegmentTooLong"
  | "InvalidSegment"
  | "UnknownResourceKind";

export class EignaUriError extends Error {
  readonly code: UriErrorCode;

  constructor(code: UriErrorCode, message: string) {
    super(message);
    this.name = "EignaUriError";
    this.code = code;
  }
}

function isAsciiAlnum(code: number): boolean {
  return (code >= 0x30 && code <= 0x39) || (code >= 0x61 && code <= 0x7a);
}

function isAllowedSegChar(code: number): boolean {
  return isAsciiAlnum(code) || code === 0x2d || code === 0x5f || code === 0x2e; // - _ .
}

export function validateAndNormalizeSegment(raw: string): string {
  if (raw.length === 0) {
    throw new EignaUriError("EmptySegment", "URI must not contain empty path segments");
  }
  if (raw === "." || raw === ".." || raw.includes("..")) {
    throw new EignaUriError("PathTraversal", "Path traversal sequence detected in URI");
  }
  if (raw.length > MAX_SEGMENT_LEN) {
    throw new EignaUriError(
      "SegmentTooLong",
      `URI segment length ${raw.length} exceeds maximum ${MAX_SEGMENT_LEN}`
    );
  }

  const normalized = raw.toLowerCase();
  const first = normalized.charCodeAt(0);
  const last = normalized.charCodeAt(normalized.length - 1);
  if (!isAsciiAlnum(first) || !isAsciiAlnum(last)) {
    throw new EignaUriError("InvalidSegment", `Invalid URI segment: ${raw}`);
  }
  for (let i = 0; i < normalized.length; i += 1) {
    if (!isAllowedSegChar(normalized.charCodeAt(i))) {
      throw new EignaUriError("InvalidSegment", `Invalid URI segment: ${raw}`);
    }
  }
  return normalized;
}

/**
 * Parses and canonicalizes an `eigna://` URI following all 11 normative steps in URI-SCHEME.md.
 */
export function parseEignaUri(input: string): EignaUri {
  // 1. Reject empty strings.
  if (input.length === 0) {
    throw new EignaUriError("Empty", "URI must not be empty");
  }

  // 2. Reject any non-ASCII, whitespace, or control character (0x00..0x20, 0x7F, Unicode).
  for (let i = 0; i < input.length; i += 1) {
    const code = input.charCodeAt(i);
    if (code <= 0x20 || code >= 0x7f) {
      throw new EignaUriError(
        "ContainsWhitespaceOrControl",
        "URI must not contain whitespace, control, or non-ASCII characters"
      );
    }
  }

  // 3. Reject backslash.
  if (input.includes("\\")) {
    throw new EignaUriError("ContainsBackslash", "URI must not contain backslashes");
  }

  // 4. Reject percent sign.
  if (input.includes("%")) {
    throw new EignaUriError(
      "PercentEncodingNotAllowed",
      "Percent-encoding is not allowed in canonical eigna:// URIs"
    );
  }

  // 5. Split once on "://".
  const sepIdx = input.indexOf("://");
  if (sepIdx === -1) {
    throw new EignaUriError("InvalidScheme", "URI scheme must be eigna://");
  }
  const scheme = input.slice(0, sepIdx);
  const rest = input.slice(sepIdx + 3);
  if (scheme.toLowerCase() !== "eigna") {
    throw new EignaUriError("InvalidScheme", "URI scheme must be eigna://");
  }

  // 6. Reject fragment (#) or query (?).
  if (rest.includes("#")) {
    throw new EignaUriError(
      "FragmentNotAllowed",
      "Fragments (#) are not allowed in canonical eigna:// URIs"
    );
  }
  if (rest.includes("?")) {
    throw new EignaUriError(
      "QueryNotAllowed",
      "Query strings (?) are not allowed in canonical eigna:// URIs"
    );
  }

  // 7. Split authority and path at first "/".
  const slashIdx = rest.indexOf("/");
  if (slashIdx === -1) {
    throw new EignaUriError("InvalidPathStructure", "Invalid path structure for resource kind");
  }
  const authorityRaw = rest.slice(0, slashIdx);
  const pathRaw = rest.slice(slashIdx + 1);

  // 8. Reject empty authority, userinfo (@), or port (:).
  if (authorityRaw.length === 0) {
    throw new EignaUriError("EmptySegment", "URI authority must not be empty");
  }
  if (authorityRaw.includes("@")) {
    throw new EignaUriError("UserinfoNotAllowed", "Userinfo (@) is not allowed in eigna:// URIs");
  }
  if (authorityRaw.includes(":")) {
    throw new EignaUriError("PortNotAllowed", "Port (:) is not allowed in eigna:// URIs");
  }

  // 9. Normalize authority to ASCII lowercase.
  const authority = authorityRaw.toLowerCase();

  // 10. Split path on "/" and validate every segment.
  const rawSegments = pathRaw.split("/");
  const segments = rawSegments.map((seg) => validateAndNormalizeSegment(seg));

  // 11. Match authority and exact segment count against the seven v1 resource kinds.
  switch (authority) {
    case "base":
      if (segments.length !== 1) {
        throw new EignaUriError("InvalidPathStructure", "Expected eigna://base/<model_id>");
      }
      return { kind: "base", modelId: segments[0] };
    case "org":
      if (segments.length !== 3 || segments[1] !== "model") {
        throw new EignaUriError(
          "InvalidPathStructure",
          "Expected eigna://org/<org_id>/model/<model_id>"
        );
      }
      return { kind: "org", orgId: segments[0], modelId: segments[2] };
    case "bot":
      if (segments.length !== 1) {
        throw new EignaUriError("InvalidPathStructure", "Expected eigna://bot/<bot_id>");
      }
      return { kind: "bot", coworkerId: segments[0] };
    case "vm":
      if (segments.length !== 1) {
        throw new EignaUriError("InvalidPathStructure", "Expected eigna://vm/<vm_id>");
      }
      return { kind: "vm", vmId: segments[0] };
    case "handoff":
      if (segments.length !== 1) {
        throw new EignaUriError("InvalidPathStructure", "Expected eigna://handoff/<handoff_id>");
      }
      return { kind: "handoff", handoffId: segments[0] };
    case "vault":
      if (segments.length !== 1) {
        throw new EignaUriError("InvalidPathStructure", "Expected eigna://vault/<vault_id>");
      }
      return { kind: "vault", vaultId: segments[0] };
    case "plugin":
      if (segments.length !== 1) {
        throw new EignaUriError("InvalidPathStructure", "Expected eigna://plugin/<slug>");
      }
      return { kind: "plugin", slug: segments[0] };
    default:
      throw new EignaUriError(
        "UnknownResourceKind",
        `Unknown eigna:// resource kind: ${authority}`
      );
  }
}

export function formatEignaUri(uri: EignaUri): string {
  switch (uri.kind) {
    case "base":
      return `eigna://base/${validateAndNormalizeSegment(uri.modelId)}`;
    case "org":
      return `eigna://org/${validateAndNormalizeSegment(uri.orgId)}/model/${validateAndNormalizeSegment(uri.modelId)}`;
    case "bot":
      return `eigna://bot/${validateAndNormalizeSegment(uri.coworkerId)}`;
    case "vm":
      return `eigna://vm/${validateAndNormalizeSegment(uri.vmId)}`;
    case "handoff":
      return `eigna://handoff/${validateAndNormalizeSegment(uri.handoffId)}`;
    case "vault":
      return `eigna://vault/${validateAndNormalizeSegment(uri.vaultId)}`;
    case "plugin":
      return `eigna://plugin/${validateAndNormalizeSegment(uri.slug)}`;
  }
}

export function tryParseEignaUri(input: string): EignaUri | null {
  try {
    return parseEignaUri(input);
  } catch {
    return null;
  }
}

export function sanitizeUriSegment(raw: string): string | null {
  let out = raw
    .trim()
    .toLowerCase()
    .replace(/\s+/g, "-")
    .replace(/[^a-z0-9._-]/g, "");
  while (out.includes("..")) {
    out = out.replace(/\.\./g, ".");
  }
  out = out.replace(/^[^a-z0-9]+|[^a-z0-9]+$/g, "");
  if (!out || out.length > MAX_SEGMENT_LEN) {
    return null;
  }
  return out;
}

export function buildModelUri(
  orgSlugOrId: string | null | undefined,
  modelId: string,
  tier: "base" | "company" | "custom"
): string | null {
  const cleanModel = sanitizeUriSegment(modelId);
  if (!cleanModel) return null;
  if (tier === "base" || cleanModel === "eigna-base") {
    return formatEignaUri({ kind: "base", modelId: cleanModel });
  }
  const cleanOrg = orgSlugOrId ? sanitizeUriSegment(orgSlugOrId) : null;
  if (cleanOrg) {
    return formatEignaUri({ kind: "org", orgId: cleanOrg, modelId: cleanModel });
  }
  return formatEignaUri({ kind: "base", modelId: cleanModel });
}

export function buildSharedVmUri(): string {
  return formatEignaUri({ kind: "vm", vmId: "shared" });
}

export function buildLocalVaultUri(): string {
  return formatEignaUri({ kind: "vault", vaultId: "mobile" });
}

export function buildPluginUri(slug: string): string | null {
  const clean = sanitizeUriSegment(slug);
  return clean ? formatEignaUri({ kind: "plugin", slug: clean }) : null;
}

export function buildBotUri(coworkerId: string): string | null {
  const clean = sanitizeUriSegment(coworkerId);
  return clean ? formatEignaUri({ kind: "bot", coworkerId: clean }) : null;
}

export function eignaProtocolHeaders(resourceUri?: string | null): Record<string, string> {
  const headers: Record<string, string> = {
    [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
  };
  if (resourceUri) {
    const parsed = parseEignaUri(resourceUri);
    headers[EIGNA_URI_HEADER] = formatEignaUri(parsed);
  }
  return headers;
}
