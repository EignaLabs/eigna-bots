import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import {
  createAscJwt,
  createGoogleServiceAccountJwt,
  extractChangelogForVersion,
  publishGooglePlayBundle,
  publishTestFlightNotes,
} from "../scripts/testflight-changelog.mjs";

const MOBILE_ROOT = path.resolve(__dirname, "..");
const WHATS_NEW_SOURCE = fs.readFileSync(
  path.join(MOBILE_ROOT, "src/lib/whatsNew.ts"),
  "utf8"
);

function decodeJwtPart(segment: string): Record<string, unknown> {
  return JSON.parse(Buffer.from(segment, "base64url").toString("utf8"));
}

function mockJsonResponse(status: number, body: unknown): Response {
  const payload = body === null ? "" : JSON.stringify(body);
  return {
    ok: status >= 200 && status < 300,
    status,
    text: async () => payload,
  } as unknown as Response;
}

describe("Mobile TestFlight & Google Play changelog script", () => {
  it("extracts exact 0.17.1 and 0.17.0 entries from mobile/src/lib/whatsNew.ts", () => {
    const notes0171 = extractChangelogForVersion(WHATS_NEW_SOURCE, "v0.17.1");
    expect(notes0171).toBe(extractChangelogForVersion(WHATS_NEW_SOURCE, "0.17.1"));
    expect(notes0171).toContain(
      "Eigna Bots v0.17.1 - Windows Native GUI Subsystem & Fullscreen Interactive VM Screen"
    );
    expect(notes0171).toContain("• Configured the Windows desktop release binary");
    expect(notes0171).toContain("• Added a fullscreen expand and exit toggle");
    expect(notes0171.length).toBeLessThanOrEqual(4000);
    expect(notes0171).not.toContain("--");
    expect(notes0171).not.toContain("\u2014");

    const notes0170 = extractChangelogForVersion(WHATS_NEW_SOURCE, "0.17.0");
    expect(notes0170).toContain(
      "Eigna Bots v0.17.0 - Per-Bot & Group Routines + 1-Click Browser OAuth Plugins"
    );
    expect(notes0170).toContain("• Moved Routines directly inside each Bot");
    expect(notes0170).toContain("• Added 1-click browser OAuth connect");
    expect(notes0170.length).toBeLessThanOrEqual(4000);

    // Enforces Google Play 500-character ceiling cleanly.
    const playNotes = extractChangelogForVersion(WHATS_NEW_SOURCE, "0.17.1", {
      maxLength: 500,
    });
    expect(playNotes.length).toBeLessThanOrEqual(500);
    expect(playNotes).toContain("Eigna Bots v0.17.1");
  });

  it("throws a clear error on an unknown release version", () => {
    expect(() => extractChangelogForVersion(WHATS_NEW_SOURCE, "9.9.9")).toThrow(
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
    expect(parts).toHaveLength(3);

    const header = decodeJwtPart(parts[0]);
    const payload = decodeJwtPart(parts[1]);
    expect(header).toEqual({ alg: "ES256", kid: "TESTKEY123", typ: "JWT" });
    expect(payload).toEqual({
      iss: "11111111-2222-3333-4444-555555555555",
      iat: now,
      exp: now + 900,
      aud: "appstoreconnect-v1",
    });

    const sigBuf = Buffer.from(parts[2], "base64url");
    expect(sigBuf.byteLength).toBe(64);

    const verified = crypto.verify(
      "sha256",
      Buffer.from(`${parts[0]}.${parts[1]}`, "utf8"),
      { key: publicKey, dsaEncoding: "ieee-p1363" },
      sigBuf
    );
    expect(verified).toBe(true);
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
    expect(parts).toHaveLength(3);
    expect(decodeJwtPart(parts[0])).toEqual({ alg: "RS256", typ: "JWT" });
    expect(decodeJwtPart(parts[1])).toMatchObject({
      iss: "play-ci@example.iam.gserviceaccount.com",
      iat: now,
      exp: now + 3600,
    });

    const verified = crypto.verify(
      "RSA-SHA256",
      Buffer.from(`${parts[0]}.${parts[1]}`, "utf8"),
      publicKey,
      Buffer.from(parts[2], "base64url")
    );
    expect(verified).toBe(true);
  });

  it("publishes TestFlight notes and attaches external group when present (mocked API)", async () => {
    const { privateKey } = crypto.generateKeyPairSync("ec", {
      namedCurve: "prime256v1",
      privateKeyEncoding: { type: "pkcs8", format: "pem" },
      publicKeyEncoding: { type: "spki", format: "pem" },
    });

    const calls: Array<{ method: string; url: string; body?: string }> = [];
    let buildPollCount = 0;

    const fakeFetch = async (url: string, init: RequestInit = {}) => {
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
              id: "build-21",
              attributes: {
                version: "21",
                processingState: buildPollCount === 1 ? "PROCESSING" : "VALID",
              },
              relationships: {
                preReleaseVersion: { data: { type: "preReleaseVersions", id: "pre-0171" } },
              },
            },
          ],
          included: [
            { id: "pre-0171", type: "preReleaseVersions", attributes: { version: "0.17.1" } },
          ],
        });
      }
      if (url.endsWith("/builds/build-21/betaBuildLocalizations")) {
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

    const whatsNew = extractChangelogForVersion(WHATS_NEW_SOURCE, "0.17.1");
    const result = await publishTestFlightNotes({
      bundleId: "ai.eigna.bots.mobile",
      version: "0.17.1",
      buildNumber: "21",
      whatsNew,
      groupName: "Eigna Bots Testers",
      keyId: "TESTKEY123",
      issuerId: "11111111-2222-3333-4444-555555555555",
      privateKeyPem: privateKey,
      maxPolls: 3,
      pollIntervalMs: 1,
      fetchImpl: fakeFetch as unknown as typeof fetch,
      sleepImpl: async () => {},
      log: () => {},
    });

    expect(result).toEqual({
      appId: "app-123",
      buildId: "build-21",
      processingState: "VALID",
      localizationAction: "updated",
      externalGroupAttached: true,
      externalGroupId: "grp-ext",
      externalGroupName: "Eigna Bots Testers",
    });
    expect(buildPollCount).toBe(2);
    const patchCall = calls.find((c) => c.method === "PATCH");
    expect(patchCall?.body).toContain("Windows Native GUI Subsystem");
  });

  it("creates en-US TestFlight localization and skips missing external group gracefully", async () => {
    const { privateKey } = crypto.generateKeyPairSync("ec", {
      namedCurve: "prime256v1",
      privateKeyEncoding: { type: "pkcs8", format: "pem" },
      publicKeyEncoding: { type: "spki", format: "pem" },
    });

    const logs: string[] = [];
    const fakeFetch = async (url: string, init: RequestInit = {}) => {
      const method = init.method ?? "GET";
      if (url.includes("/v1/apps?")) return mockJsonResponse(200, { data: [{ id: "app-123" }] });
      if (url.includes("/v1/builds?")) {
        return mockJsonResponse(200, {
          data: [{ id: "build-21", attributes: { version: "21", processingState: "VALID" } }],
        });
      }
      if (url.endsWith("/builds/build-21/betaBuildLocalizations")) {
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
      version: "0.17.1",
      buildNumber: "21",
      whatsNew: "Eigna Bots v0.17.1 - Release notes",
      groupName: "Eigna Bots Testers",
      keyId: "TESTKEY123",
      issuerId: "11111111-2222-3333-4444-555555555555",
      privateKeyPem: privateKey,
      maxPolls: 2,
      pollIntervalMs: 1,
      fetchImpl: fakeFetch as unknown as typeof fetch,
      sleepImpl: async () => {},
      log: (msg: string) => logs.push(msg),
    });

    expect(result.localizationAction).toBe("created");
    expect(result.externalGroupAttached).toBe(false);
    expect(logs.some((l) => l.includes("does not exist yet"))).toBe(true);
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

    await expect(
      publishTestFlightNotes({
        bundleId: "ai.eigna.bots.mobile",
        version: "0.17.1",
        buildNumber: "21",
        whatsNew: "Notes",
        keyId: "TESTKEY123",
        issuerId: "11111111-2222-3333-4444-555555555555",
        privateKeyPem: privateKey,
        maxPolls: 1,
        pollIntervalMs: 1,
        fetchImpl: fakeFetch as unknown as typeof fetch,
        sleepImpl: async () => {},
        log: () => {},
      })
    ).rejects.toThrow(/FORBIDDEN_ERROR.*The API key in use does not allow this request/);
  });

  it("uploads Android App Bundle and falls back to draft status on draft-only Play app (mocked API)", async () => {
    const { privateKey } = crypto.generateKeyPairSync("rsa", {
      modulusLength: 2048,
      privateKeyEncoding: { type: "pkcs8", format: "pem" },
      publicKeyEncoding: { type: "spki", format: "pem" },
    });

    let putAttempts = 0;
    const fakeFetch = async (url: string, init: RequestInit = {}) => {
      const method = init.method ?? "GET";
      if (url === "https://oauth2.googleapis.com/token") {
        return mockJsonResponse(200, { access_token: "test-access-token" });
      }
      if (method === "POST" && url.endsWith("/edits")) {
        return mockJsonResponse(200, { id: "edit-42" });
      }
      if (method === "POST" && url.includes("/bundles?uploadType=media")) {
        return mockJsonResponse(200, { versionCode: 21 });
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

    const notes = extractChangelogForVersion(WHATS_NEW_SOURCE, "0.17.1", { maxLength: 500 });
    const res = await publishGooglePlayBundle({
      packageName: "ai.eigna.bots.mobile",
      version: "0.17.1",
      aabBuffer: Buffer.from("PK\x03\x04mock-aab"),
      releaseNotes: notes,
      track: "internal",
      serviceAccount: {
        client_email: "play-ci@example.iam.gserviceaccount.com",
        private_key: privateKey,
      },
      fetchImpl: fakeFetch as unknown as typeof fetch,
      log: () => {},
    });

    expect(res).toEqual({
      editId: "edit-42",
      versionCode: "21",
      track: "internal",
      status: "draft",
      notesLength: notes.length,
    });
    expect(putAttempts).toBe(2);
  });

  it("keeps mobile/ios-export-options.plist configured for Xcode Cloud Signing without hardcoded secrets", () => {
    const plist = fs.readFileSync(
      path.join(MOBILE_ROOT, "ios-export-options.plist"),
      "utf8"
    );
    expect(plist).toContain("<key>destination</key>");
    expect(plist).toContain("<string>upload</string>");
    expect(plist).toContain("<key>method</key>");
    expect(plist).toContain("<string>app-store-connect</string>");
    expect(plist).toContain("<key>signingStyle</key>");
    expect(plist).toContain("<string>automatic</string>");
    expect(plist).toContain("<key>manageAppVersionAndBuildNumber</key>");
    expect(plist).toContain("<false/>");
    expect(plist).toContain("<key>uploadSymbols</key>");
    expect(plist).toContain("<true/>");
    expect(plist).toContain("<string>__APPLE_TEAM_ID__</string>");
  });
});
