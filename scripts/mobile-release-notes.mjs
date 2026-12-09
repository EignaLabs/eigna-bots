#!/usr/bin/env node
/**
 * Mobile release changelog extractor and store publisher (Apple TestFlight & Google Play).
 * Parses canonical `RELEASE_CHANGELOG` directly from `desktop-gpui/src/whats_new.rs`
 * (or any compatible Rust / TypeScript changelog file passed via `--source`).
 * Uses Node.js standard library only (zero third-party runtime dependencies).
 *
 * Usage:
 *   node scripts/mobile-release-notes.mjs --extract-only 0.18.0 [--max-length 4000]
 *   node scripts/mobile-release-notes.mjs --publish --bundle-id ai.eigna.bots.mobile --version 0.18.0 --build 22 --group "Eigna Bots Testers"
 *   node scripts/mobile-release-notes.mjs --publish-play --package ai.eigna.bots.mobile --version 0.18.0 --aab dist/Eigna-Bots-0.18.0-android.aab --track internal
 */

import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const DEFAULT_WHATS_NEW_PATH = path.resolve(__dirname, "../desktop-gpui/src/whats_new.rs");
const ASC_API_BASE = "https://api.appstoreconnect.apple.com/v1";
const GOOGLE_TOKEN_URI = "https://oauth2.googleapis.com/token";
const GOOGLE_PLAY_SCOPE = "https://www.googleapis.com/auth/androidpublisher";
const GOOGLE_PLAY_API_BASE = "https://androidpublisher.googleapis.com";
const TESTFLIGHT_MAX_CHARS = 4000;
const GOOGLE_PLAY_MAX_CHARS = 500;

export function normalizeVersion(version) {
  return String(version ?? "").trim().replace(/^v/i, "");
}

function tokenizeChangelogLiteral(source, startIndex) {
  const tokens = [];
  let i = startIndex;
  const len = source.length;
  let bracketDepth = 0;

  while (i < len) {
    const ch = source[i];
    if (/\s/.test(ch)) {
      i += 1;
      continue;
    }
    if (ch === "/" && source[i + 1] === "/") {
      i += 2;
      while (i < len && source[i] !== "\n") i += 1;
      continue;
    }
    if (ch === "/" && source[i + 1] === "*") {
      i += 2;
      while (i < len && !(source[i] === "*" && source[i + 1] === "/")) i += 1;
      i += 2;
      continue;
    }
    // Rust slice borrow prefix `&[`
    if (ch === "&" && source[i + 1] === "[") {
      i += 1;
      continue;
    }
    if (ch === ":" && source[i + 1] === ":") {
      tokens.push({ type: "punct", value: "::" });
      i += 2;
      continue;
    }
    if (ch === "[" || ch === "]" || ch === "{" || ch === "}" || ch === ":" || ch === ",") {
      tokens.push({ type: "punct", value: ch });
      if (ch === "[") bracketDepth += 1;
      if (ch === "]") {
        bracketDepth -= 1;
        if (bracketDepth === 0) break;
      }
      i += 1;
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") {
      const quote = ch;
      i += 1;
      let out = "";
      while (i < len && source[i] !== quote) {
        if (source[i] === "\\") {
          i += 1;
          const esc = source[i];
          if (esc === "n") out += "\n";
          else if (esc === "r") out += "\r";
          else if (esc === "t") out += "\t";
          else if (esc === "u" && source[i + 1] === "{") {
            const closeBrace = source.indexOf("}", i + 2);
            if (closeBrace !== -1) {
              const codePoint = parseInt(source.slice(i + 2, closeBrace), 16);
              out += String.fromCodePoint(codePoint);
              i = closeBrace;
            }
          } else if (esc === "u" && /^[0-9a-fA-F]{4}$/.test(source.slice(i + 1, i + 5))) {
            out += String.fromCharCode(parseInt(source.slice(i + 1, i + 5), 16));
            i += 4;
          } else {
            out += esc ?? "";
          }
        } else {
          out += source[i];
        }
        i += 1;
      }
      if (source[i] !== quote) {
        throw new Error("Unterminated string literal while parsing RELEASE_CHANGELOG.");
      }
      i += 1;
      tokens.push({ type: "string", value: out });
      continue;
    }
    if (/[A-Za-z_$]/.test(ch)) {
      let ident = ch;
      i += 1;
      while (i < len && /[A-Za-z0-9_$]/.test(source[i])) {
        ident += source[i];
        i += 1;
      }
      tokens.push({ type: "ident", value: ident });
      continue;
    }
    throw new Error(`Unexpected token "${ch}" while parsing RELEASE_CHANGELOG.`);
  }

  return tokens;
}

