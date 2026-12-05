import { describe, expect, it } from "vitest";
import {
  appendMessageToConversation,
  applyCoworkerPreferences,
  compactReceiptLabel,
  coworkerCloudStatusChip,
  createDefaultCloudQuota,
  createForgedCoworker,
  createInitialAppState,
  decideInlineApproval,
  DRAWER_NAV_ITEMS,
  effectiveBindingForConversation,
  effectiveModelLabelForConversation,
  effectiveModelLabelForCoworker,
  loadCoworkerPreferences,
  loadMorePlugins,
  markConversationUnread,
  pendingApprovalsForConversation,
  profileLabelForState,
  reasoningEffortForCoworker,
  resolvedHarnessKindForConversation,
  saveCoworkerPreferences,
  selectConversation,
  setConversationEngine,
  setConversationModelChoice,
  SETTINGS_TABS,
  setCoworkerReasoningEffort,
  setCoworkerRuntimeMode,
  startNewConversation,
  totalAttentionCount,
} from "../src/lib/appState";
import { MemoryStore } from "../src/lib/storage";
import { readRoutineSentence } from "../src/lib/routines";
import {
  canonicalPluginBrand,
  fallbackMonogram,
} from "../src/lib/pluginBrands";

describe("AppState: unread dots, inline approvals, nav, routines, plugins", () => {
  it("keeps sidebar nav to Bots, Routines, Models, exposes unified Settings tabs, and tracks unread dots + inline approvals", () => {
    const labels = DRAWER_NAV_ITEMS.map((i) => i.label);
    expect(labels).toEqual(["Bots", "Routines", "Models"]);

    const lowerLabels = labels.map((l) => l.toLowerCase());
    expect(lowerLabels).not.toContain("needs you");
    expect(lowerLabels).not.toContain("approvals");
    expect(lowerLabels).not.toContain("new bot");
    expect(lowerLabels).not.toContain("shared vm");
    expect(lowerLabels).not.toContain("plugins");
    expect(lowerLabels).not.toContain("transcribe");
    expect(lowerLabels).not.toContain("imports");
    expect(lowerLabels).not.toContain("coworkers");
    expect(lowerLabels).not.toContain("new coworker");

    expect(SETTINGS_TABS.map((t) => t.label)).toEqual([
      "General",
      "Devices",
      "Plugins",
      "Shared VM",
      "Imports",
    ]);
    expect(
      SETTINGS_TABS.map((t) => t.label.toLowerCase())
    ).not.toContain("transcribe");

    let state = createInitialAppState();
    state = startNewConversation(state, "cw-markets");
    const marketsConvId = state.selectedConversationId;

    state = { ...state, route: "home" };
    state = markConversationUnread(state, marketsConvId);
    expect(
      state.conversations.find((c) => c.id === marketsConvId)?.hasUnread
    ).toBe(true);
    expect(totalAttentionCount(state)).toBe(1);

    state = {
      ...state,
      approvals: [
        {
          id: "apr-1",
          coworkerId: "cw-markets",
          conversationId: marketsConvId,
          title: "Submit hedge draft",
          detail: "Size $2,500",
          status: "pending",
        },
      ],
    };
    expect(pendingApprovalsForConversation(state, marketsConvId)).toHaveLength(1);
    expect(totalAttentionCount(state)).toBe(2);

    // Selecting conversation clears blue unread dot while keeping pending inline approval
    state = selectConversation(state, marketsConvId);
    expect(
      state.conversations.find((c) => c.id === marketsConvId)?.hasUnread
    ).toBe(false);
    expect(pendingApprovalsForConversation(state, marketsConvId)).toHaveLength(1);

    // Approving inline clears pending approval
    state = decideInlineApproval(state, "apr-1", true);
    expect(pendingApprovalsForConversation(state, marketsConvId)).toHaveLength(0);
    expect(state.approvals[0].status).toBe("approved");
  });

  it("marks background assistant replies as unread and formats compact routing receipts", () => {
    let state = createInitialAppState();
    state = { ...state, route: "home" };
    state = appendMessageToConversation(state, "conv-1", {
      id: "m-bg-1",
      role: "assistant",
      content: "Completed summary.",
      timestamp: "Now",
    });
    expect(state.conversations[0].hasUnread).toBe(true);

    expect(compactReceiptLabel("Private · Markets MCP")).toBe("Private · Markets");
    expect(compactReceiptLabel("Eigna-only 0 bytes")).toBeNull();
    expect(compactReceiptLabel("Private · Local")).toBeNull();
    expect(compactReceiptLabel("Redacted 2 tokens")).toBe("Shielded · Redacted");
    expect(compactReceiptLabel("Blocked egress")).toBe("Blocked · Private");
  });

  it("forges new Bots, paginates plugins, resolves all 13 brand icons, and parses routines", () => {
    let state = createInitialAppState();
    const forged = createForgedCoworker(state, {
      name: "Release Lead",
      role: "Engineering",
      instructions: "Check CI and changelogs.",
      outfitId: "b07",
      modelChoice: { kind: "eigna", modelId: "eigna-base" },
    });
    expect(forged.coworker.outfitId).toBe("b07");
    expect(forged.nextState.coworkers.length).toBe(state.coworkers.length + 1);

    state = loadMorePlugins(state);
    expect(state.plugins).toHaveLength(12);

    const brands = [
      "github",
      "slack",
      "linear",
      "notion",
      "jira",
      "hubspot",
      "stripe",
      "google-drive",
      "gmail",
      "figma",
      "discord",
      "postgres",
      "eigna",
    ];
    for (const slug of brands) {
      expect(canonicalPluginBrand(slug)).toBe(slug);
    }
    expect(fallbackMonogram("Custom Webhook")).toBe("CW");

    expect(
      readRoutineSentence("Every weekday at 9am summarize priorities").kind
    ).toBe("ready");
    expect(readRoutineSentence("Tell me when invoices fail").kind).toBe(
      "needs_more"
    );
    expect(readRoutineSentence("Every 5 minutes check status").kind).toBe(
      "refused"
    );
  });

  it("tracks and persists per-Bot model and reasoning effort independently", async () => {
    let state = createInitialAppState();
    expect(reasoningEffortForCoworker(state, "cw-general")).toBe("medium");
    expect(reasoningEffortForCoworker(state, "cw-coding")).toBe("medium");
    expect(effectiveModelLabelForCoworker(state, "cw-general")).toBe("Eigna Base");

    state = setCoworkerReasoningEffort(state, "cw-coding", "high");
    state = setCoworkerReasoningEffort(state, "cw-general", "none");
    state = {
      ...state,
      coworkers: state.coworkers.map((c) =>
        c.id === "cw-coding"
          ? { ...c, modelChoice: { kind: "eigna", modelId: "mod-coding-v1" } }
          : c
      ),
    };

    expect(reasoningEffortForCoworker(state, "cw-coding")).toBe("high");
    expect(reasoningEffortForCoworker(state, "cw-general")).toBe("none");

    const store = new MemoryStore();
    await saveCoworkerPreferences(store, state.coworkers);
    const loaded = await loadCoworkerPreferences(store);
    const restored = applyCoworkerPreferences(createInitialAppState(), loaded);
    expect(reasoningEffortForCoworker(restored, "cw-coding")).toBe("high");
    expect(reasoningEffortForCoworker(restored, "cw-general")).toBe("none");
    expect(
      restored.coworkers.find((c) => c.id === "cw-coding")?.modelChoice
    ).toEqual({ kind: "eigna", modelId: "mod-coding-v1" });
  });

  it("enforces Free Local cloud upgrade gate, Pro Cloud limits, and zero-credit cutoff", () => {
    let state = createInitialAppState();
    expect(coworkerCloudStatusChip(state, "cw-coding").label).toBe("Local");

    // Free Local rejects cloud runtime mode with a clear non-blocking upgrade hint.
    const freeRes = setCoworkerRuntimeMode(state, "cw-coding", "eigna_cloud");
    expect(freeRes.allowed).toBe(false);
    expect(freeRes.error).toContain("Pro Cloud");
    expect(freeRes.nextState.cloudUpgradeNotice).toContain("Pro Cloud");
    expect(
      freeRes.nextState.coworkers.find((c) => c.id === "cw-coding")?.runtimeMode
    ).toBe("local_free");

    // Pro Cloud admits cloud Bots and transitions status chip to Cloud · Sleeping.
    state = {
      ...state,
      cloudQuota: createDefaultCloudQuota("pro_cloud"),
    };
    const proRes = setCoworkerRuntimeMode(state, "cw-coding", "eigna_cloud");
    expect(proRes.allowed).toBe(true);
    expect(proRes.nextState.cloudQuota.savedCloudBots).toBe(1);
    expect(coworkerCloudStatusChip(proRes.nextState, "cw-coding").label).toBe(
      "Cloud · Sleeping"
    );

    // Zero credits hard cutoff blocks cloud activation fail-closed.
    const zeroCreditState = {
      ...proRes.nextState,
      cloudQuota: {
        ...proRes.nextState.cloudQuota,
        creditBalanceCents: 0,
      },
    };
    const zeroRes = setCoworkerRuntimeMode(
      zeroCreditState,
      "cw-general",
      "eigna_cloud"
    );
    expect(zeroRes.allowed).toBe(false);
    expect(zeroRes.error).toContain("$0.00");
  });

  it("never duplicates the user email in the drawer profile pill when display name is missing or matches email", () => {
    const base = createInitialAppState();
    const makeAccount = (name: string | null) => ({
      userId: "usr-1",
      email: "alex@acme.example",
      name,
      role: "owner",
      orgId: "org-1",
      orgSlug: "eigna",
      orgName: "Eigna",
      companyId: null,
      approved: true,
      memberships: [],
    });

    const sameAsEmail = profileLabelForState({
      ...base,
      account: makeAccount("alex@acme.example"),
    });
    expect(sameAsEmail).toEqual({
      title: "alex@acme.example",
      subtitle: null,
      initials: "AL",
    });

    const missingName = profileLabelForState({
      ...base,
      account: makeAccount(null),
    });
    expect(missingName).toEqual({
      title: "alex@acme.example",
      subtitle: null,
      initials: "AL",
    });

    const distinctName = profileLabelForState({
      ...base,
      account: makeAccount("Alex Lane"),
    });
    expect(distinctName).toEqual({
      title: "Alex Lane",
      subtitle: "alex@acme.example",
      initials: "AL",
    });
  });

  it("isolates per-conversation model and harness overrides across sibling conversations under the same Bot", () => {
    let state = createInitialAppState();
    state = {
      ...state,
      harnesses: [
        ...state.harnesses,
        {
          id: "h-agy-local",
          name: "Local Antigravity",
          detail: "Local CLI",
          endpoint: "",
          status: "connected",
          kind: "star",
          discoveredModels: ["gemini-4-neon-medium", "gemini-4-neon-xhigh"],
        },
      ],
    };
    state = startNewConversation(state, "cw-general");
    const conv2Id = state.selectedConversationId;
    const conv1Id = "conv-1";

    expect(effectiveModelLabelForConversation(state, conv1Id)).toBe("Eigna Base");
    expect(effectiveModelLabelForConversation(state, conv2Id)).toBe("Eigna Base");
    expect(resolvedHarnessKindForConversation(state, conv1Id)).toBe("eigna");
    expect(resolvedHarnessKindForConversation(state, conv2Id)).toBe("eigna");

    // Changing ONLY conv-1 to AGY · gemini-4-neon-xhigh must NOT flip conv-2 or General Assistant default.
    state = setConversationEngine(
      state,
      conv1Id,
      "h-agy-local",
      "gemini-4-neon-xhigh"
    );

    expect(effectiveModelLabelForConversation(state, conv1Id)).toBe(
      "gemini-4-neon-xhigh"
    );
    expect(resolvedHarnessKindForConversation(state, conv1Id)).toBe("star");
    expect(effectiveBindingForConversation(state, conv1Id)).toEqual({
      engineAccountId: "h-agy-local",
      modelOverride: "gemini-4-neon-xhigh",
      choice: {
        kind: "harness",
        harnessId: "h-agy-local",
        label: "Local Antigravity",
        modelId: "gemini-4-neon-xhigh",
      },
    });

    // Sibling conversation under General Assistant stays strictly on Eigna Base!
    expect(effectiveModelLabelForConversation(state, conv2Id)).toBe("Eigna Base");
    expect(resolvedHarnessKindForConversation(state, conv2Id)).toBe("eigna");
    expect(effectiveModelLabelForCoworker(state, "cw-general")).toBe("Eigna Base");

    // Switching conv-1 back to Eigna Base overrides cleanly via setConversationModelChoice.
    state = setConversationModelChoice(state, conv1Id, {
      kind: "eigna",
      modelId: "eigna-base",
    });
    expect(effectiveModelLabelForConversation(state, conv1Id)).toBe("Eigna Base");
    expect(resolvedHarnessKindForConversation(state, conv1Id)).toBe("eigna");
  });
});
