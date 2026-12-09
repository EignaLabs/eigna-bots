import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import {
  createAscJwt,
  createGoogleServiceAccountJwt,
  extractChangelogForVersion,
  publishGooglePlayBundle,
  publishTestFlightNotes,
} from "./mobile-release-notes.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "..");
const WHATS_NEW_SOURCE = fs.readFileSync(
  path.join(REPO_ROOT, "desktop-gpui/src/whats_new.rs"),
  "utf8"
);

function decodeJwtPart(segment) {
  return JSON.parse(Buffer.from(segment, "base64url").toString("utf8"));
}

function mockJsonResponse(status, body) {
  const payload = body === null ? "" : JSON.stringify(body);
  return {
    ok: status >= 200 && status < 300,
    status,
    text: async () => payload,
  };
}

describe("Mobile TestFlight & Google Play release notes script", () => {
  it("extracts exact 0.20.1, 0.20.0, 0.19.0, 0.18.1, 0.18.0, and 0.17.1 entries from desktop-gpui/src/whats_new.rs", () => {
    const notes0201 = extractChangelogForVersion(WHATS_NEW_SOURCE, "v0.20.1");
    assert.equal(notes0201, extractChangelogForVersion(WHATS_NEW_SOURCE, "0.20.1"));
    assert.match(
      notes0201,
      /Eigna Bots v0\.20\.1 - Sub-Bots Hierarchy, Shared Parent VM, Auto-Dispatch, Clean Chat & Edel Logo/
    );
    assert.ok(notes0201.includes("• Changed autonomous spawned agents into Sub-Bots"));
    assert.ok(notes0201.includes("• Enforced the strict VM topology across Desktop, iOS, and Android"));
    assert.ok(notes0201.includes("• Auto-dispatched every spawned Sub-Bot immediately in parallel"));
    assert.ok(notes0201.includes("• Extracted raw <think> blocks into the collapsible Thinking drawer"));
    assert.ok(notes0201.includes("• Replaced the Edel Markets plugin tile with the official Edel brand logo."));
    assert.ok(notes0201.length <= 4000);
    assert.ok(!notes0201.includes("--"));
    assert.ok(!notes0201.includes("\u2014"));

    const notes0200 = extractChangelogForVersion(WHATS_NEW_SOURCE, "v0.20.0");
    assert.equal(notes0200, extractChangelogForVersion(WHATS_NEW_SOURCE, "0.20.0"));
    assert.match(
      notes0200,
      /Eigna Bots v0\.20\.0 - Native Figma & Blender Plugins, Language-First Onboarding, Calm Sidebar & i18n/
    );
    assert.ok(notes0200.includes("• Added the native Figma plugin"));
    assert.ok(notes0200.includes("• Added a 5-step Language-First Onboarding walkthrough"));
    assert.ok(notes0200.includes("• Collapsed the Desktop Bots sidebar by default"));
    assert.ok(notes0200.includes("• Added 1-JSON-per-language i18n packs"));
    assert.ok(notes0200.length <= 4000);
    assert.ok(!notes0200.includes("--"));
    assert.ok(!notes0200.includes("\u2014"));

    const notes0190 = extractChangelogForVersion(WHATS_NEW_SOURCE, "v0.19.0");
    assert.equal(notes0190, extractChangelogForVersion(WHATS_NEW_SOURCE, "0.19.0"));
    assert.match(
      notes0190,
      /Eigna Bots v0\.19\.0 - Instant Cloud microVM Clicks, Right-Click Support & Native QR Channel Pairing/
    );
    assert.ok(notes0190.includes("• Added native QR Channel Pairing"));
    assert.ok(notes0190.includes("• Unified Edel Markets (Finance & Trading)"));
    assert.ok(!notes0190.toLowerCase().includes("testnet"));
    assert.ok(!notes0190.toLowerCase().includes("whatsapp web"));
    assert.ok(notes0190.length <= 4000);
    assert.ok(!notes0190.includes("--"));
    assert.ok(!notes0190.includes("\u2014"));

    const notes0181 = extractChangelogForVersion(WHATS_NEW_SOURCE, "v0.18.1");
    assert.equal(notes0181, extractChangelogForVersion(WHATS_NEW_SOURCE, "0.18.1"));
    assert.match(
      notes0181,
      /Eigna Bots v0\.18\.1 - Native Ubuntu \.deb Packages, Eigna Local Node Auto-Detection & Windows Signing Readiness/
    );
    assert.ok(notes0181.includes("• Added first-class Eigna Local Node"));
    assert.ok(notes0181.includes("• Added native Ubuntu .deb desktop packages"));
    assert.ok(notes0181.length <= 4000);
    assert.ok(!notes0181.includes("--"));
    assert.ok(!notes0181.includes("\u2014"));

    const notes0180 = extractChangelogForVersion(WHATS_NEW_SOURCE, "v0.18.0");
    assert.equal(notes0180, extractChangelogForVersion(WHATS_NEW_SOURCE, "0.18.0"));
    assert.match(
      notes0180,
      /Eigna Bots v0\.18\.0 - Google Workspace Multi-Account Plugins, 24\/7 Cloud Routines, Messaging Suite & Native Mobile/
    );
    assert.ok(notes0180.includes("• Added multi-account Gmail support"));
    assert.ok(notes0180.includes("• Added 24/7 Cloud Routine sync"));
    assert.ok(notes0180.includes("• Added on-demand 1Password op://vault/item/field secret resolution"));
    assert.ok(notes0180.length <= 4000);
    assert.ok(!notes0180.includes("--"));
    assert.ok(!notes0180.includes("\u2014"));

    const notes0171 = extractChangelogForVersion(WHATS_NEW_SOURCE, "0.17.1");
    assert.ok(
      notes0171.includes("Eigna Bots v0.17.1 - Windows Native GUI Subsystem & Fullscreen Interactive VM Screen")
    );
    assert.ok(notes0171.includes("• Configured the Windows desktop release binary"));
    assert.ok(notes0171.length <= 4000);

    const playNotes = extractChangelogForVersion(WHATS_NEW_SOURCE, "0.18.0", {
      maxLength: 500,
    });
    assert.ok(playNotes.length <= 500);
    assert.ok(playNotes.includes("Eigna Bots v0.18.0"));
  });

  it("throws a clear error on an unknown release version", () => {
    assert.throws(
      () => extractChangelogForVersion(WHATS_NEW_SOURCE, "9.9.9"),
      /No RELEASE_CHANGELOG entry found for version "9\.9\.9"/
    );
  });

  it("signs a valid verifiable ES256 App Store Connect JWT using IEEE-P1363 raw r||s", () => {
    const { privateKey, publicKey } = crypto.generateKeyPairSync("ec", {
      namedCurve: "prime256v1",
      privateKeyEncoding: { type: "pkcs8", format: "pem" },
      publicKeyEncoding: { type: "spki", format: "pem" },
    });

    const now = 1_765_200_000;
    const token = createAscJwt({
      keyId: "TESTKEY123",
      issuerId: "11111111-2222-3333-4444-555555555555",
      privateKeyPem: privateKey,
      nowSeconds: now,
    });

    const parts = token.split(".");
    assert.equal(parts.length, 3);
    assert.deepEqual(decodeJwtPart(parts[0]), { alg: "ES256", kid: "TESTKEY123", typ: "JWT" });
    assert.deepEqual(decodeJwtPart(parts[1]), {
      iss: "11111111-2222-3333-4444-555555555555",
      iat: now,
      exp: now + 900,
      aud: "appstoreconnect-v1",
    });

    const sigBuf = Buffer.from(parts[2], "base64url");
    assert.equal(sigBuf.byteLength, 64);

    const verified = crypto.verify(
      "sha256",
      Buffer.from(`${parts[0]}.${parts[1]}`, "utf8"),
      { key: publicKey, dsaEncoding: "ieee-p1363" },
      sigBuf
    );
    assert.equal(verified, true);
  });

  it("signs a valid verifiable RS256 Google Service Account JWT", () => {
    const { privateKey, publicKey } = crypto.generateKeyPairSync("rsa", {
      modulusLength: 2048,
      privateKeyEncoding: { type: "pkcs8", format: "pem" },
      publicKeyEncoding: { type: "spki", format: "pem" },
    });

    const now = 1_765_200_000;
    const token = createGoogleServiceAccountJwt({
      clientEmail: "play-ci@example.iam.gserviceaccount.com",
      privateKeyPem: privateKey,
      nowSeconds: now,
    });
    const parts = token.split(".");
    assert.equal(parts.length, 3);
    assert.deepEqual(decodeJwtPart(parts[0]), { alg: "RS256", typ: "JWT" });
    const payload = decodeJwtPart(parts[1]);
    assert.equal(payload.iss, "play-ci@example.iam.gserviceaccount.com");
    assert.equal(payload.iat, now);
    assert.equal(payload.exp, now + 3600);

    const verified = crypto.verify(
      "RSA-SHA256",
      Buffer.from(`${parts[0]}.${parts[1]}`, "utf8"),
      publicKey,
      Buffer.from(parts[2], "base64url")
    );
    assert.equal(verified, true);
  });

  it("publishes TestFlight notes and attaches external group when present (mocked API)", async () => {
    const { privateKey } = crypto.generateKeyPairSync("ec", {
      namedCurve: "prime256v1",
      privateKeyEncoding: { type: "pkcs8", format: "pem" },
      publicKeyEncoding: { type: "spki", format: "pem" },
    });

    const calls = [];
    let buildPollCount = 0;

    const fakeFetch = async (url, init = {}) => {
      const method = init.method ?? "GET";
      calls.push({ method, url, body: typeof init.body === "string" ? init.body : undefined });

      if (url.includes("/v1/apps?")) {
        return mockJsonResponse(200, { data: [{ id: "app-123" }] });
      }
      if (url.includes("/v1/builds?")) {
        buildPollCount += 1;
        return mockJsonResponse(200, {
          data: [
            {
              id: "build-22",
              attributes: {
                version: "22",
                processingState: buildPollCount === 1 ? "PROCESSING" : "VALID",
              },
              relationships: {
                preReleaseVersion: { data: { type: "preReleaseVersions", id: "pre-0180" } },
              },
            },
          ],
          included: [
            { id: "pre-0180", type: "preReleaseVersions", attributes: { version: "0.18.0" } },
          ],
        });
      }
      if (url.endsWith("/builds/build-22/betaBuildLocalizations")) {
        return mockJsonResponse(200, {
          data: [{ id: "loc-en", attributes: { locale: "en-US", whatsNew: "old" } }],
        });
      }
      if (method === "PATCH" && url.endsWith("/betaBuildLocalizations/loc-en")) {
        return mockJsonResponse(200, { data: { id: "loc-en" } });
      }
      if (url.includes("/v1/betaGroups?")) {
        return mockJsonResponse(200, {
          data: [{ id: "grp-ext", attributes: { name: "Eigna Bots Testers" } }],
        });
      }
      if (method === "POST" && url.endsWith("/betaGroups/grp-ext/relationships/builds")) {
        return mockJsonResponse(204, null);
      }
      throw new Error(`Unexpected mocked fetch: ${method} ${url}`);
    };

    const whatsNew = extractChangelogForVersion(WHATS_NEW_SOURCE, "0.18.0");
    const result = await publishTestFlightNotes({
      bundleId: "ai.eigna.bots.mobile",
      version: "0.18.0",
      buildNumber: "22",
      whatsNew,
      groupName: "Eigna Bots Testers",
      keyId: "TESTKEY123",
      issuerId: "11111111-2222-3333-4444-555555555555",
      privateKeyPem: privateKey,
      maxPolls: 3,
      pollIntervalMs: 1,
      fetchImpl: fakeFetch,
      sleepImpl: async () => {},
      log: () => {},
    });

    assert.deepEqual(result, {
      appId: "app-123",
      buildId: "build-22",
      processingState: "VALID",
      localizationAction: "updated",
      externalGroupAttached: true,
      externalGroupId: "grp-ext",
      externalGroupName: "Eigna Bots Testers",
    });
    assert.equal(buildPollCount, 2);
    const patchCall = calls.find((c) => c.method === "PATCH");
    assert.ok(patchCall?.body?.includes("Google Workspace Multi-Account Plugins"));
  });

  it("creates en-US TestFlight localization and skips missing external group gracefully", async () => {
    const { privateKey } = crypto.generateKeyPairSync("ec", {
      namedCurve: "prime256v1",
      privateKeyEncoding: { type: "pkcs8", format: "pem" },
      publicKeyEncoding: { type: "spki", format: "pem" },
    });

    const logs = [];
    const fakeFetch = async (url, init = {}) => {
      const method = init.method ?? "GET";
      if (url.includes("/v1/apps?")) return mockJsonResponse(200, { data: [{ id: "app-123" }] });
      if (url.includes("/v1/builds?")) {
        return mockJsonResponse(200, {
          data: [{ id: "build-22", attributes: { version: "22", processingState: "VALID" } }],
        });
      }
      if (url.endsWith("/builds/build-22/betaBuildLocalizations")) {
        return mockJsonResponse(200, { data: [] });
      }
      if (method === "POST" && url.endsWith("/betaBuildLocalizations")) {
        return mockJsonResponse(201, { data: { id: "loc-new" } });
      }
      if (url.includes("/v1/betaGroups?")) {
        return mockJsonResponse(200, { data: [] });
      }
      throw new Error(`Unexpected mocked fetch: ${method} ${url}`);
    };

    const result = await publishTestFlightNotes({
      bundleId: "ai.eigna.bots.mobile",
      version: "0.18.0",
      buildNumber: "22",
      whatsNew: "Eigna Bots v0.18.0 - Release notes",
      groupName: "Eigna Bots Testers",
      keyId: "TESTKEY123",
      issuerId: "11111111-2222-3333-4444-555555555555",
      privateKeyPem: privateKey,
      maxPolls: 2,
      pollIntervalMs: 1,
      fetchImpl: fakeFetch,
      sleepImpl: async () => {},
      log: (msg) => logs.push(msg),
    });

    assert.equal(result.localizationAction, "created");
    assert.equal(result.externalGroupAttached, false);
    assert.ok(logs.some((l) => l.includes("does not exist yet")));
  });

  it("surfaces verbatim App Store Connect permission errors without hiding details", async () => {
    const { privateKey } = crypto.generateKeyPairSync("ec", {
      namedCurve: "prime256v1",
      privateKeyEncoding: { type: "pkcs8", format: "pem" },
      publicKeyEncoding: { type: "spki", format: "pem" },
    });

    const fakeFetch = async () =>
      mockJsonResponse(403, {
        errors: [
          {
            status: "403",
            code: "FORBIDDEN_ERROR",
            title: "This request is forbidden for security reasons",
            detail: "The API key in use does not allow this request",
          },
        ],
      });

    await assert.rejects(
      () =>
        publishTestFlightNotes({
          bundleId: "ai.eigna.bots.mobile",
          version: "0.18.0",
          buildNumber: "22",
          whatsNew: "Notes",
          keyId: "TESTKEY123",
          issuerId: "11111111-2222-3333-4444-555555555555",
          privateKeyPem: privateKey,
          maxPolls: 1,
          pollIntervalMs: 1,
          fetchImpl: fakeFetch,
          sleepImpl: async () => {},
          log: () => {},
        }),
      /FORBIDDEN_ERROR.*The API key in use does not allow this request/
    );
  });

  it("uploads Android App Bundle and falls back to draft status on draft-only Play app (mocked API)", async () => {
    const { privateKey } = crypto.generateKeyPairSync("rsa", {
      modulusLength: 2048,
      privateKeyEncoding: { type: "pkcs8", format: "pem" },
      publicKeyEncoding: { type: "spki", format: "pem" },
    });

    let putAttempts = 0;
    const fakeFetch = async (url, init = {}) => {
      const method = init.method ?? "GET";
      if (url === "https://oauth2.googleapis.com/token") {
        return mockJsonResponse(200, { access_token: "test-access-token" });
      }
      if (method === "POST" && url.endsWith("/edits")) {
        return mockJsonResponse(200, { id: "edit-42" });
      }
      if (method === "POST" && url.includes("/bundles?uploadType=media")) {
        return mockJsonResponse(200, { versionCode: 22 });
      }
      if (method === "PUT" && url.includes("/tracks/internal")) {
        putAttempts += 1;
        if (putAttempts === 1) {
          return mockJsonResponse(400, {
            error: { code: 400, message: "Only releases with status draft may be created on draft app." },
          });
        }
        return mockJsonResponse(200, { track: "internal" });
      }
      if (method === "POST" && url.endsWith(":commit")) {
        return mockJsonResponse(200, { id: "edit-42" });
      }
      throw new Error(`Unexpected mocked Play fetch: ${method} ${url}`);
    };

    const notes = extractChangelogForVersion(WHATS_NEW_SOURCE, "0.18.0", { maxLength: 500 });
    const res = await publishGooglePlayBundle({
      packageName: "ai.eigna.bots.mobile",
      version: "0.18.0",
      aabBuffer: Buffer.from("PK\x03\x04mock-aab"),
      releaseNotes: notes,
      track: "internal",
      serviceAccount: {
        client_email: "play-ci@example.iam.gserviceaccount.com",
        private_key: privateKey,
      },
      fetchImpl: fakeFetch,
      log: () => {},
    });

    assert.deepEqual(res, {
      editId: "edit-42",
      versionCode: "22",
      track: "internal",
      status: "draft",
      notesLength: notes.length,
    });
    assert.equal(putAttempts, 2);
  });

  it("keeps mobile-ios/ios-export-options.plist configured for Xcode Cloud Signing without hardcoded secrets", () => {
    const plist = fs.readFileSync(
      path.join(REPO_ROOT, "mobile-ios/ios-export-options.plist"),
      "utf8"
    );
    assert.ok(plist.includes("<key>destination</key>"));
    assert.ok(plist.includes("<string>upload</string>"));
    assert.ok(plist.includes("<key>method</key>"));
    assert.ok(plist.includes("<string>app-store-connect</string>"));
    assert.ok(plist.includes("<key>signingStyle</key>"));
    assert.ok(plist.includes("<string>automatic</string>"));
    assert.ok(plist.includes("<key>manageAppVersionAndBuildNumber</key>"));
    assert.ok(plist.includes("<false/>"));
    assert.ok(plist.includes("<key>uploadSymbols</key>"));
    assert.ok(plist.includes("<true/>"));
    assert.ok(plist.includes("<string>__APPLE_TEAM_ID__</string>"));
  });
});