export function parseReleaseChangelog(whatsNewSource) {
  const marker = /(?:pub\s+const|export\s+const)\s+RELEASE_CHANGELOG\b[^=]*=\s*(?:&\s*)?/;
  const match = marker.exec(whatsNewSource);
  if (!match) {
    throw new Error("Could not locate RELEASE_CHANGELOG definition in changelog source.");
  }
  const arrayStart = whatsNewSource.indexOf("[", match.index + match[0].length);
  if (arrayStart === -1) {
    throw new Error("Could not locate RELEASE_CHANGELOG array opening bracket.");
  }

  const tokens = tokenizeChangelogLiteral(whatsNewSource, arrayStart);
  let pos = 0;

  function peek(offset = 0) {
    return tokens[pos + offset];
  }
  function consume(expected) {
    const tok = tokens[pos];
    if (!tok || (expected && (tok.type !== "punct" || tok.value !== expected))) {
      throw new Error(`Expected "${expected}" while parsing RELEASE_CHANGELOG.`);
    }
    pos += 1;
    return tok;
  }
  function parseValue() {
    const tok = peek();
    if (!tok) throw new Error("Unexpected end of RELEASE_CHANGELOG.");
    if (tok.type === "string") {
      pos += 1;
      return tok.value;
    }
    if (tok.type === "punct" && tok.value === "[") {
      return parseArray();
    }
    if (tok.type === "punct" && tok.value === "{") {
      return parseObject();
    }
    // Rust struct literal e.g. `ReleaseChangelogEntry { ... }`
    if (tok.type === "ident" && peek(1)?.type === "punct" && peek(1)?.value === "{") {
      pos += 1;
      return parseObject();
    }
    // Rust enum path e.g. `ReleaseKind::Feature` -> "feature"
    if (tok.type === "ident" && peek(1)?.type === "punct" && peek(1)?.value === "::") {
      let pathVal = tok.value;
      pos += 1;
      while (peek()?.type === "punct" && peek()?.value === "::") {
        pos += 1;
        const seg = peek();
        if (!seg || seg.type !== "ident") {
          throw new Error("Expected identifier after '::' in RELEASE_CHANGELOG.");
        }
        pathVal = seg.value;
        pos += 1;
      }
      return pathVal.toLowerCase();
    }
    throw new Error(`Unsupported literal value "${tok.value}" in RELEASE_CHANGELOG.`);
  }
  function parseArray() {
    consume("[");
    const arr = [];
    while (peek() && !(peek().type === "punct" && peek().value === "]")) {
      arr.push(parseValue());
      if (peek()?.type === "punct" && peek()?.value === ",") {
        consume(",");
      }
    }
    consume("]");
    return arr;
  }
  function parseObject() {
    consume("{");
    const obj = {};
    while (peek() && !(peek().type === "punct" && peek().value === "}")) {
      const keyTok = tokens[pos];
      if (!keyTok || (keyTok.type !== "ident" && keyTok.type !== "string")) {
        throw new Error("Expected object key while parsing RELEASE_CHANGELOG.");
      }
      pos += 1;
      consume(":");
      obj[keyTok.value] = parseValue();
      if (peek()?.type === "punct" && peek()?.value === ",") {
        consume(",");
      }
    }
    consume("}");
    return obj;
  }

  const parsed = parseArray();
  if (!Array.isArray(parsed)) {
    throw new Error("RELEASE_CHANGELOG did not parse as an array.");
  }
  return parsed;
}

