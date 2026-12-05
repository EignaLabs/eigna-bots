import type { AvatarId } from "../data/avatars";
import {
  buildModelUri,
  EIGNA_PROTOCOL_HEADER,
  EIGNA_PROTOCOL_VERSION,
} from "./eignaProtocol";
import {
  DEFAULT_EIGNA_MODEL_ID,
  EIGNA_ORIGIN_HEADER,
  FetchLike,
  ModelItem,
  normalizeGatewayUrl,
} from "./gatewayApi";
import {
  fallbackModelsForLocalHarness,
  ProviderIconVariant,
} from "./providerCatalog";

export const TRAINING_METHOD_OWN_WEIGHTS = "own_weights_specialist" as const;
export const MODEL_CREATIONS_PATH = "/v1/onboarding/model-creations";

export interface SpawnHarnessCandidate {
  id: string;
  name: string;
  status: "connected" | "ready" | "available";
  kind: ProviderIconVariant;
  providerId?: string;
  discoveredModels?: string[];
  selectedModel?: string;
}

export type BotModality =
  | "text"
  | "code"
  | "vision_medical"
  | "media_image_video"
  | "voice"
  | "spatial_3d";

export type ComplianceBoundary =
  | "general"
  | "clinical"
  | "cybersecurity"
  | "finance"
  | "legal";

export type SpawnDecision =
  | {
      action: "reuse_existing_model";
      modelId: string;
      modelName: string;
      reason: string;
      confidence: number;
    }
  | {
      action: "create_new_specialist_model";
      suggestedKind: string;
      suggestedName: string;
      modality: BotModality;
      trainingMethod: typeof TRAINING_METHOD_OWN_WEIGHTS;
      reason: string;
      confidence: number;
    }
  | {
      action: "use_harness_model";
      harnessId: string | null;
      harnessLabel: string;
      harnessKind: ProviderIconVariant;
      modelId: string;
      modelLabel: string;
      autoConnectId?: string | null;
      reason: string;
      confidence: number;
    };

export type SpawnProposalStatus = "pending" | "created" | "dismissed";

export interface BotRequestProfile {
  domain: string;
  modality: BotModality;
  complianceBoundary: ComplianceBoundary;
  proposedName: string;
  proposedRole: string;
  proposedInstructions: string;
  outfitId: AvatarId;
}

export interface BotSpawnProposal {
  id: string;
  conversationId: string;
  sourcePrompt: string;
  proposedName: string;
  proposedRole: string;
  proposedInstructions: string;
  outfitId: AvatarId;
  domain: string;
  modality: BotModality;
  complianceBoundary: ComplianceBoundary;
  recommended: SpawnDecision;
  overrideDecision: SpawnDecision | null;
  status: SpawnProposalStatus;
  creationNote?: string;
}

export interface SpecialistModelCreationRequest {
  requestId: string;
  botName: string;
  suggestedKind: string;
  suggestedName: string;
  modality: BotModality;
  trainingMethod: typeof TRAINING_METHOD_OWN_WEIGHTS;
  orgId: string;
}

export interface SpecialistModelCreationReceipt {
  creationId: string;
  modelId: string;
  status: string;
}

export type SpecialistModelCreationOutcome =
  | { kind: "submitted"; receipt: SpecialistModelCreationReceipt }
  | { kind: "queued_offline"; localModelId: string; detail: string };

export function modalityLabel(modality: BotModality): string {
  switch (modality) {
    case "text":
      return "Text";
    case "code":
      return "Code";
    case "vision_medical":
      return "Medical imaging";
    case "media_image_video":
      return "Image & video";
    case "voice":
      return "Full-duplex voice";
    case "spatial_3d":
      return "3D & spatial";
  }
}

export function complianceBoundaryLabel(boundary: ComplianceBoundary): string {
  switch (boundary) {
    case "general":
      return "General workspace";
    case "clinical":
      return "Clinical & medical isolation";
    case "cybersecurity":
      return "Verified cybersecurity clearance";
    case "finance":
      return "Regulated finance isolation";
    case "legal":
      return "Privileged legal isolation";
  }
}

export function effectiveSpawnDecision(proposal: BotSpawnProposal): SpawnDecision {
  return proposal.overrideDecision ?? proposal.recommended;
}

export function spawnDecisionBadgeLabel(decision: SpawnDecision): string {
  if (decision.action === "reuse_existing_model") {
    return `Reusing existing model · ${decision.modelName}`;
  }
  if (decision.action === "use_harness_model") {
    const cleanModel = decision.modelLabel.trim();
    if (!cleanModel || decision.harnessLabel.includes(cleanModel)) {
      return `Using ${decision.harnessLabel}`;
    }
    return `Using ${decision.harnessLabel} · ${cleanModel}`;
  }
  return `Needs new own-weight specialist · ${decision.suggestedKind}`;
}

function normalizeSearchText(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/\s+/g, " ");
}

function containsAny(text: string, patterns: readonly string[]): boolean {
  return patterns.some((p) => text.includes(p));
}

function containsWord(text: string, word: string): boolean {
  return text.split(/[^a-z0-9_-]+/).some((tok) => tok === word);
}

/**
 * Returns true when a conversational message asks to create or spawn a new Bot (EN & ES).
 */
export function detectSpawnIntent(prompt: string): boolean {
  const normalized = normalizeSearchText(prompt);
  if (!normalized) return false;

  const questionOnlyPrefixes = [
    "how does ",
    "how do ",
    "what bots ",
    "which bots ",
    "list my bots",
    "show my bots",
    "como funciona ",
    "que bots ",
  ];
  if (questionOnlyPrefixes.some((p) => normalized.startsWith(p))) {
    return false;
  }

  const targetsBot = [
    " bot",
    "bot ",
    " bots",
    "assistant",
    "asistente",
    "agente",
    "agent",
  ].some((kw) => normalized.includes(kw) || normalized === "bot");
  if (!targetsBot) return false;

  const verbs = [
    "create a ",
    "create an ",
    "create another ",
    "create new ",
    "create my ",
    "create bot",
    "make a ",
    "make an ",
    "make me a ",
    "make another ",
    "spin up ",
    "spawn a ",
    "spawn an ",
    "spawn another ",
    "spawn bot",
    "build a ",
    "build an ",
    "build me a ",
    "add a ",
    "add an ",
    "add another ",
    "set up a ",
    "launch a ",
    "new bot",
    "crea un ",
    "crea una ",
    "crea otro ",
    "crear un ",
    "crear una ",
    "crear otro ",
    "haz un ",
    "haz una ",
    "hazme un ",
    "hazme una ",
    "monta un ",
    "lanza un ",
    "anade un ",
    "nuevo bot",
    "quiero un bot",
    "quiero crear un bot",
  ];
  return verbs.some((v) => normalized.includes(v));
}

function outfitForDomain(domain: string): AvatarId {
  switch (domain) {
    case "coding":
      return "b02";
    case "finance":
      return "b03";
    case "legal":
    case "security":
    case "cybersecurity":
      return "b07";
    case "medicine":
    case "biomedicine":
      return "b09";
    case "media":
    case "3d":
      return "b06";
    case "business":
      return "b05";
    default:
      return "b01";
  }
}

