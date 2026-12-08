import { describe, expect, it } from "vitest";
import {
  appendMessageToConversation,
  applyCoworkerPreferences,
  applySyncedCloudPlan,
  applySyncedEignaModels,
  assetSkeletonKindFor,
  botsUsingModel,
  buildReplyQuote,
  clearMediaGenState,
  clearOrgBrandTheme,
  cloudPlanMeta,
  cloudSubscribeUrl,
  compactReceiptLabel,
  coworkerCloudStatusChip,
  createBotFromSpawnProposal,
  createBotGroup,
  createDefaultCloudQuota,
  createForgedCoworker,
  createInitialAppState,
  decideInlineApproval,
  deleteBotGroup,
  deleteCoworker,
  DRAWER_NAV_ITEMS,
  EIGNA_CLOUD_BILLING_URL,
  effectiveBindingForConversation,
  effectiveModelLabelForConversation,
  effectiveModelLabelForCoworker,
  ensureOrchestratorBot,
  formatPromptWithReply,
  generatedMediaBadgeLabel,
  inlineVideoDimensions,
  isOrchestratorBot,
  isTestVmEnabled,
  isWorkspaceUnlocked,
  loadApplyOrgBrandTheme,
  loadCoworkerPreferences,
  loadHideOrchestratorBot,
  loadLastSeenFeatureModalVersion,
  loadMorePlugins,
  loadUiFontPreference,
  loadUserVaultSecrets,
  markSessionExpired,
  markConversationUnread,
  MAX_DELETED_BOT_TOMBSTONES,
  MAX_REPLY_PREVIEW_CHARS,
  mediaSkeletonDimensions,
  openBotGroup,
  openBotWorkspace,
  ORCHESTRATOR_BOT_ID,
  ORCHESTRATOR_BOT_NAME,
  parseProgressPercent,
  pendingApprovalsForConversation,
  profileLabelForState,
  reasoningEffortForCoworker,
  recordSpawnProposal,
  resolvedHarnessKindForConversation,
  resolveGroupTurnTarget,
  updateCoworker,
  saveApplyOrgBrandTheme,
  saveCoworkerPreferences,
  saveHideOrchestratorBot,
  saveLastSeenFeatureModalVersion,
  saveUiFontPreference,
  saveUserVaultSecrets,
  selectConversation,
  setConversationEngine,
  syncCloudPlanFromSession,
  setConversationModelChoice,
  setHideOrchestratorBot,
  SETTINGS_TABS,
  setCoworkerReasoningEffort,
  setCoworkerRuntimeMode,
  skeletonStatusLabel,
  startNewConversation,
  toggleBotPin,
  toggleGroupPin,
  totalAttentionCount,
  visibleSidebarBots,
} from "../src/lib/appState";
import { buildSpawnProposal } from "../src/lib/botSpawner";
import { parseCloudPlanFromSession } from "../src/lib/gatewayApi";
import { MemoryStore } from "../src/lib/storage";
import { readRoutineSentence } from "../src/lib/routines";
import {
  canonicalPluginBrand,
  fallbackMonogram,
} from "../src/lib/pluginBrands";
import {
  DEFAULT_UI_FONT,
  fontSetForFamily,
  isUiFontFamily,
  UI_FONT_OPTIONS,
  uiFontOptionFor,
} from "../src/theme/tokens";