export function extractChangelogForVersion(whatsNewSource, version, options = {}) {
  const maxLength = options.maxLength ?? TESTFLIGHT_MAX_CHARS;
  if (!Number.isInteger(maxLength) || maxLength < 32) {
    throw new Error(`maxLength must be an integer >= 32 (got ${maxLength}).`);
  }

  const target = normalizeVersion(version);
  if (!target) {
    throw new Error("Release version is required.");
  }

  const entries = parseReleaseChangelog(whatsNewSource);
  const entry = entries.find((item) => normalizeVersion(item.version) === target);
  if (!entry) {
    const available = entries.map((item) => item.version).join(", ");
    throw new Error(`No RELEASE_CHANGELOG entry found for version "${target}". Available: ${available}`);
  }

  const title = String(entry.title ?? "").trim();
  const bullets = Array.isArray(entry.bullets)
    ? entry.bullets.map((b) => String(b).trim()).filter(Boolean)
    : [];

  const header = title ? `Eigna Bots v${target} - ${title}` : `Eigna Bots v${target}`;
  if (header.length >= maxLength) {
    return `${header.slice(0, maxLength - 3).trimEnd()}...`;
  }

  let output = header;
  let addedBullets = 0;
  for (const bullet of bullets) {
    const line = `\n• ${bullet}`;
    if (output.length + line.length <= maxLength) {
      output += line;
      addedBullets += 1;
    } else if (addedBullets === 0) {
      const remaining = maxLength - output.length - 6;
      if (remaining > 12) {
        output += `\n• ${bullet.slice(0, remaining).trimEnd()}...`;
      }
      break;
    } else {
      break;
    }
  }

  return output;
}

function encodeBase64Url(input) {
  const buf = typeof input === "string" ? Buffer.from(input, "utf8") : input;
  return buf.toString("base64url");
}

export function createAscJwt({ keyId, issuerId, privateKeyPem, nowSeconds }) {
  if (!keyId || typeof keyId !== "string") {
    throw new Error("App Store Connect keyId is required.");
  }
  if (!issuerId || typeof issuerId !== "string") {
    throw new Error("App Store Connect issuerId is required.");
  }
  if (!privateKeyPem || typeof privateKeyPem !== "string") {
    throw new Error("App Store Connect privateKeyPem is required.");
  }

  const iat = Math.floor(nowSeconds ?? Date.now() / 1000);
  const header = encodeBase64Url(JSON.stringify({ alg: "ES256", kid: keyId.trim(), typ: "JWT" }));
  const payload = encodeBase64Url(
    JSON.stringify({
      iss: issuerId.trim(),
      iat,
      exp: iat + 900,
      aud: "appstoreconnect-v1",
    })
  );
  const signingInput = `${header}.${payload}`;
  const signature = crypto.sign("sha256", Buffer.from(signingInput, "utf8"), {
    key: privateKeyPem,
    dsaEncoding: "ieee-p1363",
  });
  if (signature.length !== 64) {
    throw new Error(`Expected 64-byte P-256 IEEE-P1363 signature, got ${signature.length} bytes.`);
  }
  return `${signingInput}.${encodeBase64Url(signature)}`;
}

export function createGoogleServiceAccountJwt({
  clientEmail,
  privateKeyPem,
  scope = GOOGLE_PLAY_SCOPE,
  tokenUri = GOOGLE_TOKEN_URI,
  nowSeconds,
}) {
  if (!clientEmail || typeof clientEmail !== "string") {
    throw new Error("Google service account clientEmail is required.");
  }
  if (!privateKeyPem || typeof privateKeyPem !== "string") {
    throw new Error("Google service account privateKeyPem is required.");
  }

  const iat = Math.floor(nowSeconds ?? Date.now() / 1000);
  const header = encodeBase64Url(JSON.stringify({ alg: "RS256", typ: "JWT" }));
  const payload = encodeBase64Url(
    JSON.stringify({
      iss: clientEmail.trim(),
      scope,
      aud: tokenUri,
      iat,
      exp: iat + 3600,
    })
  );
  const signingInput = `${header}.${payload}`;
  const signature = crypto.sign("RSA-SHA256", Buffer.from(signingInput, "utf8"), privateKeyPem);
  return `${signingInput}.${encodeBase64Url(signature)}`;
}