function deriveBotIdentity(
  lower: string,
  domain: string,
  modality: BotModality,
  roleHint?: string | null
): { proposedName: string; proposedRole: string; outfitId: AvatarId } {
  const cleanRole = roleHint?.trim();
  if (cleanRole) {
    const proposedName = cleanRole.toLowerCase().endsWith("bot")
      ? cleanRole
      : `${cleanRole} Bot`;
    return {
      proposedName,
      proposedRole: cleanRole,
      outfitId: outfitForDomain(domain),
    };
  }

  if (modality === "vision_medical") {
    const name =
      lower.includes("german") || lower.includes("aleman")
        ? "German Radiology Bot"
        : "Radiology Review Bot";
    return {
      proposedName: name,
      proposedRole: "MRI & CT clinical review",
      outfitId: "b07",
    };
  }
  if (lower.includes("social media") || lower.includes("redes sociales")) {
    const role =
      lower.includes("newsletter") || lower.includes("boletin")
        ? "Social media & newsletter"
        : "Social media operations";
    return {
      proposedName: "Social & Newsletter Bot",
      proposedRole: role,
      outfitId: "b05",
    };
  }
  if (lower.includes("newsletter") || lower.includes("boletin")) {
    return {
      proposedName: "Newsletter Bot",
      proposedRole: "Editorial & newsletter",
      outfitId: "b05",
    };
  }
  if (lower.includes("rust") && lower.includes("billing")) {
    return {
      proposedName: "Rust Billing Bot",
      proposedRole: "Rust backend & billing",
      outfitId: "b02",
    };
  }
  if (lower.includes("rust")) {
    return {
      proposedName: "Rust Backend Bot",
      proposedRole: "Rust engineering",
      outfitId: "b02",
    };
  }
  if (modality === "voice") {
    return {
      proposedName: "Voice Reception Bot",
      proposedRole: "Full-duplex voice operations",
      outfitId: "b09",
    };
  }

  const defaults: Record<string, [string, string]> = {
    coding: ["Backend Engineering Bot", "Software engineering"],
    medicine: ["Clinical Assistant Bot", "Clinical operations"],
    biomedicine: ["Biomedicine Research Bot", "Biomedical research"],
    cybersecurity: ["Cybersecurity Research Bot", "Verified security research"],
    security: ["Defensive Security Bot", "Security operations"],
    legal: ["Legal Review Bot", "Contracts & compliance"],
    finance: ["Finance Ops Bot", "Accounting & financial risk"],
    media: ["Media Studio Bot", "Image & video production"],
    "3d": ["3D Spatial Bot", "3D modeling & CAD"],
    sport: ["Performance Coach Bot", "Athletic coaching"],
    business: ["Business Ops Bot", "Operations & communications"],
  };
  const [proposedName, proposedRole] = defaults[domain] ?? [
    "Workspace Specialist Bot",
    "Focused workflow automation",
  ];
  return { proposedName, proposedRole, outfitId: outfitForDomain(domain) };
}

export function classifyBotRequest(
  description: string,
  roleHint?: string | null
): BotRequestProfile {
  const cleanRole = roleHint?.trim() ?? "";
  const cleanDesc = description.trim();
  const combinedRaw =
    cleanRole && cleanDesc ? `${cleanRole}. ${cleanDesc}` : cleanRole || cleanDesc;
  const lower = normalizeSearchText(combinedRaw);

  const isMedicalImaging =
    containsAny(lower, [
      "mri",
      "dicom",
      "radiolog",
      "x-ray",
      "xray",
      "radiograph",
      "ultrasound",
      "mammogra",
      "histopath",
      "resonancia",
      "tomografia",
      "ecografia",
      "medical imaging",
      "ct scan",
      "mri/ct",
    ]) ||
    (containsWord(lower, "ct") &&
      containsAny(lower, ["scan", "review", "imaging", "clinical", "chest", "brain"]));

  const isMediaImageVideo =
    containsAny(lower, [
      "video editor",
      "video production",
      "video generation",
      "short-form video",
      "motion graphics",
      "thumbnail",
      "image generation",
      "render video",
      "podcast editing",
      "audio mastering",
      "color grading",
      "reel",
      "storyboard",
      "edicion de video",
      "generar video",
      "generar imagenes",
    ]) ||
    (containsWord(lower, "video") && !containsAny(lower, ["call", "meeting", "transcript"]));

  const isVoice = containsAny(lower, [
    "full-duplex",
    "voice bot",
    "voice agent",
    "phone receptionist",
    "phone call",
    "voice receptionist",
    "call center",
    "speech-to-speech",
    "agente de voz",
    "recepcion telefonica",
    "llamadas de voz",
  ]);

  const isSpatial3d = containsAny(lower, [
    "3d model",
    "3d asset",
    "blender",
    "cad ",
    " cad",
    "mesh ",
    "unreal engine",
    "unity 3d",
    "spatial design",
    "modelado 3d",
  ]);

  const lowerWithoutHarnessCode = lower
    .replace(/claude code/g, "claude")
    .replace(/claude-code/g, "claude")
    .replace(/open code/g, "opencode")
    .replace(/open-code/g, "opencode");

  const isCoding =
    containsAny(lowerWithoutHarnessCode, [
      "rust",
      "typescript",
      "javascript",
      "python",
      "golang",
      "backend",
      "frontend",
      "full-stack",
      "fullstack",
      "devops",
      "kubernetes",
      "docker",
      "code review",
      "pull request",
      "compiler",
      "debugging",
      "microservice",
      "graphql",
      "postgres",
      "sql migration",
      "software engineer",
      "programacion",
      "codigo",
      "desarrollo",
    ]) ||
    containsWord(lowerWithoutHarnessCode, "code") ||
    containsWord(lowerWithoutHarnessCode, "coding") ||
    containsWord(lowerWithoutHarnessCode, "api");

  const isBiomedicine = containsAny(lower, [
    "biomedic",
    "genomic",
    "protein folding",
    "drug discovery",
    "crispr",
    "bioinformatic",
    "molecular docking",
    "clinical trial protocol",
  ]);

  const isMedicine =
    isMedicalImaging ||
    containsAny(lower, [
      "clinical",
      "patient",
      "hospital",
      "diagnosis",
      "triage nurse",
      "physician",
      "medical",
      "pathology",
      "cardiology",
      "oncology",
      "ehr",
      "hipaa",
      "medico",
      "paciente",
      "clinico",
    ]);

  const isCybersecurity = containsAny(lower, [
    "pentest",
    "penetration test",
    "red team",
    "offensive security",
    "exploit research",
    "exploit dev",
    "zero-day",
    "cybersecurity",
    "ciberseguridad",
    "vulnerability research",
    "reverse engineering malware",
  ]);

  const isSecurityDefensive =
    !isCybersecurity &&
    containsAny(lower, [
      "blue team",
      "soc analyst",
      "defensive security",
      "siem",
      "security audit",
      "appsec",
      "incident response",
      "seguridad defensiva",
    ]);

  const isLegal = containsAny(lower, [
    "legal",
    "contract review",
    "nda ",
    " nda",
    "litigation",
    "paralegal",
    "general counsel",
    "gdpr",
    "regulatory filing",
    "abogado",
    "juridico",
    "contrato",
  ]);

  const isFinance =
    !isCoding &&
    containsAny(lower, [
      "finance",
      "financial",
      "accounting",
      "treasury",
      "tax filing",
      "portfolio",
      "trading",
      "risk desk",
      "invoice reconciliation",
      "payroll",
      "audit",
      "contabilidad",
      "finanzas",
      "tesoreria",
    ]);

  const isSport = containsAny(lower, [
    "sport",
    "athlete",
    "biomechanic",
    "coaching plan",
    "marathon",
    "deporte",
    "entrenamiento deportivo",
  ]);

  const isBusiness = containsAny(lower, [
    "social media",
    "newsletter",
    "marketing",
    "sales",
    "crm",
    "customer support",
    "operations",
    "outreach",
    "copywriting",
    "growth",
    "business",
    "press release",
    "onboarding",
    "redes sociales",
    "boletin",
    "ventas",
    "operaciones",
    "atencion al cliente",
    "receptionist",
    "recepcion",
  ]);

  const domain = isBiomedicine
    ? "biomedicine"
    : isMedicine
      ? "medicine"
      : isCybersecurity
        ? "cybersecurity"
        : isSecurityDefensive
          ? "security"
          : isSpatial3d
            ? "3d"
            : isMediaImageVideo
              ? "media"
              : isCoding
                ? "coding"
                : isLegal
                  ? "legal"
                  : isFinance
                    ? "finance"
                    : isSport
                      ? "sport"
                      : isBusiness
                        ? "business"
                        : "custom";

  const modality: BotModality = isMedicalImaging
    ? "vision_medical"
    : isVoice
      ? "voice"
      : isSpatial3d
        ? "spatial_3d"
        : isMediaImageVideo
          ? "media_image_video"
          : isCoding
            ? "code"
            : "text";

  const complianceBoundary: ComplianceBoundary =
    isBiomedicine || isMedicine
      ? "clinical"
      : isCybersecurity
        ? "cybersecurity"
        : isLegal
          ? "legal"
          : isFinance
            ? "finance"
            : "general";

  const identity = deriveBotIdentity(lower, domain, modality, roleHint);
  const proposedInstructions = cleanDesc
    ? `You are ${identity.proposedName} (${identity.proposedRole}). Goal: ${cleanDesc}. Stay concise, verify facts before acting, and pause for approval on high-impact actions.`
    : `You are ${identity.proposedName}, focused on ${identity.proposedRole}. Keep work accurate, scoped to ${domain} (${modalityLabel(modality).toLowerCase()}), and pause for approval before external writes.`;

  return {
    domain,
    modality,
    complianceBoundary,
    ...identity,
    proposedInstructions,
  };
}

