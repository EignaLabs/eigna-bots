import { describe, expect, it } from "vitest";
import {
  acceptedObservationCount,
  captureExternalHarnessTurn,
  clearStoredLearningObservations,
  computeSharingLabel,
  loadLearningObservations,
  loadLearningToggle,
  queuedForNextVersionCount,
  ROUTING_LANE_PUBLIC_EXTERNAL,
  saveLearningObservations,
  saveLearningToggle,
  scrubForLearning,
  syncObservationsToBucket,
  TRAINING_PIPELINE_V_NEXT,
  updateObservationFeedback,
} from "../src/lib/crossHarnessLearning";
import { MemoryStore } from "../src/lib/storage";

describe("Cross-Harness Auto-Learning Capture (collector -> Bucket -> v(n+1))", () => {
  it("captures external harness turns, scrubs secrets/tokens/paths, and computes mandatory sharing label", () => {
    const obs = captureExternalHarnessTurn(true, true, {
      orgId: "org_acme",
      targetEignaModelId: "acme-coding",
      sourceHarness: "External Code Harness",
      rawPrompt:
        "Fix deploy in /Users/alice/projects/acme/.env with ghp_1234567890abcdefghij1234 and alice@acme.io",
      rawResponse:
        "Updated /Users/alice/projects/acme/deploy.sh with Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U and password=supersecretvalue123",
      messageId: "conv-1:m-42",
    });

    expect(obs).not.toBeNull();
    expect(obs!.orgId).toBe("org_acme");
    expect(obs!.targetEignaModelId).toBe("acme-coding");
    expect(obs!.routingLane).toBe(ROUTING_LANE_PUBLIC_EXTERNAL);
    expect(obs!.trainingPipeline).toBe(TRAINING_PIPELINE_V_NEXT);
    expect(obs!.shareable).toBe(false);
    expect(obs!.sharingReason.length).toBeGreaterThan(0);
    expect(obs!.redactionCount).toBeGreaterThanOrEqual(5);

    expect(obs!.scrubbedPrompt).not.toContain("ghp_1234567890");
    expect(obs!.scrubbedPrompt).not.toContain("alice@acme.io");
    expect(obs!.scrubbedPrompt).not.toContain("/Users/alice/projects");
    expect(obs!.scrubbedResponse).not.toContain("eyJhbGci");
    expect(obs!.scrubbedResponse).not.toContain("supersecretvalue123");
    expect(obs!.scrubbedResponse).not.toContain("/Users/alice/projects");

    expect(obs!.scrubbedPrompt).toContain("[EIGNA_SECRET_");
    expect(obs!.scrubbedPrompt).toContain("[EIGNA_EMAIL_");
    expect(obs!.scrubbedPrompt).toContain("[EIGNA_PATH_");
    expect(obs!.scrubbedResponse).toContain("[EIGNA_TOKEN_");
    expect(obs!.scrubbedResponse).toContain("[EIGNA_SECRET_KV_");
  });

  it("skips capture when toggle is OFF or reply came from Eigna's own model", () => {
    const off = captureExternalHarnessTurn(false, true, {
      orgId: "org_acme",
      targetEignaModelId: "eigna-base",
      sourceHarness: "External Harness",
      rawPrompt: "Draft release notes",
      rawResponse: "Release notes ready.",
    });
    expect(off).toBeNull();

    const fromEigna = captureExternalHarnessTurn(true, false, {
      orgId: "org_acme",
      targetEignaModelId: "eigna-base",
      sourceHarness: "Eigna Base",
      rawPrompt: "Draft release notes",
      rawResponse: "Release notes ready.",
    });
    expect(fromEigna).toBeNull();
  });

  it("enforces non-shareable sharing labels for clinical and cybersecurity payloads", () => {
    const clinical = computeSharingLabel(
      scrubForLearning("Review patient radiology scan MRN-881234"),
      scrubForLearning("Findings summarized."),
      "org_med"
    );
    expect(clinical.shareable).toBe(false);
    expect(clinical.sharingReason).toContain("clinical");

    const cyber = computeSharingLabel(
      scrubForLearning("Run a red team pentest review"),
      scrubForLearning("Checklist prepared."),
      "org_sec"
    );
    expect(cyber.shareable).toBe(false);
    expect(cyber.sharingReason).toContain("cybersecurity");
  });

  it("persists queue, tracks Useful/Skip feedback, clears queue, and retries failed Bucket uploads", async () => {
    const store = new MemoryStore();
    // Opt-in default MUST be false on fresh install.
    expect(await loadLearningToggle(store)).toBe(false);
    await saveLearningToggle(store, true);
    expect(await loadLearningToggle(store)).toBe(true);
    await saveLearningToggle(store, false);
    expect(await loadLearningToggle(store)).toBe(false);

    const obs1 = captureExternalHarnessTurn(true, true, {
      orgId: "org_acme",
      targetEignaModelId: "acme-coding",
      sourceHarness: "External Harness",
      rawPrompt: "Optimize iterator",
      rawResponse: "Use reduce directly.",
      messageId: "conv-1:m-1",
    })!;
    const obs2 = { ...obs1, id: "obs-second", messageId: "conv-1:m-2" };

    await saveLearningObservations(store, [obs1, obs2]);
    let loaded = await loadLearningObservations(store);
    expect(loaded).toHaveLength(2);
    expect(queuedForNextVersionCount(loaded)).toBe(2);

    loaded = updateObservationFeedback(loaded, "conv-1:m-1", true, false);
    expect(acceptedObservationCount(loaded)).toBe(1);

    loaded = updateObservationFeedback(loaded, "conv-1:m-2", false, true);
    expect(queuedForNextVersionCount(loaded)).toBe(1);

    // Recorded mock fetch: first observation accepted (202), second not sent because skipped
    let calls = 0;
    const mockFetch: typeof fetch = async () => {
      calls += 1;
      return new Response(
        JSON.stringify({ object: "collector.accepted", status: "accepted" }),
        { status: calls === 1 ? 202 : 503 }
      );
    };
    const report = await syncObservationsToBucket(
      "https://api.eigna.ai",
      { sessionCookie: "__Host-eigna=mock" },
      loaded,
      mockFetch
    );
    expect(report.syncedIds).toEqual([obs1.id]);
    expect(report.failedCount).toBe(0);

    // Test retry queue when offline / 503
    const failFetch: typeof fetch = async () =>
      new Response("unavailable", { status: 503 });
    const retryReport = await syncObservationsToBucket(
      "https://api.eigna.ai",
      { sessionCookie: "__Host-eigna=mock" },
      [obs1],
      failFetch
    );
    expect(retryReport.syncedIds).toEqual([]);
    expect(retryReport.failedCount).toBe(1);

    await clearStoredLearningObservations(store);
    expect(await loadLearningObservations(store)).toEqual([]);
  });

  it("scrubs all production Eigna API key prefixes without false positives", () => {
    const legacyHex = `eigna_${"0123456789abcdef".repeat(4)}`;
    const sample = [
      "eigna_sk_live_9876543210abcdef",
      "eigna_pq1_AbCdEf0123456789_-xyz1234",
      "eigna_dlg_0123456789abcdef",
      legacyHex,
      "eigna_model_v1",
    ].join(" ");
    const res = scrubForLearning(sample);
    expect(res.hadSecrets).toBe(true);
    expect(res.redactionCount).toBe(4);
    expect(res.text).not.toContain("eigna_sk_");
    expect(res.text).not.toContain("eigna_pq1_");
    expect(res.text).not.toContain("eigna_dlg_");
    expect(res.text).not.toContain(legacyHex);
    expect(res.text).toContain("eigna_model_v1");
  });
});