describe("AppState: unread dots, inline approvals, nav, routines, plugins", () => {
  it("keeps sidebar nav to Models (with Routines inside Bots & Groups), exposes unified Settings tabs, and tracks unread dots + inline approvals", () => {
    const labels = DRAWER_NAV_ITEMS.map((i) => i.label);
    expect(labels).toEqual(["Models"]);
    expect(labels).not.toContain("Routines");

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
      "Vault",
      "Theming",
      "Voices",
      "Shared VM",
      "Imports",
    ]);
    expect(
      SETTINGS_TABS.map((t) => t.label.toLowerCase())
    ).not.toContain("transcribe");

    let state = createInitialAppState();
    state = startNewConversation(state, "cw-research");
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
          coworkerId: "cw-research",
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
    expect(state.plugins).toHaveLength(5);
    expect(state.plugins.every((p) => !p.connected && !p.enabled)).toBe(true);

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
    const forged = createForgedCoworker(state, {
      name: "Specialist Bot",
      role: "Engineering",
      instructions: "Help with engineering tasks.",
      outfitId: "b02",
      modelChoice: { kind: "eigna", modelId: "eigna-base" },
    });
    state = forged.nextState;
    const specialistId = forged.coworker.id;

    expect(reasoningEffortForCoworker(state, "cw-general")).toBe("medium");
    expect(reasoningEffortForCoworker(state, specialistId)).toBe("medium");
    expect(effectiveModelLabelForCoworker(state, "cw-general")).toBe("Eigna Base");

    state = setCoworkerReasoningEffort(state, specialistId, "high");
    // Legacy "none" clamps immediately to "low" (no Off stop on any harness).
    state = setCoworkerReasoningEffort(state, "cw-general", "none");
    state = {
      ...state,
      coworkers: state.coworkers.map((c) =>
        c.id === specialistId
          ? { ...c, modelChoice: { kind: "eigna", modelId: "mod-coding-v1" } }
          : c
      ),
    };

    expect(reasoningEffortForCoworker(state, specialistId)).toBe("high");
    expect(reasoningEffortForCoworker(state, "cw-general")).toBe("low");

    const store = new MemoryStore();
    await saveCoworkerPreferences(store, state.coworkers);
    const loaded = await loadCoworkerPreferences(store);
    const baseWithSpecialist = createForgedCoworker(createInitialAppState(), {
      name: "Specialist Bot",
      role: "Engineering",
      instructions: "Help with engineering tasks.",
      outfitId: "b02",
      modelChoice: { kind: "eigna", modelId: "eigna-base" },
    }).nextState;
    // Align custom Bot ID to match persisted map key.
    const alignedBase = {
      ...baseWithSpecialist,
      coworkers: baseWithSpecialist.coworkers.map((c) =>
        c.isOrchestrator ? c : { ...c, id: specialistId }
      ),
    };
    const restored = applyCoworkerPreferences(alignedBase, loaded);
    expect(reasoningEffortForCoworker(restored, specialistId)).toBe("high");
    expect(reasoningEffortForCoworker(restored, "cw-general")).toBe("low");
    expect(
      restored.coworkers.find((c) => c.id === specialistId)?.modelChoice
    ).toEqual({ kind: "eigna", modelId: "mod-coding-v1" });
  });

  it("enforces Free Local cloud upgrade gate, Pro Cloud limits, and zero-credit cutoff", () => {
    let state = createInitialAppState();
    const forged = createForgedCoworker(state, {
      name: "Cloud Worker",
      role: "Automation",
      instructions: "Run background tasks.",
      outfitId: "b02",
      modelChoice: { kind: "eigna", modelId: "eigna-base" },
    });
    state = forged.nextState;
    const workerId = forged.coworker.id;
    expect(coworkerCloudStatusChip(state, workerId).label).toBe("Local");

    // Free Local rejects cloud runtime mode with a clear non-blocking upgrade hint.
    const freeRes = setCoworkerRuntimeMode(state, workerId, "eigna_cloud");
    expect(freeRes.allowed).toBe(false);
    expect(freeRes.error).toContain("Pro Cloud");
    expect(freeRes.nextState.cloudUpgradeNotice).toContain("Pro Cloud");
    expect(
      freeRes.nextState.coworkers.find((c) => c.id === workerId)?.runtimeMode
    ).toBe("local_free");

    // Pro Cloud admits cloud Bots and transitions status chip to Cloud · Sleeping.
    state = {
      ...state,
      cloudQuota: createDefaultCloudQuota("pro_cloud"),
    };
    const proRes = setCoworkerRuntimeMode(state, workerId, "eigna_cloud");
    expect(proRes.allowed).toBe(true);
    expect(proRes.nextState.cloudQuota.savedCloudBots).toBe(1);
    expect(coworkerCloudStatusChip(proRes.nextState, workerId).label).toBe(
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
      account: makeAccount("Omar Garcia"),
    });
    expect(distinctName).toEqual({
      title: "Omar Garcia",
      subtitle: "alex@acme.example",
      initials: "OG",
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

  it("defaults UI font to system, persists all six font options, and falls back safely on invalid values", async () => {
    const initial = createInitialAppState();
    expect(initial.uiFont).toBe("system");
    expect(DEFAULT_UI_FONT).toBe("system");
    expect(UI_FONT_OPTIONS.map((o) => o.id)).toEqual([
      "system",
      "inter",
      "geist",
      "ibm-plex-sans",
      "onest",
      "mono",
    ]);

    const store = new MemoryStore();
    expect(await loadUiFontPreference(store)).toBe("system");

    for (const option of UI_FONT_OPTIONS) {
      expect(isUiFontFamily(option.id)).toBe(true);
      expect(uiFontOptionFor(option.id).label).toBe(option.label);
      await saveUiFontPreference(store, option.id);
      expect(await loadUiFontPreference(store)).toBe(option.id);
    }

    expect(isUiFontFamily("comic-sans")).toBe(false);
    await store.setItem("ui_font_pref_v1", "unknown-legacy-font");
    expect(await loadUiFontPreference(store)).toBe("system");

    expect(fontSetForFamily("system")).toEqual({});
    expect(fontSetForFamily("inter")).toEqual({
      regular: "Inter-Regular",
      medium: "Inter-Medium",
      semibold: "Inter-SemiBold",
      bold: "Inter-Bold",
    });
    expect(fontSetForFamily("geist").semibold).toBe("Geist-SemiBold");
    expect(fontSetForFamily("ibm-plex-sans").bold).toBe("IBMPlexSans-Bold");
    expect(fontSetForFamily("onest").regular).toBe("Onest-Regular");
    expect(fontSetForFamily("mono", "ios").regular).toBe("Menlo");
    expect(fontSetForFamily("mono", "android").regular).toBe("monospace");
  });

  it("ships 1 default Orchestrator Bot with opt-in learning false, enforces orchestrator-only spawning, and validates Bot Groups", () => {
    let state = createInitialAppState();
    expect(state.learnFromExternalHarnesses).toBe(false);
    expect(state.eignaOnlyMode).toBe(false);
    expect(state.coworkers).toHaveLength(1);
    expect(state.coworkers[0].id).toBe(ORCHESTRATOR_BOT_ID);
    expect(state.coworkers[0].name).toBe(ORCHESTRATOR_BOT_NAME);
    expect(state.coworkers[0].pinned).toBe(true);
    expect(isOrchestratorBot(state, "cw-general")).toBe(true);

    // Orchestrator Bot spawns a specialist Bot (isOrchestrator = false, pinned = true).
    const proposal = buildSpawnProposal(
      "conv-1",
      "Create a Rust billing bot",
      state.models,
      "sp-mob-1"
    )!;
    state = recordSpawnProposal(state, proposal);
    const allowed = createBotFromSpawnProposal(state, "sp-mob-1", "cw-general");
    expect(allowed.coworker).not.toBeNull();
    expect(allowed.coworker?.isOrchestrator).toBe(false);
    expect(allowed.coworker?.pinned).toBe(true);
    const specialistA = allowed.coworker!.id;
    state = allowed.nextState;
    expect(isOrchestratorBot(state, specialistA)).toBe(false);

    // Pin toggle on Bot works cleanly.
    state = toggleBotPin(state, specialistA);
    expect(state.coworkers.find((c) => c.id === specialistA)?.pinned).toBe(false);

    // Non-orchestrator Bot cannot create a Bot from a spawn proposal.
    const proposal2 = buildSpawnProposal(
      "conv-1",
      "Create a Research Scout bot",
      state.models,
      "sp-mob-2"
    )!;
    state = recordSpawnProposal(state, proposal2);
    const refused = createBotFromSpawnProposal(state, "sp-mob-2", specialistA);
    expect(refused.coworker).toBeNull();
    expect(refused.refusal).toContain("Orchestrator");
    expect(refused.nextState.coworkers).toHaveLength(2);

    // Create a second specialist Bot so Bot Groups can be validated across specialists.
    const forgedB = createForgedCoworker(state, {
      name: "Research Scout",
      role: "Research",
      instructions: "Compare benchmarks and options.",
      outfitId: "b06",
      modelChoice: { kind: "eigna", modelId: "eigna-base" },
    });
    const specialistB = forgedB.coworker.id;
    state = forgedB.nextState;

    // Bot Groups reject empty names, <2 Bots, and nonexistent Bot IDs.
    expect(createBotGroup(state, "  ", [specialistA, specialistB]).error).not.toBeNull();
    expect(createBotGroup(state, "Solo", [specialistA]).error).not.toBeNull();
    expect(
      createBotGroup(state, "Ghost", [specialistA, "cw-missing"]).error
    ).not.toBeNull();

    // Valid group creation deduplicates IDs, opens chat, toggles pin, and deletes cleanly.
    const created = createBotGroup(state, "Launch Crew", [
      specialistA,
      specialistB,
      specialistA,
    ]);
    expect(created.error).toBeNull();
    expect(created.group?.memberBotIds).toEqual([specialistA, specialistB]);
    expect(created.group?.pinned).toBe(true);
    state = openBotGroup(created.nextState, created.group!.id);
    expect(state.activeGroupId).toBe(created.group!.id);
    expect(
      resolveGroupTurnTarget(state, created.group!.id, "@Research Scout verify benchmarks")
    ).toBe(specialistB);
    expect(
      resolveGroupTurnTarget(state, created.group!.id, "Ship the patch")
    ).toBe(specialistA);

    // openBotWorkspace switches back to a single Bot and reuses existing conversation without duplicates.
    state = openBotWorkspace(state, "cw-general");
    expect(state.activeGroupId).toBeNull();
    expect(state.selectedCoworkerId).toBe("cw-general");
    const convCountBefore = state.conversations.length;
    state = openBotWorkspace(state, "cw-general");
    expect(state.conversations).toHaveLength(convCountBefore);

    state = toggleGroupPin(state, created.group!.id);
    expect(state.groups[0].pinned).toBe(false);
    state = deleteBotGroup(state, created.group!.id);
    expect(state.groups).toHaveLength(0);
    expect(state.activeGroupId).toBeNull();
  });

  it("builds Stripe cloud subscription URLs and unlocks Cloud VMs on synced plan", () => {
    expect(EIGNA_CLOUD_BILLING_URL).toBe("https://app.eigna.ai/billing/cloud");
    expect(cloudSubscribeUrl("pro_cloud")).toBe(
      "https://app.eigna.ai/billing/cloud?plan=pro_cloud&source=eigna-bots-mobile"
    );
    expect(cloudSubscribeUrl("team")).toBe(
      "https://app.eigna.ai/billing/cloud?plan=team&source=eigna-bots-mobile"
    );
    expect(cloudSubscribeUrl("team_power", "eigna-bots-mobile")).toBe(
      "https://app.eigna.ai/billing/cloud?plan=team&source=eigna-bots-mobile"
    );
    expect(cloudSubscribeUrl("free_local", "eigna-bots")).toBe(
      "https://app.eigna.ai/billing/cloud?plan=pro_cloud&source=eigna-bots"
    );

    expect(parseCloudPlanFromSession('{"org_id":"o1"}')).toBeNull();
    expect(parseCloudPlanFromSession('{"cloud_plan":"pro_cloud"}')).toBe("pro_cloud");
    expect(parseCloudPlanFromSession('{"cloudQuota":{"plan":"team"}}')).toBe("team_power");
    expect(parseCloudPlanFromSession('{"cloud_plan":"unlimited"}')).toBe("unlimited");
    expect(
      parseCloudPlanFromSession(
        '{"object":"auth.handoff.session","session":{"org_id":"o1","cloud_plan":"unlimited"}}'
      )
    ).toBe("unlimited");
    expect(cloudPlanMeta("unlimited").displayName).toBe("Unlimited");

    let state = createInitialAppState();
    expect(isTestVmEnabled(state)).toBe(false);
    const blocked = setCoworkerRuntimeMode(state, "cw-general", "eigna_cloud");
    expect(blocked.error).toContain("Pro Cloud");
    state = blocked.nextState;
    expect(state.cloudUpgradeNotice).not.toBeNull();

    const stillFree = applySyncedCloudPlan(state, "free_local");
    expect(stillFree.unlocked).toBe(false);
    expect(isTestVmEnabled(stillFree.nextState)).toBe(false);
    expect(stillFree.nextState.cloudUpgradeNotice).not.toBeNull();

    const upgraded = applySyncedCloudPlan(state, "pro_cloud");
    expect(upgraded.unlocked).toBe(true);
    expect(isTestVmEnabled(upgraded.nextState)).toBe(true);
    expect(upgraded.nextState.cloudQuota.plan).toBe("pro_cloud");
    expect(upgraded.nextState.cloudUpgradeNotice).toBeNull();

    const unlimited = applySyncedCloudPlan(state, "unlimited");
    expect(unlimited.unlocked).toBe(true);
    expect(isTestVmEnabled(unlimited.nextState)).toBe(true);
    expect(unlimited.nextState.cloudQuota.plan).toBe("unlimited");

    // syncCloudPlanFromSession upgrades FreeLocal -> Unlimited, preserves Unlimited,
    // and downgrades expired/revoked grants (null) cleanly back to FreeLocal.
    const autoUp = syncCloudPlanFromSession(state, "unlimited");
    expect(autoUp.changed).toBe(true);
    expect(autoUp.unlocked).toBe(true);
    expect(autoUp.nextState.cloudQuota.plan).toBe("unlimited");

    const autoSame = syncCloudPlanFromSession(autoUp.nextState, "unlimited");
    expect(autoSame.changed).toBe(false);
    expect(autoSame.unlocked).toBe(true);

    const autoRevoked = syncCloudPlanFromSession(autoSame.nextState, null);
    expect(autoRevoked.changed).toBe(true);
    expect(autoRevoked.unlocked).toBe(false);
    expect(autoRevoked.nextState.cloudQuota.plan).toBe("free_local");
    expect(isTestVmEnabled(autoRevoked.nextState)).toBe(false);
  });

  it("derives asset-type skeletons, inline media badges, and clears media progress cleanly", () => {
    expect(assetSkeletonKindFor("video", false)).toBe("video");
    expect(assetSkeletonKindFor("motion", false)).toBe("video");
    expect(assetSkeletonKindFor("swap", false)).toBe("video");
    expect(assetSkeletonKindFor("image", false)).toBe("image");
    expect(assetSkeletonKindFor(null, true)).toBe("audio");
    expect(assetSkeletonKindFor(null, false)).toBeNull();

    expect(mediaSkeletonDimensions("video", "480x832")).toEqual({ width: 200, height: 355 });
    expect(mediaSkeletonDimensions("video", "1280x720")).toEqual({ width: 320, height: 180 });
    expect(mediaSkeletonDimensions("image", "1024x1024")).toEqual({ width: 260, height: 260 });
    expect(inlineVideoDimensions("480x832")).toEqual({ width: 220, height: 390 });

    expect(parseProgressPercent("Generating video... 40%")).toBe(40);
    expect(parseProgressPercent("Generating video... 96%")).toBe(96);
    expect(parseProgressPercent("Generating video... queued")).toBeNull();

    expect(
      skeletonStatusLabel({
        conversationId: "conv-1",
        skeletonKind: "video",
        mode: "video",
        size: "480x832",
        seconds: 3,
        modelId: "wl-31-video-v2",
        modelLabel: "wl-31-video-v2",
      })
    ).toBe("Generating 9:16 · 3s video...");

    const badge = generatedMediaBadgeLabel({
      kind: "video",
      uri: "file:///tmp/video-1.mp4",
      posterUri: "file:///tmp/video-1-poster.jpg",
      size: "480x832",
      seconds: 3,
      modelId: "wl-31-video-v2",
    });
    expect(badge).toBe("VIDEO · 9:16 · 3s");
    expect(badge).not.toContain("/tmp/");

    let state = createInitialAppState();
    state = {
      ...state,
      thinking: true,
      mediaGenProgress: "Generating video... 96%",
      activeMediaGen: {
        conversationId: state.selectedConversationId,
        skeletonKind: "video",
        mode: "video",
        size: "480x832",
        seconds: 3,
        modelId: "wl-31-video-v2",
        modelLabel: "wl-31-video-v2",
      },
    };
    const cleared = clearMediaGenState(state);
    expect(cleared.thinking).toBe(false);
    expect(cleared.mediaGenProgress).toBeNull();
    expect(cleared.activeMediaGen).toBeNull();

    const withSecond = startNewConversation(state);
    expect(withSecond.mediaGenProgress).toBeNull();
    expect(withSecond.activeMediaGen).toBeNull();

    const switched = selectConversation(
      { ...withSecond, mediaGenProgress: "Generating image..." },
      state.selectedConversationId
    );
    expect(switched.mediaGenProgress).toBeNull();
    expect(switched.activeMediaGen).toBeNull();
  });

  it("applySyncedEignaModels migrates retired company model pins while leaving valid and external harnesses untouched", () => {
    const baseModel = {
      id: "eigna-base",
      name: "Eigna Base",
      kind: "base",
      status: "ready" as const,
      version: "v1",
      tier: "base" as const,
      business: "base",
      variant: null,
      packKind: null,
      readiness: "ready",
      missing: [],
      servingState: null,
      protocolUri: null,
      autoLearningUnits: 0,
      autoLearningTarget: 100,
    };
    const videoV2 = {
      ...baseModel,
      id: "studio-video-v2",
      name: "Studio Video v2",
      kind: "media",
      version: "v2",
      tier: "company" as const,
      business: "media",
      packKind: "media",
    };
    const videoV21 = {
      ...videoV2,
      id: "studio-video-v2.1",
      name: "Studio Video v2.1",
      version: "v2.1",
    };

    const initial = createInitialAppState();
    const state = {
      ...initial,
      models: [baseModel, videoV2],
      selectedModelId: "studio-video-v2",
      coworkers: [
        {
          ...initial.coworkers[0],
          id: "cw-video",
          name: "Video Maker",
          modelChoice: { kind: "eigna" as const, modelId: "studio-video-v2" },
        },
        {
          ...initial.coworkers[0],
          id: "cw-base",
          name: "Writer",
          modelChoice: { kind: "eigna" as const, modelId: "eigna-base" },
        },
        {
          ...initial.coworkers[0],
          id: "cw-claude",
          name: "Claude Dev",
          modelChoice: {
            kind: "harness" as const,
            harnessId: "h-claude",
            label: "Claude Code",
            modelId: "claude-opus-4-6",
          },
        },
      ],
      conversations: [
        {
          ...initial.conversations[0],
          id: "conv-video",
          coworkerId: "cw-video",
          engineAccountId: "h-eigna-gateway",
          modelOverride: "studio-video-v2",
        },
        {
          ...initial.conversations[0],
          id: "conv-claude",
          coworkerId: "cw-claude",
          engineAccountId: "h-claude",
          modelOverride: "claude-opus-4-6",
        },
      ],
    };

    const { nextState, migratedCount } = applySyncedEignaModels(state, [
      baseModel,
      videoV21,
    ]);
    expect(migratedCount).toBe(3);
    expect(nextState.selectedModelId).toBe("studio-video-v2.1");
    expect(
      nextState.coworkers.find((c) => c.id === "cw-video")?.modelChoice
    ).toEqual({ kind: "eigna", modelId: "studio-video-v2.1" });
    expect(
      nextState.coworkers.find((c) => c.id === "cw-base")?.modelChoice
    ).toEqual({ kind: "eigna", modelId: "eigna-base" });
    expect(
      nextState.coworkers.find((c) => c.id === "cw-claude")?.modelChoice
    ).toEqual({
      kind: "harness",
      harnessId: "h-claude",
      label: "Claude Code",
      modelId: "claude-opus-4-6",
    });
    expect(
      nextState.conversations.find((c) => c.id === "conv-video")?.modelOverride
    ).toBe("studio-video-v2.1");
    expect(
      nextState.conversations.find((c) => c.id === "conv-claude")?.modelOverride
    ).toBe("claude-opus-4-6");
  });

  it("builds reply quotes for both user and bot messages and prepends context to outbound prompts", () => {
    const botMsg = {
      id: "m-bot-1",
      role: "assistant" as const,
      content: `  Line one\n\nLine two ${"detail ".repeat(30)}`,
      timestamp: "Now",
    };
    const botQuote = buildReplyQuote(botMsg, "Eigna");
    expect(botQuote.messageId).toBe("m-bot-1");
    expect(botQuote.senderLabel).toBe("Eigna");
    expect(botQuote.preview.includes("\n")).toBe(false);
    expect(botQuote.preview.length).toBeLessThanOrEqual(MAX_REPLY_PREVIEW_CHARS);
    expect(botQuote.preview.endsWith("…")).toBe(true);

    const userImageMsg = {
      id: "m-user-1",
      role: "user" as const,
      content: "   ",
      timestamp: "Now",
      attachedImageUris: ["data:image/png;base64,abc"],
    };
    const userQuote = buildReplyQuote(userImageMsg, "Eigna");
    expect(userQuote.senderLabel).toBe("You");
    expect(userQuote.preview).toBe("Image");

    const videoMsg = {
      id: "m-bot-2",
      role: "assistant" as const,
      content: "",
      timestamp: "Now",
      generatedMedia: {
        kind: "video" as const,
        uri: "data:video/mp4;base64,abc",
        size: "480x832",
        seconds: 3,
        modelId: "studio-video",
      },
    };
    expect(buildReplyQuote(videoMsg, "Studio").preview).toBe("Video");

    expect(formatPromptWithReply("Adjust lighting", userQuote)).toBe(
      'Replying to You: "Image"\n\nAdjust lighting'
    );
    expect(formatPromptWithReply("Plain prompt", null)).toBe("Plain prompt");
  });

  it("enforces immutable Orchestrator Bot and cleans up deleted Bots with bounded tombstones", () => {
    let state = createInitialAppState();
    expect(state.coworkers[0].name).toBe(ORCHESTRATOR_BOT_NAME);

    // Migrates legacy "Eigna" or missing orchestrator back to Orchestrator Bot.
    const legacy = ensureOrchestratorBot({
      ...state,
      coworkers: [{ ...state.coworkers[0], name: "Eigna" }],
    });
    expect(legacy.coworkers[0].name).toBe(ORCHESTRATOR_BOT_NAME);

    const restored = ensureOrchestratorBot({ ...state, coworkers: [] });
    expect(restored.coworkers[0].id).toBe(ORCHESTRATOR_BOT_ID);
    expect(restored.coworkers[0].name).toBe(ORCHESTRATOR_BOT_NAME);

    // Refuses rename and delete on Orchestrator Bot.
    const renameBlocked = updateCoworker(state, ORCHESTRATOR_BOT_ID, { name: "Custom" });
    expect(renameBlocked.changed).toBe(false);
    expect(renameBlocked.error).toContain("cannot be renamed");

    const delBlocked = deleteCoworker(state, ORCHESTRATOR_BOT_ID);
    expect(delBlocked.deleted).toBe(false);
    expect(delBlocked.error).toContain("cannot be deleted");

    // Non-orchestrator Bot can be renamed and deleted with full local cleanup.
    const forged = createForgedCoworker(state, {
      name: "Video maker",
      role: "Video producer",
      instructions: "Generate clips",
      outfitId: "b04",
      modelChoice: { kind: "eigna", modelId: "eigna-media-studio-video-v1" },
    });
    state = forged.nextState;
    const botId = forged.coworker.id;
    const renamed = updateCoworker(state, botId, { name: "Video Studio" });
    expect(renamed.changed).toBe(true);
    state = renamed.nextState;
    expect(state.coworkers.find((c) => c.id === botId)?.name).toBe("Video Studio");

    const groupRes = createBotGroup(state, "Studio Crew", [ORCHESTRATOR_BOT_ID, botId]);
    state = groupRes.nextState;

    const deleted = deleteCoworker(state, botId);
    expect(deleted.deleted).toBe(true);
    expect(deleted.nextState.coworkers.some((c) => c.id === botId)).toBe(false);
    expect(deleted.nextState.conversations.some((c) => c.coworkerId === botId && !c.groupId)).toBe(
      false
    );
    expect(deleted.nextState.groups[0].memberBotIds).toEqual([ORCHESTRATOR_BOT_ID]);
    expect(deleted.nextState.deletedBotIds).toContain(botId);
    expect(deleted.nextState.selectedCoworkerId).toBe(ORCHESTRATOR_BOT_ID);

    // Tombstone list caps at 128 entries.
    const bloated = ensureOrchestratorBot({
      ...deleted.nextState,
      deletedBotIds: Array.from({ length: 160 }, (_, i) => `cw-old-${i}`),
    });
    expect(bloated.deletedBotIds).toHaveLength(MAX_DELETED_BOT_TOMBSTONES);
    expect(bloated.deletedBotIds[bloated.deletedBotIds.length - 1]).toBe("cw-old-159");
  });

  it("enforces mandatory login gate across fresh, missing cookie, 401 expiration, and fresh sign-in", () => {
    const fresh = createInitialAppState();
    expect(isWorkspaceUnlocked(fresh)).toBe(false);
    expect(fresh.sessionExpired).toBe(false);

    const approvedAccount = {
      userId: "usr-1",
      email: "omar@eigna.ai",
      name: "Omar",
      role: "owner",
      orgId: "org-1",
      orgSlug: "omar-personal",
      orgName: "Omar Personal",
      companyId: "co-1",
      approved: true,
      memberships: [],
    };

    // Cached account with hqApproved=true but MISSING sessionCookie MUST remain locked!
    const missingCookie = {
      ...fresh,
      hqApproved: true,
      account: approvedAccount,
      sessionCookie: null,
    };
    expect(isWorkspaceUnlocked(missingCookie)).toBe(false);

    // Valid approved session with live cookie unlocks Home.
    const unlocked = {
      ...missingCookie,
      sessionCookie: "__Host-eigna=live_tok",
      drawerOpen: true,
      companySwitcherOpen: true,
      thinking: true,
    };
    expect(isWorkspaceUnlocked(unlocked)).toBe(true);

    // 401 expiration locks immediately, clears menus/cookie, and sets sessionExpired=true.
    const expired = markSessionExpired(unlocked);
    expect(isWorkspaceUnlocked(expired)).toBe(false);
    expect(expired.sessionExpired).toBe(true);
    expect(expired.hqApproved).toBe(false);
    expect(expired.sessionCookie).toBeNull();
    expect(expired.drawerOpen).toBe(false);
    expect(expired.companySwitcherOpen).toBe(false);
    expect(expired.thinking).toBe(false);

    // Completing fresh sign-in clears sessionExpired and unlocks again.
    const reauthed = {
      ...expired,
      hqApproved: true,
      sessionExpired: false,
      account: approvedAccount,
      sessionCookie: "__Host-eigna=fresh_tok",
    };
    expect(isWorkspaceUnlocked(reauthed)).toBe(true);
  });

  it("supports Hide/Show Orchestrator Bot, Edit Bot Look/Voice/Skills, Models -> Create Bot matching, Vault storage, and Edel Markets MCP copy", async () => {
    let state = createInitialAppState();
    expect(state.hideOrchestratorBot).toBe(false);
    expect(visibleSidebarBots(state).map((b) => b.id)).toContain(ORCHESTRATOR_BOT_ID);

    // Forged Bot with custom AI avatar, voiceId, and inheritHostSkills
    const forged = createForgedCoworker(state, {
      name: "Trading Desk",
      role: "Finance",
      instructions: "Track spreads and risk.",
      outfitId: "b03",
      customAvatarB64: "iVBORw0KGgoAAAANSUhEUg==",
      voiceId: "eigna-atlas",
      inheritHostSkills: false,
      modelChoice: { kind: "markets_mcp" },
    });
    state = forged.nextState;
    const deskId = forged.coworker.id;
    expect(forged.coworker.customAvatarB64).toBe("iVBORw0KGgoAAAANSUhEUg==");
    expect(forged.coworker.voiceId).toBe("eigna-atlas");
    expect(forged.coworker.inheritHostSkills).toBe(false);
    expect(effectiveModelLabelForCoworker(state, deskId)).toBe("Edel Markets MCP");

    // Hide Orchestrator Bot keeps it in state (immutable) while hiding it from sidebar lists.
    state = setHideOrchestratorBot(state, true);
    expect(state.hideOrchestratorBot).toBe(true);
    expect(visibleSidebarBots(state).map((b) => b.id)).toEqual([deskId]);
    expect(state.coworkers.some((b) => b.id === ORCHESTRATOR_BOT_ID)).toBe(true);

    // Restore Orchestrator Bot
    state = setHideOrchestratorBot(state, false);
    expect(visibleSidebarBots(state).map((b) => b.id)).toContain(ORCHESTRATOR_BOT_ID);

    // Edit Bot updates Look, custom avatar, voiceId, and inheritHostSkills on Orchestrator without allowing rename.
    const editedOrch = updateCoworker(state, ORCHESTRATOR_BOT_ID, {
      name: "Ignored Name",
      outfitId: "b09",
      voiceId: "eigna-atlas",
      inheritHostSkills: false,
    });
    expect(editedOrch.changed).toBe(true);
    expect(editedOrch.error).toBeNull();
    const orch = editedOrch.nextState.coworkers.find((c) => c.id === ORCHESTRATOR_BOT_ID)!;
    expect(orch.name).toBe(ORCHESTRATOR_BOT_NAME);
    expect(orch.outfitId).toBe("b09");
    expect(orch.voiceId).toBe("eigna-atlas");
    expect(orch.inheritHostSkills).toBe(false);

    // Models -> Create Bot / Open Bot lookup matches Eigna-bound Bots cleanly.
    const bound = createForgedCoworker(editedOrch.nextState, {
      name: "Legal Reviewer",
      role: "Legal",
      instructions: "Review contracts.",
      outfitId: "b05",
      modelChoice: { kind: "eigna", modelId: "eigna-legal-v1" },
    });
    expect(botsUsingModel(bound.nextState, "eigna-legal-v1").map((b) => b.id)).toEqual([
      bound.coworker.id,
    ]);
    expect(botsUsingModel(bound.nextState, "eigna-coding-v1")).toEqual([]);

    // clearOrgBrandTheme immediately wipes org palette on org switch so colors never bleed.
    const themed = {
      ...bound.nextState,
      orgBrandTheme: { primary: "#041914", accent: "#a8fad1", bg: "#ffffff" },
      orgThemeOrgId: "org-edel",
    };
    const clearedTheme = clearOrgBrandTheme(themed);
    expect(clearedTheme.orgBrandTheme).toBeNull();
    expect(clearedTheme.orgThemeOrgId).toBeNull();

    // Persistence round-trips for Hide Orchestrator, Brand Theme toggle, Vault secrets, and Spotlight version.
    const store = new MemoryStore();
    expect(await loadHideOrchestratorBot(store)).toBe(false);
    await saveHideOrchestratorBot(store, true);
    expect(await loadHideOrchestratorBot(store)).toBe(true);

    expect(await loadApplyOrgBrandTheme(store)).toBe(true);
    await saveApplyOrgBrandTheme(store, false);
    expect(await loadApplyOrgBrandTheme(store)).toBe(false);

    await saveUserVaultSecrets(store, { STRIPE_API_KEY: "sk_test_99" });
    expect(await loadUserVaultSecrets(store)).toEqual({ STRIPE_API_KEY: "sk_test_99" });

    expect(await loadLastSeenFeatureModalVersion(store)).toBeNull();
    await saveLastSeenFeatureModalVersion(store, "0.16.0");
    expect(await loadLastSeenFeatureModalVersion(store)).toBe("0.16.0");

    // Edel Markets MCP harness carries updated Finance & Trading copy.
    const edelHarness = createInitialAppState().harnesses.find((h) => h.id === "h-markets-mcp");
    expect(edelHarness?.name).toBe("Edel Markets MCP");
    expect(edelHarness?.detail).toContain("Finance & Trading");
  });
});