function canonicalModelKind(model: ModelItem): string {
  const raw = model.business ?? model.packKind ?? model.kind;
  const lower = normalizeSearchText(raw);
  const joined = normalizeSearchText(`${lower} ${model.name} ${model.id}`);

  if (model.tier === "base" || model.id.toLowerCase() === DEFAULT_EIGNA_MODEL_ID || lower === "base") {
    return "base";
  }
  if (joined.includes("biomedic")) return "biomedicine";
  if (joined.includes("cybersecurity") || joined.includes("pentest") || joined.includes("red-team")) {
    return "cybersecurity";
  }
  if (joined.includes("medicine") || joined.includes("radiolog") || joined.includes("clinical")) {
    return "medicine";
  }
  if (joined.includes("security")) return "security";
  if (joined.includes("coding") || joined.includes("code") || joined.includes("engineer")) {
    return "coding";
  }
  if (joined.includes("legal")) return "legal";
  if (joined.includes("finance") || joined.includes("market")) return "finance";
  if (joined.includes("media") || joined.includes("video") || joined.includes("image")) {
    return "media";
  }
  if (joined.includes("3d") || joined.includes("spatial")) return "3d";
  if (joined.includes("sport")) return "sport";
  if (joined.includes("business") || joined.includes("ops") || joined.includes("marketing")) {
    return "business";
  }
  return lower;
}

function modelCoversModality(model: ModelItem, kind: string, modality: BotModality): boolean {
  const joined = normalizeSearchText(
    `${model.id} ${model.name} ${model.kind} ${model.variant ?? ""}`
  );
  switch (modality) {
    case "text":
      return true;
    case "code":
      return kind === "coding" || joined.includes("code") || joined.includes("dev");
    case "vision_medical":
      return (
        kind === "medicine" &&
        !joined.includes("text-only") &&
        (joined.includes("vision") ||
          joined.includes("imaging") ||
          joined.includes("radiolog") ||
          joined.includes("dicom") ||
          joined.includes("mri") ||
          joined.includes("multimodal"))
      );
    case "media_image_video":
      return (
        kind === "media" ||
        joined.includes("video") ||
        joined.includes("image") ||
        joined.includes("multimodal")
      );
    case "voice":
      return joined.includes("voice") || joined.includes("audio") || joined.includes("duplex");
    case "spatial_3d":
      return kind === "3d" || joined.includes("spatial") || joined.includes("cad");
  }
}

function modelRespectsCompliance(kind: string, boundary: ComplianceBoundary): boolean {
  switch (boundary) {
    case "general":
      return true;
    case "clinical":
      return kind === "medicine" || kind === "biomedicine";
    case "cybersecurity":
      return kind === "cybersecurity";
    case "finance":
      return kind === "finance";
    case "legal":
      return kind === "legal";
  }
}

function suggestedSpecialistName(domain: string, modality: BotModality): string {
  if (domain === "medicine" && modality === "vision_medical") {
    return "Eigna Medical Imaging Specialist";
  }
  if (domain === "business" && modality === "voice") {
    return "Eigna Voice Operations Specialist";
  }
  const map: Record<string, string> = {
    medicine: "Eigna Clinical Specialist",
    biomedicine: "Eigna Biomedicine Specialist",
    coding: "Eigna Coding Specialist",
    business: "Eigna Business Specialist",
    finance: "Eigna Finance Specialist",
    legal: "Eigna Legal Specialist",
    media: "Eigna Media Specialist",
    "3d": "Eigna 3D Spatial Specialist",
    security: "Eigna Defensive Security Specialist",
    cybersecurity: "Eigna Cybersecurity Specialist",
    sport: "Eigna Sport Specialist",
  };
  if (modality === "voice") return "Eigna Voice Specialist";
  return map[domain] ?? "Eigna Custom Specialist";
}

function buildCreateSpecialistDecision(
  domain: string,
  modality: BotModality,
  boundary: ComplianceBoundary,
  overrideReason?: string
): SpawnDecision {
  const reason =
    overrideReason ??
    (modality !== "text" && modality !== "code"
      ? `Needs ${modalityLabel(modality).toLowerCase()} capability (${complianceBoundaryLabel(boundary).toLowerCase()}) not covered by your current org models. Train a dedicated own-weight specialist.`
      : boundary !== "general"
        ? `Requires ${complianceBoundaryLabel(boundary).toLowerCase()} separated from your current org models. Train a dedicated own-weight ${domain} specialist.`
        : `No existing ${domain} specialist in your org yet. Train a dedicated own-weight ${domain} model so this Bot learns your workflows.`);

  return {
    action: "create_new_specialist_model",
    suggestedKind: domain,
    suggestedName: suggestedSpecialistName(domain, modality),
    modality,
    trainingMethod: TRAINING_METHOD_OWN_WEIGHTS,
    reason,
    confidence: 0.91,
  };
}

