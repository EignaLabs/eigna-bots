import { describe, expect, it } from "vitest";
import {
  buildForgeRecommendation,
  buildSpawnProposal,
  decideModelForBot,
  detectSpawnIntent,
  effectiveSpawnDecision,
  spawnDecisionBadgeLabel,
  submitSpecialistModelCreation,
  toggleSpawnProposalOverride,
  TRAINING_METHOD_OWN_WEIGHTS,
} from "../src/lib/botSpawner";
import {
  createBotFromSpawnProposal,
  createInitialAppState,
  recordSpawnProposal,
} from "../src/lib/appState";
import type { ModelItem } from "../src/lib/gatewayApi";

function sampleModel(
  id: string,
  name: string,
  kind: string,
  tier: "base" | "company" | "custom",
  variant: string | null = null
): ModelItem {
  return {
    id,
    name,
    kind,
    status: "ready",
    version: "v2.0.0",
    tier,
    business: kind,
    variant,
    packKind: kind,
    readiness: "ready",
    missing: [],
    servingState: "ready",
    protocolUri: null,
    autoLearningUnits: 30,
    autoLearningTarget: 100,
  };
}

describe("Bot-Spawns-Bot Model Reuse Decision Engine", () => {
  it("reuses an existing org specialist when domain, modality, and compliance match", () => {
    const models = [
      sampleModel("eigna-base", "Eigna Base", "base", "base"),
      sampleModel("acme-coding", "Acme Coding", "coding", "company"),
      sampleModel("acme-business", "Acme Business", "business", "company"),
    ];

    const rust = decideModelForBot(
      "Spin up a second Rust backend bot for billing",
      models
    );
    expect(rust.decision.action).toBe("reuse_existing_model");
    if (rust.decision.action === "reuse_existing_model") {
      expect(rust.decision.modelId).toBe("acme-coding");
      expect(rust.decision.reason).toContain("$0 extra training");
      expect(rust.decision.confidence).toBeGreaterThanOrEqual(0.9);
    }

    const social = decideModelForBot(
      "Create a social media & newsletter bot",
      models
    );
    expect(social.decision.action).toBe("reuse_existing_model");
    if (social.decision.action === "reuse_existing_model") {
      expect(social.decision.modelId).toBe("acme-business");
    }
  });

  it("recommends a new own-weight specialist for new modalities, distinct domains, and compliance boundaries", () => {
    const models = [
      sampleModel("eigna-base", "Eigna Base", "base", "base"),
      sampleModel("acme-business", "Acme Business", "business", "company"),
      sampleModel("acme-security", "Acme Security", "security", "company"),
    ];

    // Coding when only business exists
    const coding = decideModelForBot("Spin up a Rust backend bot", models);
    expect(coding.decision.action).toBe("create_new_specialist_model");
    if (coding.decision.action === "create_new_specialist_model") {
      expect(coding.decision.suggestedKind).toBe("coding");
      expect(coding.decision.modality).toBe("code");
      expect(coding.decision.trainingMethod).toBe(TRAINING_METHOD_OWN_WEIGHTS);
      expect(coding.decision.reason.toLowerCase()).not.toContain("lora");
    }

    // Medical imaging (MRI/CT)
    const mri = decideModelForBot(
      "Make a German MRI/CT radiology reviewer bot",
      models
    );
    expect(mri.profile.complianceBoundary).toBe("clinical");
    expect(mri.decision.action).toBe("create_new_specialist_model");
    if (mri.decision.action === "create_new_specialist_model") {
      expect(mri.decision.suggestedKind).toBe("medicine");
      expect(mri.decision.modality).toBe("vision_medical");
      expect(mri.decision.trainingMethod).toBe(TRAINING_METHOD_OWN_WEIGHTS);
    }

    // Media / video modality
    const media = decideModelForBot(
      "Create a short-form video and thumbnail bot",
      models
    );
    expect(media.decision.action).toBe("create_new_specialist_model");
    if (media.decision.action === "create_new_specialist_model") {
      expect(media.decision.suggestedKind).toBe("media");
      expect(media.decision.modality).toBe("media_image_video");
    }

    // Defensive security must NEVER be reused for offensive cybersecurity
    const cyber = decideModelForBot(
      "Create a red team pentest exploit research cybersecurity bot",
      models
    );
    expect(cyber.profile.complianceBoundary).toBe("cybersecurity");
    expect(cyber.decision.action).toBe("create_new_specialist_model");
    if (cyber.decision.action === "create_new_specialist_model") {
      expect(cyber.decision.suggestedKind).toBe("cybersecurity");
    }
  });

  it("detects EN and ES spawn triggers, rejects non-spawn questions, and supports manual override", () => {
    expect(detectSpawnIntent("Create a social media & newsletter bot")).toBe(true);
    expect(detectSpawnIntent("Make a German MRI/CT radiology reviewer bot")).toBe(true);
    expect(detectSpawnIntent("Spin up a second Rust backend bot for billing")).toBe(true);
    expect(detectSpawnIntent("Crea un bot de redes sociales y boletín")).toBe(true);
    expect(detectSpawnIntent("Hazme un bot de radiología para resonancias")).toBe(true);
    expect(detectSpawnIntent("How does my coding bot work?")).toBe(false);
    expect(detectSpawnIntent("Explain TypeScript generics")).toBe(false);

    const models = [
      sampleModel("eigna-base", "Eigna Base", "base", "base"),
      sampleModel("acme-coding", "Acme Coding", "coding", "company"),
    ];
    const proposal = buildSpawnProposal(
      "conv-1",
      "Spin up a second Rust backend bot for billing",
      models,
      "sp-1"
    );
    expect(proposal).not.toBeNull();
    expect(effectiveSpawnDecision(proposal!).action).toBe("reuse_existing_model");

    const flipped = toggleSpawnProposalOverride(proposal!, models);
    expect(effectiveSpawnDecision(flipped).action).toBe(
      "create_new_specialist_model"
    );
    expect(spawnDecisionBadgeLabel(effectiveSpawnDecision(flipped))).toContain(
      "Needs new own-weight specialist"
    );

    const flippedBack = toggleSpawnProposalOverride(flipped, models);
    expect(effectiveSpawnDecision(flippedBack).action).toBe(
      "reuse_existing_model"
    );

    // Live Forge recommendation helper
    const forgeRec = buildForgeRecommendation(
      "German MRI Reviewer",
      "Radiology review",
      "Inspect MRI/CT slices",
      models
    );
    expect(forgeRec).not.toBeNull();
    expect(effectiveSpawnDecision(forgeRec!).action).toBe(
      "create_new_specialist_model"
    );
  });

  it("spawns Bot via AppState reducer and dispatches recorded-mock model creation", async () => {
    const models = [
      sampleModel("eigna-base", "Eigna Base", "base", "base"),
      sampleModel("acme-business", "Acme Business", "business", "company"),
    ];
    let state = { ...createInitialAppState(), models };
    const proposal = buildSpawnProposal(
      state.selectedConversationId,
      "Make a German MRI/CT radiology reviewer bot",
      models,
      "sp-mri"
    )!;
    state = recordSpawnProposal(state, proposal);

    const created = createBotFromSpawnProposal(state, "sp-mri");
    expect(created.coworker).not.toBeNull();
    expect(created.specialistRequest).not.toBeNull();
    expect(created.specialistRequest?.suggestedKind).toBe("medicine");
    expect(created.specialistRequest?.trainingMethod).toBe(TRAINING_METHOD_OWN_WEIGHTS);
    expect(
      created.nextState.models.some((m) => m.id === "eigna-medicine-specialist")
    ).toBe(true);

    const mockFetch: typeof fetch = async () =>
      new Response(
        JSON.stringify({
          creation_id: "mc_recorded_1",
          model_id: "eigna-medicine-specialist",
          status: "queued",
        }),
        { status: 202 }
      );
    const submitted = await submitSpecialistModelCreation(
      "https://api.eigna.ai",
      { sessionCookie: "__Host-eigna=mock" },
      created.specialistRequest!,
      mockFetch
    );
    expect(submitted.kind).toBe("submitted");

    const offline = await submitSpecialistModelCreation(
      "https://api.eigna.ai",
      {},
      created.specialistRequest!,
      mockFetch
    );
    expect(offline.kind).toBe("queued_offline");
  });

  it("honors explicit Claude Opus 5.5 request across connected Claude Code, detected local Claude Code, and AGY fallback", () => {
    const models = [sampleModel("eigna-base", "Eigna Base", "base", "base")];
    const prompt = "Create a new bot con claude para opus 5.5";

    // (a1) Connected Claude Code with opus 5.5 discovered models
    const claudeConnectedWith55 = [
      {
        id: "h-claude-code-local",
        name: "Local Claude Code",
        status: "connected" as const,
        kind: "bars" as const,
        discoveredModels: [
          "claude-opus-5-5-low",
          "claude-opus-5-5-medium",
          "claude-opus-5-5-high",
        ],
      },
    ];
    const propA1 = buildSpawnProposal(
      "conv-1",
      prompt,
      models,
      "sp-a1",
      claudeConnectedWith55
    )!;
    expect(propA1.proposedName).toBe("Claude Opus 5.5 Bot");
    const decA1 = effectiveSpawnDecision(propA1);
    expect(decA1.action).toBe("use_harness_model");
    if (decA1.action === "use_harness_model") {
      expect(decA1.harnessId).toBe("h-claude-code-local");
      expect(decA1.modelId).toBe("claude-opus-5-5-medium");
      expect(decA1.autoConnectId).toBeNull();
    }

    // (a2) Connected Claude Code without opus-5-5 discovered yet binds claude-opus-5-5 override
    const claudeConnectedDefault = [
      {
        id: "h-claude-code-local",
        name: "Local Claude Code",
        status: "connected" as const,
        kind: "bars" as const,
        discoveredModels: ["opus", "sonnet", "haiku", "claude-opus-4-6"],
      },
    ];
    const propA2 = buildSpawnProposal(
      "conv-1",
      prompt,
      models,
      "sp-a2",
      claudeConnectedDefault
    )!;
    const decA2 = effectiveSpawnDecision(propA2);
    expect(decA2.action).toBe("use_harness_model");
    if (decA2.action === "use_harness_model") {
      expect(decA2.harnessId).toBe("h-claude-code-local");
      expect(decA2.modelId).toBe("claude-opus-5-5");
    }

    // (b) Detected local Claude Code (`status: "ready"`) auto-connects on Create Bot
    const claudeDetected = [
      {
        id: "h-claude-code-local",
        name: "Claude Code",
        detail: "Local CLI",
        endpoint: "",
        status: "ready" as const,
        kind: "bars" as const,
        discoveredModels: ["opus", "sonnet"],
      },
    ];
    const propB = buildSpawnProposal(
      "conv-1",
      prompt,
      models,
      "sp-b",
      claudeDetected
    )!;
    const decB = effectiveSpawnDecision(propB);
    expect(decB.action).toBe("use_harness_model");
    if (decB.action === "use_harness_model") {
      expect(decB.harnessId).toBeNull();
      expect(decB.autoConnectId).toBe("h-claude-code-local");
      expect(decB.modelId).toBe("claude-opus-5-5");
    }

    // Spawning from propB auto-connects Claude Code and binds the new Bot directly to it
    let stateB = {
      ...createInitialAppState(),
      models,
      harnesses: [...createInitialAppState().harnesses, ...claudeDetected],
    };
    stateB = recordSpawnProposal(stateB, propB);
    const spawnedB = createBotFromSpawnProposal(stateB, "sp-b");
    expect(spawnedB.specialistRequest).toBeNull();
    expect(spawnedB.coworker?.name).toBe("Claude Opus 5.5 Bot");
    expect(spawnedB.coworker?.modelChoice).toEqual({
      kind: "harness",
      harnessId: "h-claude-code-local",
      label: "Claude Code",
      modelId: "claude-opus-5-5",
    });
    expect(
      spawnedB.nextState.harnesses.find((h) => h.id === "h-claude-code-local")
        ?.status
    ).toBe("connected");

    // (c) Only AGY (Antigravity) connected with `claude-opus-5-5-high` in discoveredModels
    const agyOnly = [
      {
        id: "h-agy-local",
        name: "Local Antigravity",
        status: "connected" as const,
        kind: "star" as const,
        discoveredModels: [
          "gemini-4-neon-medium",
          "claude-opus-5-5-high",
          "claude-sonnet-5-5-medium",
        ],
      },
    ];
    const propC = buildSpawnProposal("conv-1", prompt, models, "sp-c", agyOnly)!;
    expect(propC.proposedName).toBe("Claude Opus 5.5 Bot");
    const decC = effectiveSpawnDecision(propC);
    expect(decC.action).toBe("use_harness_model");
    expect(spawnDecisionBadgeLabel(decC)).toBe(
      "Using Local Antigravity · claude-opus-5-5-high"
    );
    if (decC.action === "use_harness_model") {
      expect(decC.harnessId).toBe("h-agy-local");
      expect(decC.modelId).toBe("claude-opus-5-5-high");
    }

    // Switch choice cycles cleanly: use_harness_model -> reuse_existing_model -> create_new_specialist_model -> use_harness_model
    const alt1 = toggleSpawnProposalOverride(propC, models);
    expect(effectiveSpawnDecision(alt1).action).toBe("reuse_existing_model");
    const alt2 = toggleSpawnProposalOverride(alt1, models);
    expect(effectiveSpawnDecision(alt2).action).toBe(
      "create_new_specialist_model"
    );
    const back = toggleSpawnProposalOverride(alt2, models);
    expect(effectiveSpawnDecision(back).action).toBe("use_harness_model");
  });
});
