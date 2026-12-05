import { describe, expect, it } from "vitest";
import {
  buildBotUri,
  buildLocalVaultUri,
  buildModelUri,
  buildPluginUri,
  buildSharedVmUri,
  EIGNA_PROTOCOL_HEADER,
  EIGNA_PROTOCOL_VERSION,
  EIGNA_URI_HEADER,
  eignaProtocolHeaders,
  EignaUriError,
  formatEignaUri,
  parseEignaUri,
  tryParseEignaUri,
} from "../src/lib/eignaProtocol";

describe("eigna:// URI Scheme v1 parser and canonicalizer", () => {
  it("parses and canonicalizes all seven v1 resource kinds", () => {
    const cases: Array<[string, string]> = [
      ["eigna://base/eigna-base", "eigna://base/eigna-base"],
      ["EIGNA://BASE/Eigna-Base", "eigna://base/eigna-base"],
      [
        "eigna://org/Eigna-Labs/model/Mod_Coding.v1",
        "eigna://org/eigna-labs/model/mod_coding.v1",
      ],
      ["eigna://bot/cw-markets", "eigna://bot/cw-markets"],
      ["eigna://vm/shared", "eigna://vm/shared"],
      ["eigna://handoff/hnd_90210", "eigna://handoff/hnd_90210"],
      ["eigna://vault/mobile", "eigna://vault/mobile"],
      ["eigna://plugin/google-drive", "eigna://plugin/google-drive"],
    ];

    for (const [input, expected] of cases) {
      const parsed = parseEignaUri(input);
      expect(formatEignaUri(parsed)).toBe(expected);
    }
  });

  it("rejects adversarial traversal, encoding, query, fragment, userinfo, and port attacks", () => {
    const adversarial: Array<[string, string]> = [
      ["", "Empty"],
      ["eigna://base/foo bar", "ContainsWhitespaceOrControl"],
      ["eigna://base/foo\nbar", "ContainsWhitespaceOrControl"],
      ["eigna://base/caf\u00e9", "ContainsWhitespaceOrControl"],
      ["eigna://base/a\\b", "ContainsBackslash"],
      ["eigna://base/%2e%2e", "PercentEncodingNotAllowed"],
      ["https://base/eigna-base", "InvalidScheme"],
      ["eigna-base", "InvalidScheme"],
      ["eigna://base/eigna-base#frag", "FragmentNotAllowed"],
      ["eigna://base/eigna-base?token=secret", "QueryNotAllowed"],
      ["eigna://base", "InvalidPathStructure"],
      ["eigna:///eigna-base", "EmptySegment"],
      ["eigna://evil@base/eigna-base", "UserinfoNotAllowed"],
      ["eigna://base:443/eigna-base", "PortNotAllowed"],
      ["eigna://base/..", "PathTraversal"],
      ["eigna://base/.", "PathTraversal"],
      ["eigna://base/a..b", "PathTraversal"],
      ["eigna://base/a//b", "EmptySegment"],
      ["eigna://base/eigna-base/", "EmptySegment"],
      ["eigna://base/-bad", "InvalidSegment"],
      ["eigna://base/bad-", "InvalidSegment"],
      [`eigna://base/${"a".repeat(129)}`, "SegmentTooLong"],
      ["eigna://unknown/abc", "UnknownResourceKind"],
      ["eigna://org/eigna-labs/wrong/mod1", "InvalidPathStructure"],
      ["eigna://bot/one/two", "InvalidPathStructure"],
    ];

    for (const [uri, expectedCode] of adversarial) {
      expect(() => parseEignaUri(uri)).toThrowError(EignaUriError);
      try {
        parseEignaUri(uri);
      } catch (err) {
        expect((err as EignaUriError).code).toBe(expectedCode);
      }
      expect(tryParseEignaUri(uri)).toBeNull();
    }
  });

  it("builds canonical resource URIs and protocol headers", () => {
    expect(buildModelUri("eigna-labs", "eigna-base", "base")).toBe(
      "eigna://base/eigna-base"
    );
    expect(buildModelUri("Eigna Labs", "mod-coding-v1", "company")).toBe(
      "eigna://org/eigna-labs/model/mod-coding-v1"
    );
    expect(buildSharedVmUri()).toBe("eigna://vm/shared");
    expect(buildLocalVaultUri()).toBe("eigna://vault/mobile");
    expect(buildBotUri("cw-general")).toBe("eigna://bot/cw-general");
    expect(buildPluginUri("Google Drive")).toBe("eigna://plugin/google-drive");

    expect(eignaProtocolHeaders("EIGNA://VM/SHARED")).toEqual({
      [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
      [EIGNA_URI_HEADER]: "eigna://vm/shared",
    });
  });
});