function formatApiErrors(bodyText) {
  try {
    const parsed = JSON.parse(bodyText);
    if (Array.isArray(parsed.errors) && parsed.errors.length > 0) {
      return parsed.errors
        .map((e) => [e.status, e.code, e.title, e.detail].filter(Boolean).join(" | "))
        .join("; ");
    }
    if (parsed.error?.message) {
      return `${parsed.error.code ?? ""} ${parsed.error.message}`.trim();
    }
    if (parsed.error_description) {
      return `${parsed.error ?? "error"}: ${parsed.error_description}`;
    }
  } catch {
    // Fall through to raw body snippet.
  }
  return bodyText.slice(0, 600);
}

function defaultSleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export async function publishTestFlightNotes({
  bundleId,
  version,
  buildNumber,
  whatsNew,
  groupName = "Eigna Bots Testers",
  keyId,
  issuerId,
  privateKeyPem,
  maxPolls = 24,
  pollIntervalMs = 15_000,
  fetchImpl = globalThis.fetch,
  sleepImpl = defaultSleep,
  log = console.log,
}) {
  const normVersion = normalizeVersion(version);
  const targetBuild = String(buildNumber).trim();
  if (!bundleId || !normVersion || !targetBuild) {
    throw new Error("bundleId, version, and buildNumber are required.");
  }

  let cachedToken = null;
  let tokenMintedAt = 0;
  function getToken() {
    const now = Math.floor(Date.now() / 1000);
    if (!cachedToken || now - tokenMintedAt > 600) {
      cachedToken = createAscJwt({ keyId, issuerId, privateKeyPem, nowSeconds: now });
      tokenMintedAt = now;
    }
    return cachedToken;
  }

  async function ascRequest(method, apiPath, body) {
    const headers = {
      Authorization: `Bearer ${getToken()}`,
      Accept: "application/json",
    };
    const init = { method, headers };
    if (body !== undefined) {
      headers["Content-Type"] = "application/json";
      init.body = JSON.stringify(body);
    }
    const res = await fetchImpl(`${ASC_API_BASE}${apiPath}`, init);
    const text = res.status === 204 ? "" : await res.text();
    if (!res.ok) {
      const detail = formatApiErrors(text);
      const err = new Error(`App Store Connect ${method} ${apiPath} failed (${res.status}): ${detail}`);
      err.status = res.status;
      err.detail = detail;
      throw err;
    }
    return text ? JSON.parse(text) : null;
  }

  const appsRes = await ascRequest("GET", `/apps?filter[bundleId]=${encodeURIComponent(bundleId)}`);
  const app = appsRes?.data?.[0];
  if (!app?.id) {
    throw new Error(`No App Store Connect app found for bundleId "${bundleId}".`);
  }
  const appId = app.id;
  log(`Resolved App Store Connect app id=${appId} for bundleId=${bundleId}`);

  let matchedBuild = null;
  for (let attempt = 1; attempt <= maxPolls; attempt += 1) {
    const buildsRes = await ascRequest(
      "GET",
      `/builds?filter[app]=${encodeURIComponent(appId)}&filter[version]=${encodeURIComponent(targetBuild)}&sort=-uploadedDate&limit=10&include=preReleaseVersion`
    );
    const preReleaseById = new Map(
      (buildsRes?.included ?? [])
        .filter((item) => item.type === "preReleaseVersions")
        .map((item) => [item.id, item.attributes?.version])
    );

    const builds = buildsRes?.data ?? [];
    const candidate = builds.find((b) => {
      if (String(b.attributes?.version ?? "") !== targetBuild) return false;
      const preId = b.relationships?.preReleaseVersion?.data?.id;
      if (!preId) return true;
      const preVersion = preReleaseById.get(preId);
      return !preVersion || normalizeVersion(preVersion) === normVersion;
    });

    if (candidate) {
      matchedBuild = candidate;
      const state = candidate.attributes?.processingState ?? "UNKNOWN";
      log(
        `[poll ${attempt}/${maxPolls}] Found build id=${candidate.id} (v${normVersion} build ${targetBuild}) state=${state}`
      );
      if (state === "FAILED" || state === "INVALID") {
        throw new Error(
          `App Store Connect rejected build id=${candidate.id} (v${normVersion} build ${targetBuild}) with processingState=${state}.`
        );
      }
      if (state === "VALID") {
        break;
      }
    } else {
      log(
        `[poll ${attempt}/${maxPolls}] Build v${normVersion} (${targetBuild}) not listed yet in App Store Connect.`
      );
    }

    if (attempt < maxPolls) {
      await sleepImpl(pollIntervalMs);
    }
  }

  if (!matchedBuild) {
    throw new Error(
      `Timed out after ${maxPolls} polls waiting for App Store Connect build v${normVersion} (${targetBuild}) on app ${bundleId}.`
    );
  }

  const buildId = matchedBuild.id;
  const processingState = matchedBuild.attributes?.processingState ?? "UNKNOWN";

  const locPath = `/builds/${encodeURIComponent(buildId)}/betaBuildLocalizations`;
  const locRes = await ascRequest("GET", locPath);
  const existingEnUs = (locRes?.data ?? []).find((item) => item.attributes?.locale === "en-US");

  let localizationAction = "created";
  if (existingEnUs?.id) {
    await ascRequest("PATCH", `/betaBuildLocalizations/${encodeURIComponent(existingEnUs.id)}`, {
      data: {
        type: "betaBuildLocalizations",
        id: existingEnUs.id,
        attributes: { whatsNew },
      },
    });
    localizationAction = "updated";
  } else {
    await ascRequest("POST", "/betaBuildLocalizations", {
      data: {
        type: "betaBuildLocalizations",
        attributes: { locale: "en-US", whatsNew },
        relationships: {
          build: {
            data: { type: "builds", id: buildId },
          },
        },
      },
    });
  }
  log(`TestFlight What to Test (en-US) ${localizationAction} for build id=${buildId} (${whatsNew.length} chars).`);

  let externalGroupAttached = false;
  let externalGroupId = null;
  if (groupName) {
    const groupsRes = await ascRequest(
      "GET",
      `/betaGroups?filter[app]=${encodeURIComponent(appId)}&filter[name]=${encodeURIComponent(groupName)}`
    );
    const group = (groupsRes?.data ?? []).find(
      (g) => String(g.attributes?.name ?? "").trim().toLowerCase() === groupName.trim().toLowerCase()
    );
    if (!group?.id) {
      log(
        `External TestFlight group "${groupName}" does not exist yet in App Store Connect; skipping external group attach.`
      );
    } else {
      externalGroupId = group.id;
      try {
        await ascRequest("POST", `/betaGroups/${encodeURIComponent(group.id)}/relationships/builds`, {
          data: [{ type: "builds", id: buildId }],
        });
        externalGroupAttached = true;
        log(`Attached build id=${buildId} to TestFlight group "${group.attributes?.name ?? groupName}" (id=${group.id}).`);
      } catch (err) {
        if (err?.status === 409) {
          externalGroupAttached = true;
          log(`Build id=${buildId} is already attached to TestFlight group "${group.attributes?.name ?? groupName}".`);
        } else {
          throw err;
        }
      }
    }
  }

  return {
    appId,
    buildId,
    processingState,
    localizationAction,
    externalGroupAttached,
    externalGroupId,
    externalGroupName: groupName,
  };
}