function pickFallbackReusableModel(
  domain: string,
  existingModels: readonly ModelItem[]
): { modelId: string; modelName: string } {
  const exact = existingModels.find((m) => canonicalModelKind(m) === domain);
  if (exact) return { modelId: exact.id, modelName: exact.name };
  const base = existingModels.find(
    (m) => m.id === DEFAULT_EIGNA_MODEL_ID || m.tier === "base"
  );
  if (base) return { modelId: base.id, modelName: base.name };
  const first = existingModels[0];
  if (first) return { modelId: first.id, modelName: first.name };
  return { modelId: DEFAULT_EIGNA_MODEL_ID, modelName: "Eigna Base" };
}

type HarnessFamily =
  | "claude-code"
  | "anthropic"
  | "codex"
  | "openai"
  | "antigravity"
  | "gemini-cli"
  | "google-gemini"
  | "opencode"
  | "cursor"
  | "ollama"
  | "lmstudio"
  | "openrouter"
  | "custom";

interface RequestedModelSpec {
  canonicalId: string;
  displayName: string;
  matchTokens: string[];
  explicitTier: string | null;
  impliedFamilies: HarnessFamily[];
}

interface RequestedHarnessSpec {
  families: HarnessFamily[];
  harnessDisplay: string | null;
  model: RequestedModelSpec | null;
}

function harnessIconForFamily(family: HarnessFamily): ProviderIconVariant {
  switch (family) {
    case "claude-code":
    case "anthropic":
      return "bars";
    case "codex":
    case "openai":
      return "burst";
    case "antigravity":
    case "gemini-cli":
    case "google-gemini":
      return "star";
    case "openrouter":
      return "routes";
    case "ollama":
      return "local";
    case "lmstudio":
      return "studio";
    case "opencode":
    case "cursor":
      return "relay";
    case "custom":
      return "custom";
  }
}

function defaultLabelForFamily(family: HarnessFamily): string {
  switch (family) {
    case "claude-code":
      return "Claude Code";
    case "anthropic":
      return "Anthropic";
    case "codex":
      return "Codex";
    case "openai":
      return "OpenAI";
    case "antigravity":
      return "AGY (Antigravity)";
    case "gemini-cli":
      return "Gemini CLI";
    case "google-gemini":
      return "Google Gemini";
    case "opencode":
      return "OpenCode";
    case "cursor":
      return "Cursor";
    case "ollama":
      return "Ollama";
    case "lmstudio":
      return "LM Studio";
    case "openrouter":
      return "OpenRouter";
    case "custom":
      return "Custom harness";
  }
}

function defaultModelForFamily(family: HarnessFamily): string {
  switch (family) {
    case "claude-code":
      return "opus";
    case "anthropic":
      return "claude-sonnet-4-20250514";
    case "codex":
      return "gpt-6.2-sol";
    case "openai":
      return "gpt-4.1-mini";
    case "antigravity":
      return "gemini-4-neon-medium";
    case "gemini-cli":
    case "google-gemini":
      return "gemini-2.5-flash";
    case "opencode":
      return "opencode/claude-opus-5";
    case "cursor":
      return "sonnet-4";
    case "ollama":
      return "llama3.2";
    case "lmstudio":
      return "local-model";
    case "openrouter":
      return "anthropic/claude-sonnet-4";
    case "custom":
      return "default";
  }
}

function inferHarnessFamily(h: SpawnHarnessCandidate): HarnessFamily | "eigna" | "mcp" {
  if (h.kind === "eigna" || h.id === "h-eigna-gateway") return "eigna";
  if (h.kind === "mcp" || h.id === "h-markets-mcp") return "mcp";
  const hint = `${h.id} ${h.name} ${h.providerId ?? ""}`.toLowerCase();
  if (hint.includes("claude-code") || hint.includes("claude code")) return "claude-code";
  if (hint.includes("anthropic") || hint.includes("claude")) return "anthropic";
  if (hint.includes("codex")) return "codex";
  if (hint.includes("openai")) return "openai";
  if (hint.includes("antigravity") || /\bagy\b/.test(hint)) return "antigravity";
  if (hint.includes("gemini-cli") || hint.includes("gemini cli")) return "gemini-cli";
  if (hint.includes("gemini")) return "google-gemini";
  if (hint.includes("opencode") || hint.includes("open code")) return "opencode";
  if (hint.includes("cursor")) return "cursor";
  if (hint.includes("ollama")) return "ollama";
  if (hint.includes("lmstudio") || hint.includes("lm studio")) return "lmstudio";
  if (hint.includes("openrouter")) return "openrouter";
  return "custom";
}

function availableModelsForHarness(h: SpawnHarnessCandidate): string[] {
  const out: string[] = [];
  const push = (m?: string) => {
    const clean = m?.trim();
    if (clean && !out.includes(clean)) out.push(clean);
  };
  for (const m of h.discoveredModels ?? []) push(m);
  if (out.length === 0) {
    for (const m of fallbackModelsForLocalHarness(h.id, h.name)) push(m);
  }
  push(h.selectedModel);
  return out;
}

function normalizeModelTokens(raw: string): string[] {
  const out: string[] = [];
  const keepWhole = new Set(["o1", "o3", "o4", "r1", "v3", "v4", "4o", "3d"]);
  for (const seg of raw.trim().toLowerCase().split(/[^a-z0-9]+/)) {
    if (!seg) continue;
    if (keepWhole.has(seg)) {
      out.push(seg);
      continue;
    }
    let buf = "";
    let prevDigit: boolean | null = null;
    for (const ch of seg) {
      const isDigit = ch >= "0" && ch <= "9";
      if (prevDigit !== null && prevDigit !== isDigit && buf) {
        out.push(buf);
        buf = "";
      }
      buf += ch;
      prevDigit = isDigit;
    }
    if (buf) out.push(buf);
  }
  return out;
}

const VERSION_OR_VARIANT_SET = new Set([
  "pro",
  "flash",
  "lite",
  "mini",
  "nano",
  "turbo",
  "sol",
  "astra",
  "terra",
  "neon",
  "carbon",
  "hydrogen",
  "coder",
  "thinking",
  "latest",
  "max",
  "low",
  "medium",
  "high",
  "xhigh",
  "r1",
  "v3",
  "v4",
]);

function isVersionOrVariantToken(tok: string): boolean {
  if (!tok) return false;
  if (/^[0-9][0-9.\-o]*$/.test(tok)) return true;
  return VERSION_OR_VARIANT_SET.has(tok);
}

function extractExplicitTier(tokens: readonly string[]): string | null {
  for (const tier of ["xhigh", "high", "medium", "low", "thinking", "mini", "lite"]) {
    if (tokens.includes(tier)) return tier;
  }
  return null;
}