export async function publishGooglePlayBundle({
  packageName,
  version,
  aabBuffer,
  releaseNotes,
  track = "internal",
  serviceAccount,
  fetchImpl = globalThis.fetch,
  log = console.log,
}) {
  const normVersion = normalizeVersion(version);
  if (!packageName || !normVersion || !aabBuffer?.length) {
    throw new Error("packageName, version, and non-empty aabBuffer are required.");
  }
  if (!serviceAccount?.client_email || !serviceAccount?.private_key) {
    throw new Error("Google Play serviceAccount must include client_email and private_key.");
  }

  const tokenUri = serviceAccount.token_uri || GOOGLE_TOKEN_URI;
  const assertion = createGoogleServiceAccountJwt({
    clientEmail: serviceAccount.client_email,
    privateKeyPem: serviceAccount.private_key,
    scope: GOOGLE_PLAY_SCOPE,
    tokenUri,
  });

  const tokenRes = await fetchImpl(tokenUri, {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded" },
    body: `grant_type=${encodeURIComponent("urn:ietf:params:oauth:grant-type:jwt-bearer")}&assertion=${encodeURIComponent(assertion)}`,
  });
  const tokenText = await tokenRes.text();
  if (!tokenRes.ok) {
    throw new Error(`Google OAuth2 token exchange failed (${tokenRes.status}): ${formatApiErrors(tokenText)}`);
  }
  const { access_token: accessToken } = JSON.parse(tokenText);
  if (!accessToken) {
    throw new Error("Google OAuth2 token response missing access_token.");
  }

  const encodedPkg = encodeURIComponent(packageName);
  async function playRequest(method, url, body, contentType = "application/json") {
    const headers = { Authorization: `Bearer ${accessToken}`, Accept: "application/json" };
    const init = { method, headers };
    if (body !== undefined) {
      headers["Content-Type"] = contentType;
      init.body = contentType === "application/json" ? JSON.stringify(body) : body;
    }
    const res = await fetchImpl(url, init);
    const text = res.status === 204 ? "" : await res.text();
    if (!res.ok) {
      const detail = formatApiErrors(text);
      const err = new Error(`Google Play ${method} ${url} failed (${res.status}): ${detail}`);
      err.status = res.status;
      err.detail = detail;
      throw err;
    }
    return text ? JSON.parse(text) : null;
  }

  const edit = await playRequest(
    "POST",
    `${GOOGLE_PLAY_API_BASE}/androidpublisher/v3/applications/${encodedPkg}/edits`,
    {}
  );
  const editId = edit?.id;
  if (!editId) {
    throw new Error("Google Play API did not return an edit id.");
  }

  const upload = await playRequest(
    "POST",
    `${GOOGLE_PLAY_API_BASE}/upload/androidpublisher/v3/applications/${encodedPkg}/edits/${encodeURIComponent(editId)}/bundles?uploadType=media`,
    aabBuffer,
    "application/octet-stream"
  );
  const versionCode = String(upload?.versionCode ?? "");
  if (!versionCode) {
    throw new Error("Google Play bundle upload did not return a versionCode.");
  }
  log(`Uploaded Android App Bundle for ${packageName} (versionCode=${versionCode}, editId=${editId}).`);

  const trackUrl = `${GOOGLE_PLAY_API_BASE}/androidpublisher/v3/applications/${encodedPkg}/edits/${encodeURIComponent(editId)}/tracks/${encodeURIComponent(track)}`;
  let releaseStatus = "completed";
  const buildTrackPayload = (status) => ({
    track,
    releases: [
      {
        name: normVersion,
        versionCodes: [versionCode],
        status,
        releaseNotes: [{ language: "en-US", text: releaseNotes }],
      },
    ],
  });

  try {
    await playRequest("PUT", trackUrl, buildTrackPayload("completed"));
  } catch (err) {
    if (err?.status === 400 && /draft/i.test(String(err.detail ?? err.message))) {
      log(`Google Play app is currently in draft state; retrying track "${track}" update with status=draft.`);
      releaseStatus = "draft";
      await playRequest("PUT", trackUrl, buildTrackPayload("draft"));
    } else {
      throw err;
    }
  }

  await playRequest(
    "POST",
    `${GOOGLE_PLAY_API_BASE}/androidpublisher/v3/applications/${encodedPkg}/edits/${encodeURIComponent(editId)}:commit`
  );
  log(
    `Committed Google Play editId=${editId} on track="${track}" (status=${releaseStatus}, versionCode=${versionCode}, notes=${releaseNotes.length} chars).`
  );

  return {
    editId,
    versionCode,
    track,
    status: releaseStatus,
    notesLength: releaseNotes.length,
  };
}

function parseCliArgs(argv) {
  const args = { flags: {}, positionals: [] };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg.startsWith("--")) {
      const key = arg.slice(2);
      const next = argv[i + 1];
      if (!next || next.startsWith("--")) {
        args.flags[key] = true;
      } else {
        args.flags[key] = next;
        i += 1;
      }
    } else {
      args.positionals.push(arg);
    }
  }
  return args;
}

async function main() {
  const { flags, positionals } = parseCliArgs(process.argv.slice(2));
  const sourcePath = path.resolve(String(flags.source || DEFAULT_WHATS_NEW_PATH));
  const whatsNewSource = fs.readFileSync(sourcePath, "utf8");

  if (flags["extract-only"]) {
    const version =
      typeof flags["extract-only"] === "string"
        ? flags["extract-only"]
        : flags.version || positionals[0];
    const maxLength = flags["max-length"] ? Number(flags["max-length"]) : TESTFLIGHT_MAX_CHARS;
    const notes = extractChangelogForVersion(whatsNewSource, version, { maxLength });
    process.stdout.write(`${notes}\n`);
    return;
  }

  if (flags.publish) {
    const bundleId = String(flags["bundle-id"] || "ai.eigna.bots.mobile");
    const version = String(flags.version || "");
    const buildNumber = String(flags.build || "");
    const groupName = flags.group === false ? "" : String(flags.group || "Eigna Bots Testers");
    const maxPolls = flags["max-polls"] ? Number(flags["max-polls"]) : 24;
    const pollIntervalMs = flags["poll-interval-ms"] ? Number(flags["poll-interval-ms"]) : 15_000;

    const keyId = process.env.APPLE_API_KEY_ID || "";
    const issuerId = process.env.APPLE_API_KEY_ISSUER_ID || "";
    const keyPath = process.env.APPLE_API_KEY_P8_PATH || "";
    if (!keyId || !issuerId || !keyPath) {
      throw new Error(
        "Missing required environment variables: APPLE_API_KEY_ID, APPLE_API_KEY_ISSUER_ID, APPLE_API_KEY_P8_PATH."
      );
    }
    const privateKeyPem = fs.readFileSync(keyPath, "utf8");
    const whatsNew = extractChangelogForVersion(whatsNewSource, version, {
      maxLength: TESTFLIGHT_MAX_CHARS,
    });

    await publishTestFlightNotes({
      bundleId,
      version,
      buildNumber,
      whatsNew,
      groupName,
      keyId,
      issuerId,
      privateKeyPem,
      maxPolls,
      pollIntervalMs,
    });
    return;
  }

  if (flags["publish-play"]) {
    const packageName = String(flags.package || "ai.eigna.bots.mobile");
    const version = String(flags.version || "");
    const aabPath = String(flags.aab || "");
    const track = String(flags.track || "internal");
    if (!aabPath) {
      throw new Error("--aab <path> is required for --publish-play.");
    }

    const saPath = process.env.GOOGLE_PLAY_SERVICE_ACCOUNT_JSON_PATH || "";
    const saRaw = saPath
      ? fs.readFileSync(saPath, "utf8")
      : process.env.GOOGLE_PLAY_SERVICE_ACCOUNT_JSON || "";
    if (!saRaw.trim()) {
      throw new Error(
        "Missing GOOGLE_PLAY_SERVICE_ACCOUNT_JSON_PATH or GOOGLE_PLAY_SERVICE_ACCOUNT_JSON."
      );
    }
    const serviceAccount = JSON.parse(saRaw);
    const aabBuffer = fs.readFileSync(path.resolve(aabPath));
    const releaseNotes = extractChangelogForVersion(whatsNewSource, version, {
      maxLength: GOOGLE_PLAY_MAX_CHARS,
    });

    await publishGooglePlayBundle({
      packageName,
      version,
      aabBuffer,
      releaseNotes,
      track,
      serviceAccount,
    });
    return;
  }

  throw new Error(
    "Usage: mobile-release-notes.mjs (--extract-only <version> | --publish ... | --publish-play ...)"
  );
}

const isDirectRun = process.argv[1] && path.resolve(process.argv[1]) === __filename;
if (isDirectRun) {
  main().catch((err) => {
    console.error(`::error::${err instanceof Error ? err.message : String(err)}`);
    process.exit(1);
  });
}