function titleCaseModelWord(word: string): string {
  switch (word) {
    case "gpt":
      return "GPT";
    case "agy":
      return "AGY";
    case "o1":
    case "o3":
    case "o4":
      return word;
    case "r1":
      return "R1";
    case "v3":
      return "V3";
    case "v4":
      return "V4";
    case "xhigh":
      return "xHigh";
    default:
      return word ? word[0].toUpperCase() + word.slice(1) : "";
  }
}

function formatDisplayFromParts(prefix: string | null, parts: readonly string[]): string {
  const words: string[] = [];
  if (prefix && parts[0]?.toLowerCase() !== prefix.toLowerCase()) {
    words.push(prefix);
  }
  let i = 0;
  while (i < parts.length) {
    const cur = parts[i];
    const next = parts[i + 1];
    if (
      next !== undefined &&
      /^\d{1,2}$/.test(cur) &&
      /^\d{1,2}$/.test(next)
    ) {
      words.push(`${cur}.${next}`);
      i += 2;
      continue;
    }
    words.push(titleCaseModelWord(cur));
    i += 1;
  }
  return words.join(" ");
}

function extractRequestedModel(lower: string): RequestedModelSpec | null {
  const rawTokens = lower
    .split(/\s+/)
    .map((tok) => tok.replace(/^[,;:!?()[\]"']+|[,;:!?()[\]"'.]+$/g, ""))
    .filter((tok) => tok.length > 0);

  for (let i = 0; i < rawTokens.length; i += 1) {
    const tok = rawTokens[i];
    const slashIdx = tok.indexOf("/");
    if (slashIdx > 0 && slashIdx < tok.length - 1) {
      const prov = tok.slice(0, slashIdx);
      const rest = tok.slice(slashIdx + 1);
      if (
        ["anthropic", "openai", "google", "opencode", "deepseek", "meta-llama"].includes(
          prov
        )
      ) {
        const matchTokens = normalizeModelTokens(rest);
        if (matchTokens.length > 0) {
          const impliedFamilies: HarnessFamily[] =
            prov === "opencode"
              ? ["opencode"]
              : prov === "anthropic"
                ? ["openrouter", "claude-code", "anthropic"]
                : prov === "openai"
                  ? ["openrouter", "openai", "codex"]
                  : prov === "google"
                    ? ["openrouter", "google-gemini", "antigravity"]
                    : ["openrouter"];
          return {
            canonicalId: tok,
            displayName: formatDisplayFromParts(null, matchTokens),
            matchTokens,
            explicitTier: extractExplicitTier(matchTokens),
            impliedFamilies,
          };
        }
      }
    }

    if (
      tok.startsWith("claude-") ||
      tok.startsWith("opus-") ||
      tok.startsWith("sonnet-") ||
      tok.startsWith("haiku-") ||
      tok === "opus" ||
      tok === "sonnet" ||
      tok === "haiku"
    ) {
      const phrase = [tok];
      let next = i + 1;
      while (next < rawTokens.length && isVersionOrVariantToken(rawTokens[next])) {
        phrase.push(rawTokens[next]);
        next += 1;
      }
      const matchTokens = normalizeModelTokens(phrase.join(" "));
      if (matchTokens[0] === "claude" && matchTokens.length > 1) {
        matchTokens.shift();
      }
      const canonicalId =
        matchTokens.length === 1 &&
        (matchTokens[0] === "opus" ||
          matchTokens[0] === "sonnet" ||
          matchTokens[0] === "haiku")
          ? matchTokens[0]
          : `claude-${matchTokens.join("-")}`;
      return {
        canonicalId,
        displayName: formatDisplayFromParts("Claude", matchTokens),
        matchTokens,
        explicitTier: extractExplicitTier(matchTokens),
        impliedFamilies: ["claude-code", "anthropic"],
      };
    }

    if (
      tok.startsWith("gpt-") ||
      tok === "gpt" ||
      tok.startsWith("o1-") ||
      tok.startsWith("o3-") ||
      tok.startsWith("o4-") ||
      tok === "o3" ||
      tok === "o4"
    ) {
      const phrase = [tok];
      let next = i + 1;
      while (next < rawTokens.length && isVersionOrVariantToken(rawTokens[next])) {
        phrase.push(rawTokens[next]);
        next += 1;
      }
      if (tok === "gpt" && phrase.length === 1) continue;
      const canonicalId = phrase.join("-");
      const matchTokens = normalizeModelTokens(canonicalId);
      return {
        canonicalId,
        displayName: formatDisplayFromParts(null, matchTokens),
        matchTokens,
        explicitTier: extractExplicitTier(matchTokens),
        impliedFamilies: ["codex", "openai"],
      };
    }

    if (tok.startsWith("gemini-") || tok === "gemini") {
      const phrase = [tok];
      let next = i + 1;
      while (next < rawTokens.length && isVersionOrVariantToken(rawTokens[next])) {
        phrase.push(rawTokens[next]);
        next += 1;
      }
      if (tok === "gemini" && phrase.length === 1) continue;
      const canonicalId = phrase.join("-");
      const matchTokens = normalizeModelTokens(canonicalId);
      const isAgy =
        matchTokens.includes("neon") ||
        matchTokens.includes("carbon") ||
        matchTokens.includes("hydrogen");
      return {
        canonicalId,
        displayName: formatDisplayFromParts(null, matchTokens),
        matchTokens,
        explicitTier: extractExplicitTier(matchTokens),
        impliedFamilies: isAgy
          ? ["antigravity", "google-gemini", "gemini-cli"]
          : ["google-gemini", "gemini-cli", "antigravity"],
      };
    }

    if (
      tok.startsWith("deepseek") ||
      tok.startsWith("llama") ||
      tok.startsWith("qwen") ||
      tok.startsWith("mistral") ||
      tok.startsWith("codestral") ||
      tok.startsWith("mixtral")
    ) {
      const phrase = [tok];
      let next = i + 1;
      while (next < rawTokens.length && isVersionOrVariantToken(rawTokens[next])) {
        phrase.push(rawTokens[next]);
        next += 1;
      }
      if (
        (tok === "deepseek" || tok === "llama" || tok === "qwen" || tok === "mistral") &&
        phrase.length === 1
      ) {
        continue;
      }
      const canonicalId = phrase.join("-");
      const matchTokens = normalizeModelTokens(canonicalId);
      return {
        canonicalId,
        displayName: formatDisplayFromParts(null, matchTokens),
        matchTokens,
        explicitTier: extractExplicitTier(matchTokens),
        impliedFamilies: ["ollama", "opencode", "openrouter", "lmstudio"],
      };
    }
  }
  return null;
}

function extractRequestedHarnessAndModel(prompt: string): RequestedHarnessSpec | null {
  const lower = normalizeSearchText(prompt);
  if (!lower) return null;

  let families: HarnessFamily[] = [];
  let harnessDisplay: string | null = null;

  if (lower.includes("claude code") || lower.includes("claude-code")) {
    families = ["claude-code", "anthropic"];
    harnessDisplay = "Claude Code";
  } else if (containsWord(lower, "claude")) {
    families = ["claude-code", "anthropic"];
    harnessDisplay = "Claude Code";
  } else if (containsWord(lower, "anthropic")) {
    families = ["anthropic", "claude-code"];
    harnessDisplay = "Anthropic";
  } else if (containsWord(lower, "codex")) {
    families = ["codex", "openai"];
    harnessDisplay = "Codex";
  } else if (containsWord(lower, "openai")) {
    families = ["openai", "codex"];
    harnessDisplay = "OpenAI";
  } else if (lower.includes("antigravity") || containsWord(lower, "agy")) {
    families = ["antigravity"];
    harnessDisplay = "AGY (Antigravity)";
  } else if (lower.includes("gemini cli") || lower.includes("gemini-cli")) {
    families = ["gemini-cli", "google-gemini"];
    harnessDisplay = "Gemini CLI";
  } else if (lower.includes("google gemini")) {
    families = ["google-gemini", "gemini-cli", "antigravity"];
    harnessDisplay = "Google Gemini";
  } else if (
    lower.includes("opencode") ||
    lower.includes("open code") ||
    lower.includes("open-code")
  ) {
    families = ["opencode"];
    harnessDisplay = "OpenCode";
  } else if (containsWord(lower, "cursor") || lower.includes("cursor-agent")) {
    families = ["cursor"];
    harnessDisplay = "Cursor";
  } else if (containsWord(lower, "ollama")) {
    families = ["ollama"];
    harnessDisplay = "Ollama";
  } else if (
    lower.includes("lm studio") ||
    lower.includes("lmstudio") ||
    containsWord(lower, "lms")
  ) {
    families = ["lmstudio"];
    harnessDisplay = "LM Studio";
  } else if (
    lower.includes("openrouter") ||
    lower.includes("open router") ||
    lower.includes("open-router")
  ) {
    families = ["openrouter"];
    harnessDisplay = "OpenRouter";
  } else if (containsWord(lower, "gemini")) {
    families = ["google-gemini", "gemini-cli", "antigravity"];
    harnessDisplay = "Google Gemini";
  }

  const model = extractRequestedModel(lower);
  if (families.length === 0 && !model) return null;

  return { families, harnessDisplay, model };
}

function findContiguousSubsequence(
  haystack: readonly string[],
  needle: readonly string[]
): number {
  if (needle.length === 0 || needle.length > haystack.length) return -1;
  for (let i = 0; i <= haystack.length - needle.length; i += 1) {
    let ok = true;
    for (let j = 0; j < needle.length; j += 1) {
      if (haystack[i + j] !== needle[j]) {
        ok = false;
        break;
      }
    }
    if (ok) return i;
  }
  return -1;
}

function scoreDiscoveredModelMatch(
  candidate: string,
  req: RequestedModelSpec,
  defaultModel?: string
): number | null {
  const slashIdx = candidate.lastIndexOf("/");
  const stripped = slashIdx >= 0 ? candidate.slice(slashIdx + 1) : candidate;
  const candTokens = normalizeModelTokens(stripped);
  if (candTokens.length === 0 || req.matchTokens.length === 0) return null;

  const pos = findContiguousSubsequence(candTokens, req.matchTokens);
  if (pos < 0) return null;
  const end = pos + req.matchTokens.length;

  let score = 100;
  const lastReq = req.matchTokens[req.matchTokens.length - 1];
  const nextCand = candTokens[end];
  if (/^\d+$/.test(lastReq) && nextCand !== undefined && /^\d+$/.test(nextCand)) {
    score -= 45;
  }

  const strippedBrand =
    candTokens[0] === "claude" && req.matchTokens[0] !== "claude"
      ? candTokens.slice(1)
      : candTokens;
  const exactTokenMatch =
    strippedBrand.length === req.matchTokens.length &&
    strippedBrand.every((t, idx) => t === req.matchTokens[idx]);
  if (exactTokenMatch || candidate.toLowerCase() === req.canonicalId.toLowerCase()) {
    score += 40;
  }
  if (defaultModel && defaultModel.toLowerCase() === candidate.toLowerCase()) {
    score += 18;
  }

  if (req.explicitTier) {
    if (candTokens.includes(req.explicitTier)) score += 25;
  } else if (candTokens.includes("medium")) {
    score += 14;
  } else if (candTokens.includes("high")) {
    score += 12;
  } else if (candTokens.includes("xhigh")) {
    score += 6;
  } else if (candTokens.includes("low")) {
    score += 4;
  } else {
    score += 16;
  }

  score -= Math.max(0, candTokens.length - req.matchTokens.length) * 2;
  return score;
}

function bestMatchingModel(
  models: readonly string[],
  req: RequestedModelSpec,
  defaultModel?: string
): { modelId: string; score: number } | null {
  let best: { modelId: string; score: number } | null = null;
  for (const candidate of models) {
    const score = scoreDiscoveredModelMatch(candidate, req, defaultModel);
    if (score === null) continue;
    if (
      !best ||
      score > best.score ||
      (score === best.score && candidate.length < best.modelId.length)
    ) {
      best = { modelId: candidate, score };
    }
  }
  return best;
}

function formatHarnessBotName(
  reqModel: RequestedModelSpec | null,
  harnessLabel: string
): string {
  if (reqModel?.displayName.trim()) {
    const clean = reqModel.displayName.trim();
    return clean.toLowerCase().endsWith("bot") ? clean : `${clean} Bot`;
  }
  const base = harnessLabel.trim().replace(/^Local\s+/i, "") || "Harness";
  return base.toLowerCase().endsWith("bot") ? base : `${base} Bot`;
}

function resolveHarnessSpawnDecision(
  spec: RequestedHarnessSpec,
  harnesses: readonly SpawnHarnessCandidate[]
): SpawnDecision {
  const targetFamilies =
    spec.families.length > 0
      ? spec.families
      : spec.model?.impliedFamilies ?? [];

  const externalConnected = harnesses.filter((h) => {
    const fam = inferHarnessFamily(h);
    return h.status === "connected" && fam !== "eigna" && fam !== "mcp";
  });
  const externalReady = harnesses.filter((h) => {
    const fam = inferHarnessFamily(h);
    return h.status === "ready" && fam !== "eigna" && fam !== "mcp";
  });

  // Priority 1: Connected harness matching requested family AND having a matching discovered model.
  if (spec.model) {
    let bestP1: {
      harness: SpawnHarnessCandidate;
      modelId: string;
      score: number;
      rank: number;
    } | null = null;
    for (let rank = 0; rank < targetFamilies.length; rank += 1) {
      const fam = targetFamilies[rank];
      for (const h of externalConnected) {
        if (inferHarnessFamily(h) !== fam) continue;
        const matched = bestMatchingModel(
          availableModelsForHarness(h),
          spec.model,
          h.selectedModel
        );
        if (!matched) continue;
        if (
          !bestP1 ||
          matched.score > bestP1.score ||
          (matched.score === bestP1.score && rank < bestP1.rank)
        ) {
          bestP1 = { harness: h, modelId: matched.modelId, score: matched.score, rank };
        }
      }
    }
    if (bestP1) {
      return {
        action: "use_harness_model",
        harnessId: bestP1.harness.id,
        harnessLabel: bestP1.harness.name,
        harnessKind: bestP1.harness.kind,
        modelId: bestP1.modelId,
        modelLabel: bestP1.modelId,
        autoConnectId: null,
        reason: `Matched connected ${bestP1.harness.name} with discovered model ${bestP1.modelId}. Spawns ready right now.`,
        confidence: 0.96,
      };
    }
  }

  // Priority 2: Connected harness matching requested family (binding requested model override).
  for (const fam of targetFamilies) {
    const match = externalConnected.find((h) => inferHarnessFamily(h) === fam);
    if (match) {
      const modelId =
        spec.model?.canonicalId ??
        match.selectedModel ??
        availableModelsForHarness(match)[0] ??
        defaultModelForFamily(fam);
      return {
        action: "use_harness_model",
        harnessId: match.id,
        harnessLabel: match.name,
        harnessKind: match.kind,
        modelId,
        modelLabel: modelId,
        autoConnectId: null,
        reason: `Uses your connected ${match.name} harness bound directly to ${modelId}.`,
        confidence: 0.93,
      };
    }
  }

  // Priority 3: Detected/ready local harness matching requested family (auto-connects on Create Bot).
  for (const fam of targetFamilies) {
    const match = externalReady.find((h) => inferHarnessFamily(h) === fam);
    if (match) {
      const matchedModel = spec.model
        ? bestMatchingModel(availableModelsForHarness(match), spec.model)?.modelId ??
          spec.model.canonicalId
        : match.selectedModel ??
          availableModelsForHarness(match)[0] ??
          defaultModelForFamily(fam);
      return {
        action: "use_harness_model",
        harnessId: null,
        harnessLabel: match.name,
        harnessKind: match.kind,
        modelId: matchedModel,
        modelLabel: matchedModel,
        autoConnectId: match.id,
        reason: `Detected local ${match.name}. Create Bot will connect it automatically and bind ${matchedModel}.`,
        confidence: 0.92,
      };
    }
  }

  // Priority 4: Any connected harness (e.g. AGY / Antigravity or OpenCode) whose discoveredModels
  // contains the exact requested model.
  if (spec.model) {
    let bestP4: {
      harness: SpawnHarnessCandidate;
      modelId: string;
      score: number;
    } | null = null;
    for (const h of externalConnected) {
      const matched = bestMatchingModel(
        availableModelsForHarness(h),
        spec.model,
        h.selectedModel
      );
      if (matched && (!bestP4 || matched.score > bestP4.score)) {
        bestP4 = { harness: h, modelId: matched.modelId, score: matched.score };
      }
    }
    if (bestP4) {
      return {
        action: "use_harness_model",
        harnessId: bestP4.harness.id,
        harnessLabel: bestP4.harness.name,
        harnessKind: bestP4.harness.kind,
        modelId: bestP4.modelId,
        modelLabel: bestP4.modelId,
        autoConnectId: null,
        reason: `Found ${bestP4.modelId} inside your connected ${bestP4.harness.name} harness. Spawns ready right now.`,
        confidence: 0.91,
      };
    }

    let bestReady: {
      harness: SpawnHarnessCandidate;
      modelId: string;
      score: number;
    } | null = null;
    for (const h of externalReady) {
      const matched = bestMatchingModel(
        availableModelsForHarness(h),
        spec.model,
        h.selectedModel
      );
      if (matched && (!bestReady || matched.score > bestReady.score)) {
        bestReady = { harness: h, modelId: matched.modelId, score: matched.score };
      }
    }
    if (bestReady) {
      return {
        action: "use_harness_model",
        harnessId: null,
        harnessLabel: bestReady.harness.name,
        harnessKind: bestReady.harness.kind,
        modelId: bestReady.modelId,
        modelLabel: bestReady.modelId,
        autoConnectId: bestReady.harness.id,
        reason: `Found ${bestReady.modelId} on detected local ${bestReady.harness.name}. Create Bot will connect it automatically.`,
        confidence: 0.89,
      };
    }
  }

  // Priority 5: Explicit harness/model requested even when not yet connected — never fall back to Eigna Base.
  const fallbackFamily: HarnessFamily = targetFamilies[0] ?? "custom";
  const harnessLabel = spec.harnessDisplay ?? defaultLabelForFamily(fallbackFamily);
  const modelId = spec.model?.canonicalId ?? defaultModelForFamily(fallbackFamily);
  return {
    action: "use_harness_model",
    harnessId: null,
    harnessLabel,
    harnessKind: harnessIconForFamily(fallbackFamily),
    modelId,
    modelLabel: modelId,
    autoConnectId: `h-local-${fallbackFamily}`,
    reason: `Requested ${harnessLabel} (${modelId}). Create Bot will configure this harness binding.`,
    confidence: 0.86,
  };
}

export function evaluateBotSpawnRequest(
  description: string,
  existingModels: readonly ModelItem[],
  harnesses: readonly SpawnHarnessCandidate[] = [],
  roleHint?: string | null
): { profile: BotRequestProfile; decision: SpawnDecision } {
  const profile = classifyBotRequest(description, roleHint);

  const harnessSpec = extractRequestedHarnessAndModel(description);
  if (harnessSpec) {
    const decision = resolveHarnessSpawnDecision(harnessSpec, harnesses);
    if (
      decision.action === "use_harness_model" &&
      !roleHint?.trim() &&
      profile.domain === "custom"
    ) {
      const proposedName = formatHarnessBotName(
        harnessSpec.model,
        decision.harnessLabel
      );
      const proposedRole = decision.modelLabel.trim()
        ? `${decision.harnessLabel} · ${decision.modelLabel}`
        : decision.harnessLabel;
      const cleanDesc = description.trim();
      return {
        profile: {
          ...profile,
          proposedName,
          proposedRole,
          proposedInstructions: cleanDesc
            ? `You are ${proposedName} (${proposedRole}). Goal: ${cleanDesc}. Stay concise, verify facts before acting, and pause for approval on high-impact actions.`
            : profile.proposedInstructions,
        },
        decision,
      };
    }
    return { profile, decision };
  }

  const specialists = existingModels
    .filter((m) => m.tier !== "base" && m.id !== DEFAULT_EIGNA_MODEL_ID)
    .map((model) => ({ model, kind: canonicalModelKind(model) }));

  const matched = specialists.find(
    ({ model, kind }) =>
      kind === profile.domain &&
      modelCoversModality(model, kind, profile.modality) &&
      modelRespectsCompliance(kind, profile.complianceBoundary)
  );
  if (matched) {
    return {
      profile,
      decision: {
        action: "reuse_existing_model",
        modelId: matched.model.id,
        modelName: matched.model.name,
        reason: `${matched.model.name} already covers ${profile.domain} (${modalityLabel(profile.modality).toLowerCase()}) within ${complianceBoundaryLabel(profile.complianceBoundary).toLowerCase()}. Spawn instantly at $0 extra training.`,
        confidence: 0.94,
      },
    };
  }

  if (
    profile.domain === "custom" &&
    profile.modality === "text" &&
    profile.complianceBoundary === "general"
  ) {
    const base = existingModels.find(
      (m) => m.id === DEFAULT_EIGNA_MODEL_ID || m.tier === "base"
    );
    if (base) {
      return {
        profile,
        decision: {
          action: "reuse_existing_model",
          modelId: base.id,
          modelName: base.name,
          reason: `${base.name} covers general text workflows with no extra training needed ($0).`,
          confidence: 0.84,
        },
      };
    }
  }

  return {
    profile,
    decision: buildCreateSpecialistDecision(
      profile.domain,
      profile.modality,
      profile.complianceBoundary
    ),
  };
}

export function decideModelForBot(
  description: string,
  existingModels: readonly ModelItem[],
  roleHint?: string | null,
  harnesses: readonly SpawnHarnessCandidate[] = []
): { profile: BotRequestProfile; decision: SpawnDecision } {
  return evaluateBotSpawnRequest(description, existingModels, harnesses, roleHint);
}

export function buildSpawnProposal(
  conversationId: string,
  prompt: string,
  existingModels: readonly ModelItem[],
  proposalId: string,
  harnesses: readonly SpawnHarnessCandidate[] = []
): BotSpawnProposal | null {
  if (!detectSpawnIntent(prompt)) return null;
  const { profile, decision } = evaluateBotSpawnRequest(
    prompt,
    existingModels,
    harnesses
  );
  return {
    id: proposalId,
    conversationId,
    sourcePrompt: prompt.trim(),
    proposedName: profile.proposedName,
    proposedRole: profile.proposedRole,
    proposedInstructions: profile.proposedInstructions,
    outfitId: profile.outfitId,
    domain: profile.domain,
    modality: profile.modality,
    complianceBoundary: profile.complianceBoundary,
    recommended: decision,
    overrideDecision: null,
    status: "pending",
  };
}

export function buildForgeRecommendation(
  name: string,
  role: string,
  instructions: string,
  existingModels: readonly ModelItem[],
  harnesses: readonly SpawnHarnessCandidate[] = []
): BotSpawnProposal | null {
  const combined = [name.trim(), role.trim(), instructions.trim()]
    .filter((s) => s.length > 0)
    .join(" ");
  if (combined.length < 3) return null;
  const { profile, decision } = evaluateBotSpawnRequest(
    combined,
    existingModels,
    harnesses,
    role.trim() || null
  );
  return {
    id: "forge-live-rec",
    conversationId: "forge",
    sourcePrompt: combined,
    proposedName: name.trim() || profile.proposedName,
    proposedRole: role.trim() || profile.proposedRole,
    proposedInstructions: profile.proposedInstructions,
    outfitId: profile.outfitId,
    domain: profile.domain,
    modality: profile.modality,
    complianceBoundary: profile.complianceBoundary,
    recommended: decision,
    overrideDecision: null,
    status: "pending",
  };
}

export function toggleSpawnProposalOverride(
  proposal: BotSpawnProposal,
  existingModels: readonly ModelItem[]
): BotSpawnProposal {
  const current = effectiveSpawnDecision(proposal);
  const makeReuse = (): SpawnDecision => {
    const fallback = pickFallbackReusableModel(proposal.domain, existingModels);
    return {
      action: "reuse_existing_model",
      modelId: fallback.modelId,
      modelName: fallback.modelName,
      reason: `Manual override: reuse ${fallback.modelName} right away with $0 extra training.`,
      confidence: 0.72,
    };
  };
  const makeSpecialist = (): SpawnDecision =>
    buildCreateSpecialistDecision(
      proposal.domain,
      proposal.modality,
      proposal.complianceBoundary,
      "Manual override: train a dedicated own-weight specialist model for this Bot."
    );

  if (proposal.recommended.action === "use_harness_model") {
    if (current.action === "use_harness_model") {
      return { ...proposal, overrideDecision: makeReuse() };
    }
    if (current.action === "reuse_existing_model") {
      return { ...proposal, overrideDecision: makeSpecialist() };
    }
    return { ...proposal, overrideDecision: null };
  }

  if (current.action === "reuse_existing_model") {
    return {
      ...proposal,
      overrideDecision:
        proposal.recommended.action === "reuse_existing_model"
          ? makeSpecialist()
          : null,
    };
  }
  return {
    ...proposal,
    overrideDecision:
      proposal.recommended.action === "create_new_specialist_model"
        ? makeReuse()
        : null,
  };
}

export function buildQueuedSpecialistModelItem(
  suggestedKind: string,
  suggestedName: string,
  orgSlug?: string | null,
  status: "warming" | "learning" = "warming"
): ModelItem {
  const cleanKind = suggestedKind
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  const id = `eigna-${cleanKind || "custom"}-specialist`;
  return {
    id,
    name: suggestedName,
    kind: suggestedKind,
    status,
    version: "v1.0.0",
    tier: "company",
    business: suggestedKind,
    variant: TRAINING_METHOD_OWN_WEIGHTS,
    packKind: suggestedKind,
    readiness: status,
    missing: ["training_run"],
    servingState: status,
    protocolUri: buildModelUri(orgSlug ?? null, id, "company"),
    autoLearningUnits: 0,
    autoLearningTarget: 100,
  };
}

export async function submitSpecialistModelCreation(
  gatewayUrl: string,
  auth: { sessionCookie?: string | null; apiKey?: string | null },
  request: SpecialistModelCreationRequest,
  fetchImpl: FetchLike = fetch
): Promise<SpecialistModelCreationOutcome> {
  const fallbackId = `eigna-${request.suggestedKind}-specialist`;
  const cookie = auth.sessionCookie?.trim();
  const apiKey = auth.apiKey?.trim();
  if (!cookie && !apiKey) {
    return {
      kind: "queued_offline",
      localModelId: fallbackId,
      detail: "Queued locally. Sign in with Eigna to start own-weight specialist training.",
    };
  }

  const base = normalizeGatewayUrl(gatewayUrl);
  const headers: Record<string, string> = {
    Accept: "application/json",
    "Content-Type": "application/json",
    Origin: EIGNA_ORIGIN_HEADER,
    [EIGNA_PROTOCOL_HEADER]: EIGNA_PROTOCOL_VERSION,
  };
  if (cookie) {
    headers.Cookie = cookie;
  } else if (apiKey) {
    headers.Authorization = `Bearer ${apiKey}`;
  }

  try {
    const resp = await fetchImpl(`${base}${MODEL_CREATIONS_PATH}`, {
      method: "POST",
      headers,
      body: JSON.stringify({
        request_id: request.requestId,
        bot_name: request.botName,
        suggested_kind: request.suggestedKind,
        suggested_name: request.suggestedName,
        modality: request.modality,
        training_method: request.trainingMethod,
        org_id: request.orgId,
      }),
    });
    const text = await resp.text();
    if (!resp.ok) {
      return {
        kind: "queued_offline",
        localModelId: fallbackId,
        detail: `Queued locally (HTTP ${resp.status}). Will retry when gateway is ready.`,
      };
    }
    const parsed = JSON.parse(text) as Record<string, unknown>;
    return {
      kind: "submitted",
      receipt: {
        creationId: String(parsed.creation_id ?? parsed.id ?? "creation-queued"),
        modelId: String(parsed.model_id ?? fallbackId),
        status: String(parsed.status ?? "queued"),
      },
    };
  } catch (err) {
    return {
      kind: "queued_offline",
      localModelId: fallbackId,
      detail: `Queued locally (${err instanceof Error ? err.message : "offline"}). Syncs when online.`,
    };
  }
}
