import type { AvatarId } from "../data/avatars";
import {
  DEFAULT_COWORKERS,
  DEFAULT_HARNESSES,
  INITIAL_SHARED_VM,
  PLUGIN_PAGE_1,
  PLUGIN_PAGE_2,
} from "../data/defaults";
import {
  BotSpawnProposal,
  buildQueuedSpecialistModelItem,
  effectiveSpawnDecision,
  SpecialistModelCreationRequest,
  toggleSpawnProposalOverride,
  TRAINING_METHOD_WSP,
} from "./botSpawner";
import {
  CloudVmView,
  CYBERSECURITY_CLOUD_BLOCKED_MSG,
  isForbiddenCloudVmModel,
  mapRemoteVmPowerState,
} from "./cloudVms";
import type { LearningObservation } from "./crossHarnessLearning";
import { updateObservationFeedback } from "./crossHarnessLearning";
import {
  BotDevicePlacement,
  createDefaultLocalMobileDevice,
  effectiveDeviceName,
  mergeWorkspaceDevices,
  resolveBotHostDevice,
  WorkspaceDevice,
} from "./devices";
import {
  BUILTIN_BOT_VOICES,
  type BotVoiceProfile,
  DEFAULT_EIGNA_GATEWAY_URL,
  DEFAULT_EIGNA_MODEL_ID,
  DEFAULT_REASONING_EFFORT,
  DEFAULT_SPEED_TIER,
  displayNameForAccount,
  EignaAccount,
  isReasoningEffort,
  isSpeedTier,
  ModelItem,
  ReasoningEffort,
  SpeedTier,
} from "./gatewayApi";
import type { KeyValueStore } from "./storage";
import type { ProviderIconVariant, ProviderId } from "./providerCatalog";
import type { RoutineReading, RoutineSummary } from "./routines";
import {
  type BrandThemePalette,
  DEFAULT_UI_FONT,
  isUiFontFamily,
  type ThemeMode,
  type UiFontFamily,
} from "../theme/tokens";
import {
  type ModelCapabilities,
  parseEignaModelCapabilities,
} from "../modelCapabilities";

export type AppRoute =
  | "home"
  | "chat"
  | "coworkers"
  | "routines"
  | "plugins"
  | "models"
  | "shared-vm"
  | "forge"
  | "settings";

export type SettingsTab =
  | "general"
  | "devices"
  | "plugins"
  | "vault"
  | "theming"
  | "voices"
  | "shared-vm"
  | "imports";

export const SETTINGS_TABS: ReadonlyArray<{ id: SettingsTab; label: string }> = [
  { id: "general", label: "General" },
  { id: "devices", label: "Devices" },
  { id: "plugins", label: "Plugins" },
  { id: "vault", label: "Vault" },
  { id: "theming", label: "Theming" },
  { id: "voices", label: "Voices" },
  { id: "shared-vm", label: "Shared VM" },
  { id: "imports", label: "Imports" },
];

/**
 * Clean bottom drawer navigation matching desktop 1:1.
 * Bots & Groups live in the primary drawer roster above (with per-Bot / per-Group Routines
 * inside each Bot or Group sheet); Plugins, Shared VM, and Imports live inside Settings.
 */
export const DRAWER_NAV_ITEMS: ReadonlyArray<{ route: AppRoute; label: string }> = [
  { route: "models", label: "Models" },
];

export type CoWorkerModelChoice =
  | { kind: "auto" }
  | { kind: "eigna"; modelId: string }
  | { kind: "markets_mcp" }
  | { kind: "harness"; harnessId: string; label: string; modelId?: string };

export type SandboxRuntimeMode = "local_free" | "eigna_cloud";

export type CloudVmPowerState =
  | "local_only"
  | "awake"
  | "sleeping"
  | "upgrade_required";

export type CloudPlanTier =
  | "free_local"
  | "pro_cloud"
  | "team_power"
  | "enterprise_swiss"
  | "unlimited";

export interface CloudQuotaSnapshot {
  plan: CloudPlanTier;
  savedCloudBots: number;
  activeCloudVms: number;
  alwaysOnVms: number;
  vmMinutesUsedThisMonth: number;
  creditBalanceCents: number;
}

export interface CloudPlanMeta {
  displayName: string;
  priceLabel: string;
  maxSavedCloudBots: number | null;
  maxActiveCloudVms: number;
  includedVmHoursPerMonth: number | null;
  idleAutoPauseMinutes: number;
  includedCreditsCents: number;
}

export function cloudPlanMeta(plan: CloudPlanTier): CloudPlanMeta {
  switch (plan) {
    case "free_local":
      return {
        displayName: "Free Local",
        priceLabel: "$0/mo",
        maxSavedCloudBots: 0,
        maxActiveCloudVms: 0,
        includedVmHoursPerMonth: 0,
        idleAutoPauseMinutes: 0,
        includedCreditsCents: 0,
      };
    case "pro_cloud":
      return {
        displayName: "Pro Cloud",
        priceLabel: "$29/mo",
        maxSavedCloudBots: 15,
        maxActiveCloudVms: 2,
        includedVmHoursPerMonth: 120,
        idleAutoPauseMinutes: 5,
        includedCreditsCents: 800,
      };
    case "team_power":
      return {
        displayName: "Team",
        priceLabel: "$99/seat/mo",
        maxSavedCloudBots: 50,
        maxActiveCloudVms: 5,
        includedVmHoursPerMonth: 500,
        idleAutoPauseMinutes: 5,
        includedCreditsCents: 2500,
      };
    case "enterprise_swiss":
      return {
        displayName: "Enterprise",
        priceLabel: "$499+/mo",
        maxSavedCloudBots: null,
        maxActiveCloudVms: 25,
        includedVmHoursPerMonth: null,
        idleAutoPauseMinutes: 5,
        includedCreditsCents: 49900,
      };
    case "unlimited":
      return {
        displayName: "Unlimited",
        priceLabel: "Unlimited",
        maxSavedCloudBots: null,
        maxActiveCloudVms: 25,
        includedVmHoursPerMonth: null,
        idleAutoPauseMinutes: 5,
        includedCreditsCents: 100000,
      };
  }
}

export const EIGNA_CLOUD_BILLING_URL = "https://app.eigna.ai/billing/cloud";

export type CloudSubscribePlan = "pro_cloud" | "team";

export function cloudSubscribeUrl(
  plan: CloudSubscribePlan | CloudPlanTier,
  source: "eigna-bots" | "eigna-bots-mobile" = "eigna-bots-mobile"
): string {
  const slug =
    plan === "team" || plan === "team_power"
      ? "team"
      : plan === "enterprise_swiss" || plan === "unlimited"
        ? "enterprise"
        : "pro_cloud";
  return `${EIGNA_CLOUD_BILLING_URL}?plan=${slug}&source=${source}`;
}

export function createDefaultCloudQuota(
  plan: CloudPlanTier = "free_local"
): CloudQuotaSnapshot {
  const meta = cloudPlanMeta(plan);
  return {
    plan,
    savedCloudBots: 0,
    activeCloudVms: 0,
    alwaysOnVms: 0,
    vmMinutesUsedThisMonth: 0,
    creditBalanceCents: meta.includedCreditsCents,
  };
}

export function applySyncedCloudPlan(
  state: AppState,
  plan: CloudPlanTier
): { nextState: AppState; unlocked: boolean } {
  const savedCloudBots = state.coworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud"
  ).length;
  const activeCloudVms = state.coworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud" && c.cloudVmState === "awake"
  ).length;
  const nextQuota =
    state.cloudQuota.plan === plan
      ? { ...state.cloudQuota, savedCloudBots, activeCloudVms }
      : {
          ...createDefaultCloudQuota(plan),
          savedCloudBots,
          activeCloudVms,
        };
  const unlocked = plan !== "free_local";
  return {
    unlocked,
    nextState: {
      ...state,
      cloudQuota: nextQuota,
      cloudUpgradeNotice: unlocked ? null : state.cloudUpgradeNotice,
    },
  };
}

export function syncCloudPlanFromSession(
  state: AppState,
  maybePlan: CloudPlanTier | null | undefined
): { nextState: AppState; unlocked: boolean; changed: boolean } {
  const effectivePlan: CloudPlanTier = maybePlan ?? "free_local";
  const changed = state.cloudQuota.plan !== effectivePlan;
  const applied = applySyncedCloudPlan(state, effectivePlan);
  return { ...applied, changed };
}

export type HandoffKind =
  | "botToBot"
  | "harnessSubAgent"
  | "botSpawned"
  | "groupCreated"
  | "policyRefused";

export type HandoffStatus = "running" | "completed" | "refused";

export interface BotHandoffEvent {
  id: string;
  fromBotId: string;
  fromBotName: string;
  toBotId: string | null;
  toName: string;
  kind: HandoffKind;
  status: HandoffStatus;
  summary: string;
  targetConversationId?: string | null;
  targetGroupId?: string | null;
}

export interface BotGroup {
  id: string;
  name: string;
  memberBotIds: string[];
  pinned: boolean;
  createdAt: string;
  activeConversationId?: string | null;
}

export interface CoWorker {
  id: string;
  name: string;
  role: string;
  summary: string;
  outfitId: AvatarId;
  customAvatarB64?: string | null;
  systemPrompt: string;
  modelChoice: CoWorkerModelChoice;
  reasoningEffort: ReasoningEffort;
  speedTier?: SpeedTier;
  runtimeMode: SandboxRuntimeMode;
  cloudVmState: CloudVmPowerState;
  hostDeviceId?: string | null;
  isOrchestrator?: boolean;
  pinned?: boolean;
  voiceId?: string | null;
  inheritHostSkills?: boolean;
}

export const DEFAULT_BOT_VOICE_ID = "eigna-aria";

export function displayVoiceLabelForBot(voiceId?: string | null): string {
  const clean = voiceId?.trim() || DEFAULT_BOT_VOICE_ID;
  if (clean === "eigna-aria") return "Aria";
  if (clean === "eigna-atlas") return "Atlas";
  const parts = clean.split("-").filter(Boolean);
  if (parts.length >= 2) {
    const candidate = parts[parts.length - 2];
    if (candidate && candidate !== "org") {
      return candidate.charAt(0).toUpperCase() + candidate.slice(1);
    }
  }
  return "Custom";
}

export interface ConversationSummary {
  id: string;
  title: string;
  coworkerId: string;
  preview: string;
  updatedAt: string;
  hasUnread: boolean;
  engineAccountId?: string;
  modelOverride?: string;
  groupId?: string | null;
}

export type AssetSkeletonKind = "video" | "image" | "audio";

export interface GeneratedMediaAttachment {
  kind: "video" | "image";
  uri: string;
  posterUri?: string | null;
  size: string;
  seconds?: number;
  prompt?: string;
  modelId: string;
}

export interface ActiveMediaGeneration {
  conversationId: string;
  skeletonKind: AssetSkeletonKind;
  mode?: "video" | "motion" | "swap" | "image" | null;
  size: string;
  seconds?: number;
  modelId: string;
  modelLabel: string;
}

export const MAX_REPLY_PREVIEW_CHARS = 140;

export interface ReplyQuote {
  messageId: string;
  senderLabel: string;
  preview: string;
}

export interface ChatMessage {
  id: string;
  role: "user" | "assistant";
  content: string;
  timestamp: string;
  engineLabel?: string;
  routingReceipt?: string;
  reasoningContent?: string | null;
  handoffs?: BotHandoffEvent[];
  senderBotId?: string;
  generatedMedia?: GeneratedMediaAttachment | null;
  attachedImageUris?: string[];
  replyTo?: ReplyQuote;
}

export interface ApprovalItem {
  id: string;
  coworkerId: string;
  conversationId: string;
  title: string;
  detail: string;
  status: "pending" | "approved" | "held";
}

export interface PluginApp {
  slug: string;
  name: string;
  description: string;
  category: "developer" | "productivity" | "communication" | "finance";
  enabled: boolean;
  connected?: boolean;
  toolCount?: number;
  accountLabel?: string;
  authSource?: "eigna_oauth" | "manual_token" | "manual_pkce" | string;
  accessToken?: string | null;
  refreshToken?: string | null;
  expiresAtEpochSecs?: number | null;
  scope?: string | null;
}

export interface HarnessItem {
  id: string;
  name: string;
  detail: string;
  endpoint: string;
  status: "connected" | "ready" | "available";
  kind: ProviderIconVariant;
  providerId?: ProviderId;
  discoveredModels?: string[];
  selectedModel?: string;
}

export interface SharedVmState {
  uri: string;
  powerState: "running" | "stopped";
  backend: string;
  containerName: string;
  containerId: string;
  uptime: string;
  detail: string;
  lastCheckOutput: string | null;
  events: string[];
}

export type SignInUiState =
  | { kind: "idle" }
  | { kind: "starting" }
  | { kind: "waiting"; handoffId: string; authorizationUrl: string; detail: string }
  | { kind: "not_approved"; code: string; message: string }
  | { kind: "error"; message: string };

export interface AppState {
  route: AppRoute;
  settingsTab: SettingsTab;
  themeMode: ThemeMode;
  uiFont: UiFontFamily;
  drawerOpen: boolean;
  companySwitcherOpen: boolean;
  userMenuOpen: boolean;
  hqApproved: boolean;
  sessionExpired: boolean;
  offlineCachedEntitlement: boolean;
  account: EignaAccount | null;
  sessionCookie: string | null;
  apiKey: string | null;
  gatewayUrl: string;
  signInState: SignInUiState;
  eignaOnlyMode: boolean;
  autoRouterEnabled: boolean;
  coworkers: CoWorker[];
  selectedCoworkerId: string;
  conversations: ConversationSummary[];
  selectedConversationId: string;
  messagesByConversation: Record<string, ChatMessage[]>;
  approvals: ApprovalItem[];
  models: ModelItem[];
  selectedModelId: string;
  warmingModelId: string | null;
  plugins: PluginApp[];
  pluginsPageLoaded: number;
  pluginCategoryFilter: string;
  harnesses: HarnessItem[];
  routines: RoutineSummary[];
  routineReading: RoutineReading | null;
  sharedVm: SharedVmState;
  cloudQuota: CloudQuotaSnapshot;
  cloudUpgradeNotice: string | null;
  thinking: boolean;
  mediaGenProgress: string | null;
  activeMediaGen: ActiveMediaGeneration | null;
  statusBanner: string | null;
  helpfulMessageIds: string[];
  searchQuery: string;
  spawnProposals: BotSpawnProposal[];
  learnFromExternalHarnesses: boolean;
  learningObservations: LearningObservation[];
  syncingLearningBucket: boolean;
  currentDevice: WorkspaceDevice;
  workspaceDevices: WorkspaceDevice[];
  syncingDevices: boolean;
  lastDeviceSyncDetail: string | null;
  groups: BotGroup[];
  activeGroupId: string | null;
  botSyncRevision: number;
  syncingBots: boolean;
  lastBotSyncAt: string | null;
  deletedBotIds: string[];
  deletedGroupIds: string[];
  deletedRoutineIds: string[];
  cloudVmsByBotId: Record<string, CloudVmView>;
  hideOrchestratorBot: boolean;
  orgBrandTheme: BrandThemePalette | null;
  orgThemeOrgId: string | null;
  applyOrgBrandTheme: boolean;
  botVoices: BotVoiceProfile[];
  userVaultSecrets: Record<string, string>;
  forgePresetModelId: string | null;
  lastSeenFeatureModalVersion: string | null;
}

export function isWorkspaceUnlocked(
  state: Pick<AppState, "hqApproved" | "sessionExpired" | "account" | "sessionCookie">
): boolean {
  return (
    state.hqApproved &&
    !state.sessionExpired &&
    Boolean(state.account?.approved) &&
    Boolean(state.sessionCookie?.trim())
  );
}

export function markSessionExpired(state: AppState): AppState {
  return {
    ...state,
    hqApproved: false,
    sessionExpired: true,
    sessionCookie: null,
    offlineCachedEntitlement: false,
    drawerOpen: false,
    companySwitcherOpen: false,
    userMenuOpen: false,
    thinking: false,
    mediaGenProgress: null,
    activeMediaGen: null,
    statusBanner: null,
  };
}

export function createInitialAppState(): AppState {
  const initialCoworkers = DEFAULT_COWORKERS.map((c) => ({ ...c }));
  const currentDevice = createDefaultLocalMobileDevice({
    hostedBotIds: initialCoworkers
      .filter((c) => c.runtimeMode === "local_free")
      .map((c) => c.id),
  });
  const initialConv: ConversationSummary = {
    id: "conv-1",
    title: "New conversation",
    coworkerId: "cw-general",
    preview: "Ready when you are.",
    updatedAt: "Now",
    hasUnread: false,
  };

  return {
    route: "home",
    settingsTab: "general",
    themeMode: "light",
    uiFont: DEFAULT_UI_FONT,
    drawerOpen: false,
    companySwitcherOpen: false,
    userMenuOpen: false,
    hqApproved: false,
    sessionExpired: false,
    offlineCachedEntitlement: false,
    account: null,
    sessionCookie: null,
    apiKey: null,
    gatewayUrl: DEFAULT_EIGNA_GATEWAY_URL,
    signInState: { kind: "idle" },
    eignaOnlyMode: false,
    autoRouterEnabled: true,
    coworkers: initialCoworkers,
    selectedCoworkerId: "cw-general",
    conversations: [initialConv],
    selectedConversationId: initialConv.id,
    messagesByConversation: { [initialConv.id]: [] },
    approvals: [],
    models: [],
    selectedModelId: DEFAULT_EIGNA_MODEL_ID,
    warmingModelId: null,
    plugins: PLUGIN_PAGE_1.map((p) => ({ ...p })),
    pluginsPageLoaded: 1,
    pluginCategoryFilter: "",
    harnesses: DEFAULT_HARNESSES.map((h) => ({ ...h })),
    routines: [],
    routineReading: null,
    sharedVm: { ...INITIAL_SHARED_VM, events: [...INITIAL_SHARED_VM.events] },
    cloudQuota: createDefaultCloudQuota("free_local"),
    cloudUpgradeNotice: null,
    thinking: false,
    mediaGenProgress: null,
    activeMediaGen: null,
    statusBanner: null,
    helpfulMessageIds: [],
    searchQuery: "",
    spawnProposals: [],
    learnFromExternalHarnesses: false,
    learningObservations: [],
    syncingLearningBucket: false,
    currentDevice,
    workspaceDevices: [currentDevice],
    syncingDevices: false,
    lastDeviceSyncDetail: null,
    groups: [],
    activeGroupId: null,
    botSyncRevision: 0,
    syncingBots: false,
    lastBotSyncAt: null,
    deletedBotIds: [],
    deletedGroupIds: [],
    deletedRoutineIds: [],
    cloudVmsByBotId: {},
    hideOrchestratorBot: false,
    orgBrandTheme: null,
    orgThemeOrgId: null,
    applyOrgBrandTheme: true,
    botVoices: BUILTIN_BOT_VOICES.map((v) => ({ ...v })),
    userVaultSecrets: {},
    forgePresetModelId: null,
    lastSeenFeatureModalVersion: null,
  };
}

export function compactReceiptLabel(raw: string): string | null {
  const lower = raw.toLowerCase();
  if (lower.includes("blocked")) return "Blocked · Private";
  if (lower.includes("redacted")) return "Shielded · Redacted";
  if (lower.includes("markets")) return "Private · Markets";
  if (lower.includes("eigna-only") || lower.includes("local") || lower.includes("0 bytes")) {
    return null;
  }
  const parts = raw.split(" · ");
  if (parts.length >= 2) {
    const tail = parts[parts.length - 1].trim();
    if (tail && tail.length <= 20) {
      return `Shielded · ${tail}`;
    }
  }
  return "Shielded";
}

export function initialsForName(name: string): string {
  const parts = name
    .trim()
    .split(/\s+/)
    .filter((p) => p.length > 0);
  if (parts.length === 0) return "E";
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}

export function pendingApprovalsForConversation(
  state: AppState,
  conversationId: string
): ApprovalItem[] {
  return state.approvals.filter(
    (item) => item.status === "pending" && item.conversationId === conversationId
  );
}

export function totalAttentionCount(state: AppState): number {
  const unread = state.conversations.filter((c) => c.hasUnread).length;
  const pending = state.approvals.filter((a) => a.status === "pending").length;
  return unread + pending;
}

export function isTestVmEnabled(state: AppState): boolean {
  return state.cloudQuota.plan !== "free_local";
}

export function clearMediaGenState(state: AppState): AppState {
  return {
    ...state,
    thinking: false,
    mediaGenProgress: null,
    activeMediaGen: null,
  };
}

export function assetSkeletonKindFor(
  mode: "video" | "motion" | "swap" | "image" | null,
  voiceOrAudio: boolean
): AssetSkeletonKind | null {
  if (mode === "video" || mode === "motion" || mode === "swap") {
    return "video";
  }
  if (mode === "image") {
    return "image";
  }
  return voiceOrAudio ? "audio" : null;
}

function parseDimensions(size: string): { w: number; h: number } | null {
  const clean = size.trim().toLowerCase();
  const sep = clean.includes("x") ? "x" : clean.includes(":") ? ":" : null;
  if (!sep) return null;
  const [wRaw, hRaw] = clean.split(sep);
  const w = Number.parseInt(wRaw ?? "", 10);
  const h = Number.parseInt(hRaw ?? "", 10);
  if (!Number.isFinite(w) || !Number.isFinite(h) || w <= 0 || h <= 0) {
    return null;
  }
  return { w, h };
}

export function mediaSkeletonDimensions(
  kind: AssetSkeletonKind,
  size: string
): { width: number; height: number } {
  const parsed = parseDimensions(size);
  if (kind === "video") {
    if (parsed && parsed.h > parsed.w) return { width: 200, height: 355 };
    if (parsed && parsed.w > parsed.h) return { width: 320, height: 180 };
    return { width: 240, height: 240 };
  }
  if (kind === "image") {
    if (parsed && parsed.h > parsed.w) return { width: 220, height: 294 };
    if (parsed && parsed.w > parsed.h) return { width: 320, height: 212 };
    return { width: 260, height: 260 };
  }
  return { width: 320, height: 96 };
}

export function inlineVideoDimensions(size: string): { width: number; height: number } {
  const parsed = parseDimensions(size);
  if (parsed && parsed.h > parsed.w) return { width: 220, height: 390 };
  if (parsed && parsed.w > parsed.h) return { width: 340, height: 192 };
  return { width: 260, height: 260 };
}

export function parseProgressPercent(progress?: string | null): number | null {
  if (!progress) return null;
  const match = progress.match(/(\d{1,3})\s*%/);
  if (!match) return null;
  const n = Number.parseInt(match[1], 10);
  if (!Number.isFinite(n)) return null;
  return Math.max(0, Math.min(100, n));
}

export function skeletonStatusLabel(active: ActiveMediaGeneration): string {
  if (active.skeletonKind === "audio") return "Generating audio...";
  if (active.skeletonKind === "image") return "Generating image...";
  if (active.mode === "motion") return "Transferring motion...";
  if (active.mode === "swap") return "Swapping character...";
  const aspect =
    active.size === "480x832"
      ? "9:16"
      : active.size === "832x480"
        ? "16:9"
        : active.size === "1280x720"
          ? "720p"
          : active.size === "720x1280"
            ? "720p 9:16"
            : active.size;
  return active.seconds
    ? `Generating ${aspect} · ${active.seconds}s video...`
    : `Generating ${aspect} video...`;
}

export function generatedMediaBadgeLabel(asset: GeneratedMediaAttachment): string {
  if (asset.kind === "image") {
    return `IMAGE · ${asset.size}`;
  }
  const aspect =
    asset.size === "480x832"
      ? "9:16"
      : asset.size === "832x480"
        ? "16:9"
        : asset.size === "1280x720"
          ? "720p"
          : asset.size === "720x1280"
            ? "720p 9:16"
            : asset.size;
  return asset.seconds ? `VIDEO · ${aspect} · ${asset.seconds}s` : `VIDEO · ${aspect}`;
}

export function selectConversation(state: AppState, conversationId: string): AppState {
  const conv = state.conversations.find((c) => c.id === conversationId);
  if (!conv) return state;
  return {
    ...state,
    route: "chat",
    drawerOpen: false,
    activeGroupId: conv.groupId ?? null,
    selectedConversationId: conv.id,
    selectedCoworkerId: conv.coworkerId,
    mediaGenProgress: null,
    activeMediaGen: null,
    conversations: state.conversations.map((c) =>
      c.id === conversationId ? { ...c, hasUnread: false } : c
    ),
  };
}

export function markConversationUnread(state: AppState, conversationId: string): AppState {
  return {
    ...state,
    conversations: state.conversations.map((c) =>
      c.id === conversationId ? { ...c, hasUnread: true } : c
    ),
  };
}

export function decideInlineApproval(
  state: AppState,
  approvalId: string,
  approve: boolean
): AppState {
  const target = state.approvals.find((a) => a.id === approvalId);
  if (!target) return state;
  const nextStatus = approve ? "approved" : "held";
  return {
    ...state,
    approvals: state.approvals.map((a) =>
      a.id === approvalId ? { ...a, status: nextStatus } : a
    ),
    statusBanner: approve ? `Approved: ${target.title}` : `Held: ${target.title}`,
  };
}

export function startNewConversation(state: AppState, coworkerId?: string): AppState {
  const cwId = coworkerId ?? state.selectedCoworkerId;
  const id = `conv-${Date.now()}-${state.conversations.length + 1}`;
  const conv: ConversationSummary = {
    id,
    title: "New conversation",
    coworkerId: cwId,
    preview: "Ready when you are.",
    updatedAt: "Now",
    hasUnread: false,
  };
  return {
    ...state,
    route: "chat",
    drawerOpen: false,
    selectedCoworkerId: cwId,
    selectedConversationId: id,
    mediaGenProgress: null,
    activeMediaGen: null,
    conversations: [conv, ...state.conversations],
    messagesByConversation: {
      ...state.messagesByConversation,
      [id]: [],
    },
  };
}

export function appendMessageToConversation(
  state: AppState,
  conversationId: string,
  message: ChatMessage
): AppState {
  const existing = state.messagesByConversation[conversationId] ?? [];
  const nextMessages = [...existing, message];
  const isFirstUser = existing.length === 0 && message.role === "user";
  const isActiveViewing =
    state.route === "chat" && state.selectedConversationId === conversationId;

  const conversations = state.conversations.map((conv) => {
    if (conv.id !== conversationId) return conv;
    const oneLine = message.content.replace(/\s+/g, " ").trim();
    const title =
      isFirstUser || (conv.title === "New conversation" && message.role === "user")
        ? oneLine.slice(0, 56)
        : conv.title;
    return {
      ...conv,
      title,
      preview: oneLine.slice(0, 96),
      updatedAt: "Now",
      hasUnread:
        message.role === "assistant" && !isActiveViewing ? true : conv.hasUnread,
    };
  });

  return {
    ...state,
    conversations,
    messagesByConversation: {
      ...state.messagesByConversation,
      [conversationId]: nextMessages,
    },
  };
}

function labelForModelChoice(
  state: AppState,
  choice: CoWorkerModelChoice
): string {
  switch (choice.kind) {
    case "auto": {
      const m =
        state.models.find((item) => item.id === state.selectedModelId) ??
        state.models[0];
      return m ? m.name : "Eigna Base";
    }
    case "markets_mcp":
      return "Edel Markets MCP";
    case "harness":
      return choice.modelId ?? choice.label;
    case "eigna": {
      const targetModelId = choice.modelId;
      const m = state.models.find((item) => item.id === targetModelId);
      return m
        ? m.name
        : targetModelId === DEFAULT_EIGNA_MODEL_ID
          ? "Eigna Base"
          : targetModelId;
    }
  }
}

function harnessKindForModelChoice(
  state: AppState,
  choice: CoWorkerModelChoice
): HarnessItem["kind"] {
  switch (choice.kind) {
    case "auto":
    case "eigna":
      return "eigna";
    case "markets_mcp":
      return "mcp";
    case "harness": {
      const targetId = choice.harnessId;
      const matched = state.harnesses.find((h) => h.id === targetId);
      if (matched) return matched.kind;
      const hint = `${targetId} ${choice.label}`.toLowerCase();
      if (hint.includes("openai") || hint.includes("codex")) return "burst";
      if (hint.includes("anthropic") || hint.includes("claude")) return "bars";
      if (
        hint.includes("gemini") ||
        hint.includes("antigravity") ||
        hint.includes("agy")
      ) {
        return "star";
      }
      if (hint.includes("openrouter")) return "routes";
      if (hint.includes("ollama")) return "local";
      if (hint.includes("lmstudio")) return "studio";
      if (
        hint.includes("opencode") ||
        hint.includes("cursor") ||
        hint.includes("relay")
      ) {
        return "relay";
      }
      return "custom";
    }
  }
}

export function effectiveModelLabelForCoworker(
  state: AppState,
  coworkerId: string
): string {
  const cw = state.coworkers.find((c) => c.id === coworkerId);
  if (!cw) return "Eigna Base";
  return labelForModelChoice(state, cw.modelChoice);
}

export function coworkerUsesEignaModel(state: AppState, coworkerId: string): boolean {
  const cw = state.coworkers.find((c) => c.id === coworkerId);
  if (!cw) return true;
  return cw.modelChoice.kind !== "harness";
}

export function resolvedHarnessKindForCoworker(
  state: AppState,
  coworkerId: string
): HarnessItem["kind"] {
  const cw = state.coworkers.find((c) => c.id === coworkerId);
  if (!cw) return "eigna";
  return harnessKindForModelChoice(state, cw.modelChoice);
}

/**
 * Single source of truth for the effective engine and model binding of a conversation.
 * Uses the conversation override pair whenever set, falling back to the Bot default
 * binding ONLY when the conversation has no override.
 */
export function effectiveBindingForConversation(
  state: AppState,
  conversationId: string
): {
  engineAccountId?: string;
  modelOverride?: string;
  choice: CoWorkerModelChoice;
} {
  const conv = state.conversations.find((c) => c.id === conversationId);
  if (
    conv &&
    (conv.engineAccountId !== undefined || conv.modelOverride !== undefined)
  ) {
    let choice: CoWorkerModelChoice;
    if (conv.engineAccountId === "h-markets-mcp") {
      choice = { kind: "markets_mcp" };
    } else if (
      conv.engineAccountId &&
      conv.engineAccountId !== "h-eigna-gateway"
    ) {
      const matched = state.harnesses.find((h) => h.id === conv.engineAccountId);
      choice = {
        kind: "harness",
        harnessId: conv.engineAccountId,
        label: matched?.name ?? conv.engineAccountId,
        modelId: conv.modelOverride,
      };
    } else if (conv.modelOverride === "auto") {
      choice = { kind: "auto" };
    } else {
      choice = {
        kind: "eigna",
        modelId:
          conv.modelOverride ?? state.selectedModelId ?? DEFAULT_EIGNA_MODEL_ID,
      };
    }
    return {
      engineAccountId: conv.engineAccountId,
      modelOverride: conv.modelOverride,
      choice,
    };
  }

  const cwId = conv?.coworkerId ?? state.selectedCoworkerId;
  const cw = state.coworkers.find((c) => c.id === cwId);
  const choice: CoWorkerModelChoice = cw?.modelChoice ?? {
    kind: "eigna",
    modelId: DEFAULT_EIGNA_MODEL_ID,
  };
  if (choice.kind === "harness") {
    return {
      engineAccountId: choice.harnessId,
      modelOverride: choice.modelId,
      choice,
    };
  }
  if (choice.kind === "markets_mcp") {
    return { engineAccountId: "h-markets-mcp", modelOverride: undefined, choice };
  }
  if (choice.kind === "eigna") {
    return {
      engineAccountId: "h-eigna-gateway",
      modelOverride: choice.modelId,
      choice,
    };
  }
  return { engineAccountId: undefined, modelOverride: undefined, choice };
}

/**
 * Updates ONLY the target conversation engine and model override without mutating
 * the shared Bot default binding or any sibling conversations.
 */
export function setConversationEngine(
  state: AppState,
  conversationId: string,
  engineAccountId?: string,
  modelOverride?: string
): AppState {
  return {
    ...state,
    conversations: state.conversations.map((c) =>
      c.id === conversationId
        ? { ...c, engineAccountId, modelOverride }
        : c
    ),
  };
}

export function setConversationModelChoice(
  state: AppState,
  conversationId: string,
  choice: CoWorkerModelChoice
): AppState {
  if (choice.kind === "harness") {
    return setConversationEngine(
      state,
      conversationId,
      choice.harnessId,
      choice.modelId
    );
  }
  if (choice.kind === "markets_mcp") {
    return setConversationEngine(state, conversationId, "h-markets-mcp", undefined);
  }
  if (choice.kind === "auto") {
    return setConversationEngine(state, conversationId, undefined, "auto");
  }
  return setConversationEngine(
    state,
    conversationId,
    "h-eigna-gateway",
    choice.modelId
  );
}

export function effectiveModelLabelForConversation(
  state: AppState,
  conversationId: string
): string {
  return labelForModelChoice(
    state,
    effectiveBindingForConversation(state, conversationId).choice
  );
}

export function resolvedHarnessKindForConversation(
  state: AppState,
  conversationId: string
): HarnessItem["kind"] {
  return harnessKindForModelChoice(
    state,
    effectiveBindingForConversation(state, conversationId).choice
  );
}

export function conversationUsesEignaModel(
  state: AppState,
  conversationId: string
): boolean {
  return (
    effectiveBindingForConversation(state, conversationId).choice.kind !==
    "harness"
  );
}

export function reasoningEffortForCoworker(
  state: AppState,
  coworkerId: string
): ReasoningEffort {
  const cw = state.coworkers.find((c) => c.id === coworkerId);
  const raw = cw?.reasoningEffort ?? DEFAULT_REASONING_EFFORT;
  return raw === "none" ? "low" : raw;
}

export function setCoworkerReasoningEffort(
  state: AppState,
  coworkerId: string,
  effort: ReasoningEffort
): AppState {
  const effective: ReasoningEffort = effort === "none" ? "low" : effort;
  return {
    ...state,
    coworkers: state.coworkers.map((c) =>
      c.id === coworkerId ? { ...c, reasoningEffort: effective } : c
    ),
  };
}

export function speedTierForCoworker(
  state: AppState,
  coworkerId: string
): SpeedTier {
  const cw = state.coworkers.find((c) => c.id === coworkerId);
  return cw?.speedTier ?? DEFAULT_SPEED_TIER;
}

export function setCoworkerSpeedTier(
  state: AppState,
  coworkerId: string,
  speedTier: SpeedTier
): AppState {
  return {
    ...state,
    coworkers: state.coworkers.map((c) =>
      c.id === coworkerId ? { ...c, speedTier } : c
    ),
  };
}

export interface PersistedCoWorkerPref {
  modelChoice?: CoWorkerModelChoice;
  reasoningEffort?: ReasoningEffort;
  speedTier?: SpeedTier;
  hostDeviceId?: string | null;
  outfitId?: AvatarId;
  customAvatarB64?: string | null;
  voiceId?: string | null;
  inheritHostSkills?: boolean;
}

const COWORKER_PREFS_KEY = "coworker_llm_prefs_v1";
const UI_FONT_PREF_KEY = "ui_font_pref_v1";
const HIDE_ORCHESTRATOR_PREF_KEY = "hide_orchestrator_bot_v1";
const APPLY_ORG_BRAND_THEME_KEY = "apply_org_brand_theme_v1";
const USER_VAULT_SECRETS_KEY = "user_vault_secrets_v1";
const LAST_SEEN_FEATURE_MODAL_KEY = "last_seen_feature_modal_version_v1";

export async function saveHideOrchestratorBot(
  store: KeyValueStore,
  hide: boolean
): Promise<void> {
  await store.setItem(HIDE_ORCHESTRATOR_PREF_KEY, hide ? "1" : "0");
}

export async function loadHideOrchestratorBot(
  store: KeyValueStore
): Promise<boolean> {
  const raw = await store.getItem(HIDE_ORCHESTRATOR_PREF_KEY);
  return raw === "1" || raw === "true";
}

export async function saveApplyOrgBrandTheme(
  store: KeyValueStore,
  apply: boolean
): Promise<void> {
  await store.setItem(APPLY_ORG_BRAND_THEME_KEY, apply ? "1" : "0");
}

export async function loadApplyOrgBrandTheme(
  store: KeyValueStore
): Promise<boolean> {
  const raw = await store.getItem(APPLY_ORG_BRAND_THEME_KEY);
  if (raw === null) return true;
  return raw !== "0" && raw !== "false";
}

export async function saveUserVaultSecrets(
  store: KeyValueStore,
  secrets: Record<string, string>
): Promise<void> {
  await store.setItem(USER_VAULT_SECRETS_KEY, JSON.stringify(secrets));
}

export async function loadUserVaultSecrets(
  store: KeyValueStore
): Promise<Record<string, string>> {
  const raw = await store.getItem(USER_VAULT_SECRETS_KEY);
  if (!raw) return {};
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const out: Record<string, string> = {};
    for (const [k, v] of Object.entries(parsed as Record<string, unknown>)) {
      if (typeof v === "string" && k.trim()) {
        out[k] = v;
      }
    }
    return out;
  } catch {
    return {};
  }
}

export async function saveLastSeenFeatureModalVersion(
  store: KeyValueStore,
  version: string
): Promise<void> {
  await store.setItem(LAST_SEEN_FEATURE_MODAL_KEY, version.trim());
}

export async function loadLastSeenFeatureModalVersion(
  store: KeyValueStore
): Promise<string | null> {
  const raw = await store.getItem(LAST_SEEN_FEATURE_MODAL_KEY);
  const trimmed = raw?.trim() ?? "";
  return trimmed.length > 0 ? trimmed : null;
}

export async function saveUiFontPreference(
  store: KeyValueStore,
  font: UiFontFamily
): Promise<void> {
  await store.setItem(UI_FONT_PREF_KEY, font);
}

export async function loadUiFontPreference(
  store: KeyValueStore
): Promise<UiFontFamily> {
  const raw = await store.getItem(UI_FONT_PREF_KEY);
  if (!raw) return DEFAULT_UI_FONT;
  const trimmed = raw.trim();
  return isUiFontFamily(trimmed) ? trimmed : DEFAULT_UI_FONT;
}

export async function saveCoworkerPreferences(
  store: KeyValueStore,
  coworkers: readonly CoWorker[]
): Promise<void> {
  const map: Record<string, PersistedCoWorkerPref> = {};
  for (const cw of coworkers) {
    map[cw.id] = {
      modelChoice: cw.modelChoice,
      reasoningEffort: cw.reasoningEffort,
      speedTier: cw.speedTier ?? DEFAULT_SPEED_TIER,
      hostDeviceId: cw.hostDeviceId ?? null,
      outfitId: cw.outfitId,
      customAvatarB64: cw.customAvatarB64 ?? null,
      voiceId: cw.voiceId ?? null,
      inheritHostSkills: cw.inheritHostSkills ?? true,
    };
  }
  await store.setItem(COWORKER_PREFS_KEY, JSON.stringify(map));
}

export async function loadCoworkerPreferences(
  store: KeyValueStore
): Promise<Record<string, PersistedCoWorkerPref>> {
  const raw = await store.getItem(COWORKER_PREFS_KEY);
  if (!raw) return {};
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== "object") return {};
    return parsed as Record<string, PersistedCoWorkerPref>;
  } catch {
    return {};
  }
}

export function applyCoworkerPreferences(
  state: AppState,
  prefs: Record<string, PersistedCoWorkerPref>
): AppState {
  return {
    ...state,
    coworkers: state.coworkers.map((cw) => {
      const saved = prefs[cw.id];
      if (!saved) return cw;
      const effort: ReasoningEffort = isReasoningEffort(saved.reasoningEffort)
        ? saved.reasoningEffort === "none"
          ? "low"
          : saved.reasoningEffort
        : cw.reasoningEffort;
      const speedTier: SpeedTier = isSpeedTier(saved.speedTier)
        ? saved.speedTier
        : (cw.speedTier ?? DEFAULT_SPEED_TIER);
      return {
        ...cw,
        modelChoice: saved.modelChoice ?? cw.modelChoice,
        reasoningEffort: effort,
        speedTier,
        hostDeviceId:
          saved.hostDeviceId !== undefined ? saved.hostDeviceId : cw.hostDeviceId,
        outfitId: saved.outfitId ?? cw.outfitId,
        customAvatarB64:
          saved.customAvatarB64 !== undefined
            ? saved.customAvatarB64
            : cw.customAvatarB64,
        voiceId: saved.voiceId !== undefined ? saved.voiceId : cw.voiceId,
        inheritHostSkills:
          saved.inheritHostSkills !== undefined
            ? saved.inheritHostSkills
            : cw.inheritHostSkills,
      };
    }),
  };
}

export function loadMorePlugins(state: AppState): AppState {
  if (state.pluginsPageLoaded >= 2) return state;
  const existingSlugs = new Set(state.plugins.map((p) => p.slug));
  const additions = PLUGIN_PAGE_2.filter((p) => !existingSlugs.has(p.slug)).map((p) => ({
    ...p,
  }));
  return {
    ...state,
    plugins: [...state.plugins, ...additions],
    pluginsPageLoaded: 2,
    statusBanner: `Loaded ${additions.length} more plugins.`,
  };
}

export function createForgedCoworker(
  state: AppState,
  input: {
    name: string;
    role: string;
    instructions: string;
    outfitId: AvatarId;
    customAvatarB64?: string | null;
    voiceId?: string | null;
    inheritHostSkills?: boolean;
    modelChoice: CoWorkerModelChoice;
    hostDeviceId?: string | null;
  }
): { nextState: AppState; coworker: CoWorker } {
  const id = `cw-forged-${state.coworkers.length + 1}`;
  const cleanName = input.name.trim() || "Workspace Bot";
  const cleanRole = input.role.trim() || "Assistant";
  const cleanPrompt =
    input.instructions.trim() ||
    `You are ${cleanName}, focused on ${cleanRole}. Be concise and direct.`;
  const summary =
    cleanPrompt.length <= 42 ? cleanPrompt : `${cleanRole} specialist.`;
  const cleanCustomAvatar = input.customAvatarB64?.trim() || null;
  const cleanVoiceId = input.voiceId?.trim() || DEFAULT_BOT_VOICE_ID;

  const coworker: CoWorker = {
    id,
    name: cleanName,
    role: cleanRole,
    summary,
    outfitId: input.outfitId,
    customAvatarB64: cleanCustomAvatar,
    systemPrompt: cleanPrompt,
    modelChoice: input.modelChoice,
    reasoningEffort: DEFAULT_REASONING_EFFORT,
    runtimeMode: "local_free",
    cloudVmState: "local_only",
    hostDeviceId: input.hostDeviceId ?? state.currentDevice.deviceId,
    isOrchestrator: false,
    pinned: true,
    voiceId: cleanVoiceId,
    inheritHostSkills: input.inheritHostSkills ?? true,
  };

  const nextCoworkers = [...state.coworkers, coworker];
  const withCw = refreshLocalDeviceBots({
    ...state,
    coworkers: nextCoworkers,
    forgePresetModelId: null,
    statusBanner: `Created ${cleanName}.`,
  });
  return {
    nextState: startNewConversation(withCw, coworker.id),
    coworker,
  };
}

export function coworkerCloudStatusChip(
  state: AppState,
  coworkerId: string
): { state: CloudVmPowerState; label: string } {
  const cw = state.coworkers.find((c) => c.id === coworkerId);
  if (!cw || cw.runtimeMode === "local_free") {
    return { state: "local_only", label: "Local" };
  }
  if (state.cloudQuota.plan === "free_local") {
    return { state: "upgrade_required", label: "Upgrade for Cloud" };
  }
  if (cw.cloudVmState === "awake") {
    return { state: "awake", label: "Cloud · Awake" };
  }
  return { state: "sleeping", label: "Cloud · Sleeping" };
}

/**
 * Formats the live runtime placement badge across Bots list and Chat header:
 * Cloud VM Awake, Cloud VM Asleep, Upgrade for Cloud, peer device name, or This device.
 */
export function botPlacementDisplayLabel(
  state: AppState,
  coworkerId: string
): {
  label: string;
  online: boolean;
  isCloudVm: boolean;
  cloudState: CloudVmPowerState;
  isCurrentDevice: boolean;
} {
  const placement = botDevicePlacement(state, coworkerId);
  const chip = coworkerCloudStatusChip(state, coworkerId);
  if (placement.isCloudVm) {
    if (chip.state === "upgrade_required") {
      return {
        label: "Upgrade for Cloud",
        online: false,
        isCloudVm: true,
        cloudState: "upgrade_required",
        isCurrentDevice: false,
      };
    }
    const isAwake = chip.state === "awake";
    return {
      label: isAwake ? "Eigna Cloud · Awake" : "Eigna Cloud · Asleep",
      online: isAwake,
      isCloudVm: true,
      cloudState: isAwake ? "awake" : "sleeping",
      isCurrentDevice: false,
    };
  }
  if (placement.isCurrentDevice) {
    return {
      label: "This device",
      online: true,
      isCloudVm: false,
      cloudState: "local_only",
      isCurrentDevice: true,
    };
  }
  return {
    label: placement.label,
    online: placement.online,
    isCloudVm: false,
    cloudState: "local_only",
    isCurrentDevice: false,
  };
}

/**
 * Applies live `/v1/cloud-vms` status rows onto `AppState`, updating per-Bot power states
 * (`awake` / `sleeping`) and active Cloud VM quota counters cleanly.
 */
export function applySyncedCloudVms(
  state: AppState,
  vms: readonly CloudVmView[]
): AppState {
  const nextMap: Record<string, CloudVmView> = {};
  for (const vm of vms) {
    if (vm.bot_id) {
      nextMap[vm.bot_id] = vm;
    }
  }
  const nextCoworkers: CoWorker[] = state.coworkers.map((cw) => {
    const liveVm = nextMap[cw.id];
    if (liveVm) {
      const nextPower = mapRemoteVmPowerState(liveVm.power_state);
      if (cw.runtimeMode === "eigna_cloud") {
        return cw.cloudVmState === nextPower ? cw : { ...cw, cloudVmState: nextPower };
      }
      return cw;
    }
    if (cw.runtimeMode === "eigna_cloud" && cw.cloudVmState === "awake") {
      return { ...cw, cloudVmState: "sleeping" };
    }
    return cw;
  });
  const savedCloudBots = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud"
  ).length;
  const activeCloudVms = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud" && c.cloudVmState === "awake"
  ).length;
  return {
    ...state,
    coworkers: nextCoworkers,
    cloudVmsByBotId: nextMap,
    cloudQuota: {
      ...state.cloudQuota,
      savedCloudBots,
      activeCloudVms,
    },
  };
}

/**
 * Applies a single updated `CloudVmView` (after wake, pause, provision, screen, or terminal)
 * directly onto `AppState`.
 */
export function applySingleCloudVmView(
  state: AppState,
  vm: CloudVmView
): AppState {
  const nextPower = mapRemoteVmPowerState(vm.power_state);
  const nextMap: Record<string, CloudVmView> = {
    ...state.cloudVmsByBotId,
    [vm.bot_id]: vm,
  };
  const nextCoworkers: CoWorker[] = state.coworkers.map((cw) =>
    cw.id === vm.bot_id
      ? {
          ...cw,
          runtimeMode: "eigna_cloud",
          cloudVmState: nextPower,
        }
      : cw
  );
  const savedCloudBots = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud"
  ).length;
  const activeCloudVms = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud" && c.cloudVmState === "awake"
  ).length;
  return {
    ...state,
    coworkers: nextCoworkers,
    cloudVmsByBotId: nextMap,
    cloudQuota: {
      ...state.cloudQuota,
      savedCloudBots,
      activeCloudVms,
    },
  };
}

export function coworkerUsesCybersecurityModel(
  state: AppState,
  coworkerId: string
): boolean {
  const cw = state.coworkers.find((c) => c.id === coworkerId);
  if (!cw) return false;
  let modelId: string | null = null;
  if (cw.modelChoice.kind === "eigna") {
    modelId = cw.modelChoice.modelId;
  } else if (cw.modelChoice.kind === "harness") {
    modelId = cw.modelChoice.modelId ?? null;
  } else if (cw.modelChoice.kind === "auto") {
    modelId = state.selectedModelId ?? null;
  }
  if (!modelId) return false;
  const matched = state.models.find((m) => m.id === modelId);
  return (
    isForbiddenCloudVmModel(matched?.kind ?? null, modelId) ||
    isForbiddenCloudVmModel(matched?.packKind ?? null, null)
  );
}

export function setCoworkerRuntimeMode(
  state: AppState,
  coworkerId: string,
  mode: SandboxRuntimeMode
): { nextState: AppState; allowed: boolean; error: string | null } {
  const target = state.coworkers.find((c) => c.id === coworkerId);
  if (!target) {
    return { nextState: state, allowed: false, error: "Bot not found." };
  }
  if (mode === "eigna_cloud" && coworkerUsesCybersecurityModel(state, coworkerId)) {
    return {
      nextState: {
        ...state,
        cloudUpgradeNotice: null,
        statusBanner: CYBERSECURITY_CLOUD_BLOCKED_MSG,
      },
      allowed: false,
      error: CYBERSECURITY_CLOUD_BLOCKED_MSG,
    };
  }
  if (target.runtimeMode === mode) {
    return {
      nextState:
        mode === "local_free"
          ? { ...state, cloudUpgradeNotice: null }
          : state,
      allowed: true,
      error: null,
    };
  }

  if (mode === "eigna_cloud") {
    const meta = cloudPlanMeta(state.cloudQuota.plan);
    if (state.cloudQuota.plan === "free_local") {
      const error =
        "Eigna Cloud requires a Pro Cloud ($29/mo) or Team plan. Local Bots on this computer remain free.";
      return {
        nextState: {
          ...state,
          cloudUpgradeNotice: error,
          statusBanner: error,
        },
        allowed: false,
        error,
      };
    }
    if (state.cloudQuota.creditBalanceCents <= 0) {
      const error =
        "Cloud credits reached $0.00. Add prepaid credits in Settings to use Eigna Cloud.";
      return {
        nextState: {
          ...state,
          cloudUpgradeNotice: error,
          statusBanner: error,
        },
        allowed: false,
        error,
      };
    }
    if (
      meta.includedVmHoursPerMonth !== null &&
      state.cloudQuota.vmMinutesUsedThisMonth >= meta.includedVmHoursPerMonth * 60
    ) {
      const error = "Monthly cloud VM compute limit reached. Upgrade or add credits in Settings.";
      return {
        nextState: {
          ...state,
          cloudUpgradeNotice: error,
          statusBanner: error,
        },
        allowed: false,
        error,
      };
    }
    const savedNow = state.coworkers.filter(
      (c) => c.runtimeMode === "eigna_cloud"
    ).length;
    if (meta.maxSavedCloudBots !== null && savedNow >= meta.maxSavedCloudBots) {
      const error = `${meta.displayName} allows up to ${meta.maxSavedCloudBots} saved Eigna Cloud Bots.`;
      return {
        nextState: {
          ...state,
          cloudUpgradeNotice: error,
          statusBanner: error,
        },
        allowed: false,
        error,
      };
    }
  }

  const nextCoworkers: CoWorker[] = state.coworkers.map((cw) =>
    cw.id === coworkerId
      ? {
          ...cw,
          runtimeMode: mode,
          cloudVmState: mode === "local_free" ? "local_only" : "sleeping",
        }
      : cw
  );
  const savedCloudBots = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud"
  ).length;
  const activeCloudVms = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud" && c.cloudVmState === "awake"
  ).length;

  return {
    nextState: {
      ...state,
      coworkers: nextCoworkers,
      cloudQuota: {
        ...state.cloudQuota,
        savedCloudBots,
        activeCloudVms,
      },
      cloudUpgradeNotice: null,
      statusBanner: `${target.name} runtime set to ${
        mode === "local_free"
          ? "This computer · Free"
          : "Eigna Cloud · Isolated VM"
      }.`,
    },
    allowed: true,
    error: null,
  };
}

export function profileLabelForState(state: AppState): {
  title: string;
  subtitle: string | null;
  initials: string;
} {
  if (state.account) {
    const rawName = state.account.name?.trim() ?? "";
    const email = state.account.email.trim();
    if (rawName && rawName.toLowerCase() !== email.toLowerCase()) {
      return {
        title: rawName,
        subtitle: email || null,
        initials: initialsForName(rawName),
      };
    }
    const single = email || displayNameForAccount(state.account);
    return {
      title: single,
      subtitle: null,
      initials: initialsForName(single),
    };
  }
  return {
    title: "Workspace",
    subtitle: "Sign in required",
    initials: "E",
  };
}

export function pendingSpawnProposalsForConversation(
  state: AppState,
  conversationId: string
): BotSpawnProposal[] {
  return state.spawnProposals.filter(
    (p) => p.conversationId === conversationId && p.status === "pending"
  );
}

export function recordSpawnProposal(
  state: AppState,
  proposal: BotSpawnProposal
): AppState {
  return {
    ...state,
    spawnProposals: [proposal, ...state.spawnProposals].slice(0, 16),
  };
}

export function toggleSpawnProposalChoice(
  state: AppState,
  proposalId: string
): AppState {
  return {
    ...state,
    spawnProposals: state.spawnProposals.map((p) =>
      p.id === proposalId ? toggleSpawnProposalOverride(p, state.models) : p
    ),
  };
}

export function dismissSpawnProposal(
  state: AppState,
  proposalId: string
): AppState {
  return {
    ...state,
    spawnProposals: state.spawnProposals.map((p) =>
      p.id === proposalId ? { ...p, status: "dismissed" as const } : p
    ),
  };
}

export function createBotFromSpawnProposal(
  state: AppState,
  proposalId: string,
  callerBotId?: string
): {
  nextState: AppState;
  coworker: CoWorker | null;
  specialistRequest: SpecialistModelCreationRequest | null;
  refusal?: string;
} {
  const proposal = state.spawnProposals.find((p) => p.id === proposalId);
  if (!proposal) {
    return { nextState: state, coworker: null, specialistRequest: null };
  }
  const effectiveCallerId =
    callerBotId ??
    state.conversations.find((c) => c.id === proposal.conversationId)?.coworkerId ??
    state.selectedCoworkerId;
  const caller = state.coworkers.find((c) => c.id === effectiveCallerId);
  if (caller && !caller.isOrchestrator) {
    const orchestratorName =
      state.coworkers.find((c) => c.isOrchestrator)?.name ?? ORCHESTRATOR_BOT_NAME;
    const refusal = `${caller.name} cannot spawn new Bots. Only ${orchestratorName} (Orchestrator) can create new Bots.`;
    return {
      nextState: {
        ...state,
        statusBanner: refusal,
      },
      coworker: null,
      specialistRequest: null,
      refusal,
    };
  }
  const decision = effectiveSpawnDecision(proposal);

  let nextModels = state.models;
  let nextHarnesses = state.harnesses;
  let modelChoice: CoWorkerModelChoice = {
    kind: "eigna",
    modelId: DEFAULT_EIGNA_MODEL_ID,
  };
  let specialistRequest: SpecialistModelCreationRequest | null = null;
  let note = "";

  if (decision.action === "reuse_existing_model") {
    modelChoice = { kind: "eigna", modelId: decision.modelId };
    note = `Spawned ${proposal.proposedName} reusing ${decision.modelName} ($0 extra training).`;
  } else if (decision.action === "use_harness_model") {
    const targetId =
      decision.harnessId ??
      decision.autoConnectId ??
      `h-harness-${state.harnesses.length + 1}`;
    const existing = state.harnesses.find((h) => h.id === targetId);
    if (existing) {
      const mergedModels = existing.discoveredModels
        ? existing.discoveredModels.includes(decision.modelId)
          ? existing.discoveredModels
          : [decision.modelId, ...existing.discoveredModels]
        : [decision.modelId];
      nextHarnesses = state.harnesses.map((h) =>
        h.id === targetId
          ? {
              ...h,
              status: "connected" as const,
              discoveredModels: mergedModels,
              selectedModel: decision.modelId,
            }
          : h
      );
    } else {
      nextHarnesses = [
        ...state.harnesses,
        {
          id: targetId,
          name: decision.harnessLabel,
          detail: "Local harness",
          endpoint: "",
          status: "connected" as const,
          kind: decision.harnessKind,
          discoveredModels: [decision.modelId],
          selectedModel: decision.modelId,
        },
      ];
    }
    modelChoice = {
      kind: "harness",
      harnessId: targetId,
      label: decision.harnessLabel,
      modelId: decision.modelId,
    };
    note = `Spawned ${proposal.proposedName} using ${decision.harnessLabel} · ${decision.modelLabel}.`;
  } else {
    const queued = buildQueuedSpecialistModelItem(
      decision.suggestedKind,
      decision.suggestedName,
      state.account?.orgSlug ?? state.account?.orgId ?? null,
      "warming"
    );
    modelChoice = { kind: "eigna", modelId: queued.id };
    if (!state.models.some((m) => m.id === queued.id)) {
      nextModels = [...state.models, queued];
    }
    specialistRequest = {
      requestId: `req-${proposal.id}`,
      botName: proposal.proposedName,
      suggestedKind: decision.suggestedKind,
      suggestedName: decision.suggestedName,
      modality: decision.modality,
      trainingMethod: TRAINING_METHOD_WSP,
      orgId: state.account?.orgId ?? "local-workspace",
    };
    note = `Created ${proposal.proposedName} and queued own-weight specialist model ${decision.suggestedName}.`;
  }

  const created = createForgedCoworker(
    {
      ...state,
      models: nextModels,
      harnesses: nextHarnesses,
      spawnProposals: state.spawnProposals.map((p) =>
        p.id === proposalId
          ? { ...p, status: "created" as const, creationNote: note }
          : p
      ),
    },
    {
      name: proposal.proposedName,
      role: proposal.proposedRole,
      instructions: proposal.proposedInstructions,
      outfitId: proposal.outfitId,
      modelChoice,
    }
  );

  return {
    nextState: {
      ...created.nextState,
      statusBanner: note,
    },
    coworker: created.coworker,
    specialistRequest,
  };
}

export function observationForMessage(
  state: AppState,
  conversationId: string,
  messageId: string
): LearningObservation | undefined {
  const composite = `${conversationId}:${messageId}`;
  return state.learningObservations.find(
    (o) => o.messageId === composite || o.messageId === messageId
  );
}

export function markLearningObservationFeedback(
  state: AppState,
  obsOrMsgId: string,
  accepted: boolean,
  skipped: boolean
): AppState {
  const nextObs = updateObservationFeedback(
    state.learningObservations,
    obsOrMsgId,
    accepted,
    skipped
  );
  return {
    ...state,
    learningObservations: nextObs,
    statusBanner: skipped
      ? "Excluded from next-version training."
      : accepted
        ? "Marked useful for next Eigna model version v(n+1)."
        : "Kept queued for next-version training.",
  };
}

export function applyBucketSyncIds(
  state: AppState,
  syncedIds: readonly string[]
): AppState {
  const idSet = new Set(syncedIds);
  return {
    ...state,
    learningObservations: state.learningObservations.map((o) =>
      idSet.has(o.id) ? { ...o, synced: true } : o
    ),
  };
}

export function onlineDeviceCount(state: AppState): number {
  const count = state.workspaceDevices.filter(
    (d) => d.online || d.isCurrentDevice
  ).length;
  return Math.max(1, count);
}

export function botDevicePlacement(
  state: AppState,
  coworkerId: string
): BotDevicePlacement {
  const cw = state.coworkers.find((c) => c.id === coworkerId);
  if (!cw) {
    return {
      label: effectiveDeviceName(state.currentDevice),
      deviceId: state.currentDevice.deviceId,
      online: true,
      isCloudVm: false,
      isCurrentDevice: true,
      transport: "local",
    };
  }
  return resolveBotHostDevice(cw, state.currentDevice, state.workspaceDevices);
}

export function botsHostedOnDevice(
  state: AppState,
  deviceId: string
): CoWorker[] {
  const isLocal = deviceId === state.currentDevice.deviceId;
  return state.coworkers.filter((cw) => {
    if (cw.runtimeMode !== "local_free") return false;
    const pinned = (cw.hostDeviceId ?? "").trim();
    return pinned ? pinned === deviceId : isLocal;
  });
}

function refreshLocalDeviceBots(state: AppState): AppState {
  const hostedIds = botsHostedOnDevice(state, state.currentDevice.deviceId).map(
    (c) => c.id
  );
  const nextCurrent: WorkspaceDevice = {
    ...state.currentDevice,
    hostedBotIds: hostedIds,
    online: true,
    isCurrentDevice: true,
  };
  const peers = state.workspaceDevices.filter(
    (d) => !d.isCurrentDevice && d.deviceId !== nextCurrent.deviceId
  );
  return {
    ...state,
    currentDevice: nextCurrent,
    workspaceDevices: mergeWorkspaceDevices(nextCurrent, peers),
  };
}

export function applyCurrentDevice(
  state: AppState,
  device: WorkspaceDevice
): AppState {
  const oldId = state.currentDevice.deviceId;
  const nextCoworkers = state.coworkers.map((cw) =>
    cw.hostDeviceId === oldId ? { ...cw, hostDeviceId: device.deviceId } : cw
  );
  return refreshLocalDeviceBots({
    ...state,
    coworkers: nextCoworkers,
    currentDevice: { ...device, isCurrentDevice: true, online: true },
  });
}

export function applySyncedDevices(
  state: AppState,
  remoteDevices: WorkspaceDevice[],
  detail?: string
): AppState {
  const refreshed = refreshLocalDeviceBots(state);
  const merged = mergeWorkspaceDevices(refreshed.currentDevice, remoteDevices);
  return {
    ...refreshed,
    workspaceDevices: merged,
    syncingDevices: false,
    lastDeviceSyncDetail: detail ?? refreshed.lastDeviceSyncDetail,
  };
}

export function setCoworkerHostDevice(
  state: AppState,
  coworkerId: string,
  deviceId: string | null
): AppState {
  const target = state.coworkers.find((c) => c.id === coworkerId);
  if (!target) {
    return { ...state, statusBanner: "Bot not found." };
  }
  const cleanId = deviceId?.trim() || state.currentDevice.deviceId;
  const dev =
    cleanId === state.currentDevice.deviceId
      ? state.currentDevice
      : state.workspaceDevices.find((d) => d.deviceId === cleanId);
  const devLabel = dev ? effectiveDeviceName(dev) : "This device";

  const nextCoworkers: CoWorker[] = state.coworkers.map((cw) =>
    cw.id === coworkerId
      ? {
          ...cw,
          runtimeMode: "local_free",
          cloudVmState: "local_only",
          hostDeviceId: cleanId,
        }
      : cw
  );
  const savedCloudBots = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud"
  ).length;
  const activeCloudVms = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud" && c.cloudVmState === "awake"
  ).length;

  return refreshLocalDeviceBots({
    ...state,
    coworkers: nextCoworkers,
    cloudQuota: {
      ...state.cloudQuota,
      savedCloudBots,
      activeCloudVms,
    },
    cloudUpgradeNotice: null,
    statusBanner: `${target.name} assigned to ${devLabel}.`,
  });
}

export const ORCHESTRATOR_BOT_ID = "cw-general";
export const ORCHESTRATOR_BOT_NAME = "Orchestrator Bot";
export const MAX_DELETED_BOT_TOMBSTONES = 128;

export function isImmutableOrchestratorBot(
  cw: Pick<CoWorker, "id" | "isOrchestrator">
): boolean {
  return Boolean(cw.isOrchestrator) || cw.id === ORCHESTRATOR_BOT_ID;
}

export function capDeletedBotTombstones(ids: readonly string[]): string[] {
  const seen = new Set<string>();
  const cleaned: string[] = [];
  for (const raw of ids) {
    const id = raw.trim();
    if (!id || id === ORCHESTRATOR_BOT_ID || seen.has(id)) continue;
    seen.add(id);
    cleaned.push(id);
  }
  if (cleaned.length > MAX_DELETED_BOT_TOMBSTONES) {
    return cleaned.slice(cleaned.length - MAX_DELETED_BOT_TOMBSTONES);
  }
  return cleaned;
}

export function isOrchestratorBot(state: AppState, botId: string): boolean {
  const cw = state.coworkers.find((c) => c.id === botId);
  return cw ? isImmutableOrchestratorBot(cw) : botId === ORCHESTRATOR_BOT_ID;
}

export function ensureOrchestratorBot(state: AppState): AppState {
  const canonical = DEFAULT_COWORKERS[0];
  let found = false;
  let changed = false;
  const nextCoworkers = state.coworkers.map((cw) => {
    if (!isImmutableOrchestratorBot(cw)) return cw;
    found = true;
    const needsPromptMigration =
      cw.systemPrompt.startsWith("You are Eigna,") ||
      cw.systemPrompt.startsWith("You are General Assistant");
    if (
      cw.name !== ORCHESTRATOR_BOT_NAME ||
      !cw.isOrchestrator ||
      cw.pinned === false ||
      needsPromptMigration
    ) {
      changed = true;
      return {
        ...cw,
        name: ORCHESTRATOR_BOT_NAME,
        isOrchestrator: true,
        pinned: true,
        systemPrompt: needsPromptMigration ? canonical.systemPrompt : cw.systemPrompt,
      };
    }
    return cw;
  });
  if (!found) {
    changed = true;
    nextCoworkers.unshift({ ...canonical });
  }
  const nextDeleted = capDeletedBotTombstones(state.deletedBotIds ?? []);
  if (nextDeleted.length !== (state.deletedBotIds ?? []).length) {
    changed = true;
  }
  if (!changed) return state;
  return {
    ...state,
    coworkers: nextCoworkers,
    deletedBotIds: nextDeleted,
  };
}

export function updateCoworker(
  state: AppState,
  coworkerId: string,
  patch: {
    name?: string;
    role?: string;
    systemPrompt?: string;
    outfitId?: AvatarId;
    customAvatarB64?: string | null;
    voiceId?: string | null;
    inheritHostSkills?: boolean;
  }
): { nextState: AppState; changed: boolean; error: string | null } {
  const target = state.coworkers.find((c) => c.id === coworkerId);
  if (!target) {
    return { nextState: state, changed: false, error: "Bot not found." };
  }
  const immutable = isImmutableOrchestratorBot(target);
  const hasOtherPatchFields =
    patch.role !== undefined ||
    patch.systemPrompt !== undefined ||
    patch.outfitId !== undefined ||
    patch.customAvatarB64 !== undefined ||
    patch.voiceId !== undefined ||
    patch.inheritHostSkills !== undefined;

  let nextName = target.name;
  if (patch.name !== undefined) {
    if (immutable) {
      nextName = ORCHESTRATOR_BOT_NAME;
      if (!hasOtherPatchFields && patch.name.trim() !== ORCHESTRATOR_BOT_NAME) {
        return {
          nextState: ensureOrchestratorBot(state),
          changed: false,
          error: `${ORCHESTRATOR_BOT_NAME} cannot be renamed.`,
        };
      }
    } else {
      const clean = patch.name.trim().slice(0, 64);
      if (!clean) {
        return { nextState: state, changed: false, error: "Bot name cannot be empty." };
      }
      nextName = clean;
    }
  }
  const nextRole =
    patch.role !== undefined && patch.role.trim() ? patch.role.trim() : target.role;
  const nextPrompt =
    patch.systemPrompt !== undefined ? patch.systemPrompt : target.systemPrompt;
  const nextOutfit = patch.outfitId ?? target.outfitId;
  const nextCustomAvatar =
    patch.customAvatarB64 !== undefined
      ? patch.customAvatarB64?.trim() || null
      : target.customAvatarB64 ?? null;
  const nextVoiceId =
    patch.voiceId !== undefined
      ? patch.voiceId?.trim() || DEFAULT_BOT_VOICE_ID
      : target.voiceId ?? DEFAULT_BOT_VOICE_ID;
  const nextInheritHostSkills =
    patch.inheritHostSkills !== undefined
      ? patch.inheritHostSkills
      : target.inheritHostSkills ?? true;

  const changed =
    nextName !== target.name ||
    nextRole !== target.role ||
    nextPrompt !== target.systemPrompt ||
    nextOutfit !== target.outfitId ||
    nextCustomAvatar !== (target.customAvatarB64 ?? null) ||
    nextVoiceId !== (target.voiceId ?? DEFAULT_BOT_VOICE_ID) ||
    nextInheritHostSkills !== (target.inheritHostSkills ?? true);

  if (!changed) {
    return { nextState: state, changed: false, error: null };
  }
  return {
    nextState: {
      ...state,
      coworkers: state.coworkers.map((c) =>
        c.id === coworkerId
          ? {
              ...c,
              name: nextName,
              role: nextRole,
              systemPrompt: nextPrompt,
              outfitId: nextOutfit,
              customAvatarB64: nextCustomAvatar,
              voiceId: nextVoiceId,
              inheritHostSkills: nextInheritHostSkills,
            }
          : c
      ),
      statusBanner: `Saved ${nextName}.`,
    },
    changed: true,
    error: null,
  };
}

export function setHideOrchestratorBot(state: AppState, hide: boolean): AppState {
  if (state.hideOrchestratorBot === hide) return state;
  return {
    ...state,
    hideOrchestratorBot: hide,
    statusBanner: hide
      ? "Hid Orchestrator Bot from sidebar. Restore anytime from + menu or Settings."
      : "Orchestrator Bot is visible in sidebar.",
  };
}

export function visibleSidebarBots(state: AppState): CoWorker[] {
  if (!state.hideOrchestratorBot) return state.coworkers;
  return state.coworkers.filter((cw) => !isImmutableOrchestratorBot(cw));
}

/**
 * Returns existing Bots bound directly to `modelId` (used by Models -> Create Bot / Open Bot).
 */
export function botsUsingModel(state: AppState, modelId: string): CoWorker[] {
  const clean = modelId.trim();
  if (!clean) return [];
  return state.coworkers.filter(
    (cw) => cw.modelChoice.kind === "eigna" && cw.modelChoice.modelId === clean
  );
}

/**
 * Clears any loaded organization brand theme immediately (e.g. on org switch or sign-out)
 * so colors never bleed across organizations.
 */
export function clearOrgBrandTheme(state: AppState): AppState {
  return {
    ...state,
    orgBrandTheme: null,
    orgThemeOrgId: null,
  };
}

export function deleteCoworker(
  state: AppState,
  coworkerId: string
): { nextState: AppState; deleted: boolean; hadCloudVm: boolean; error: string | null } {
  const target = state.coworkers.find((c) => c.id === coworkerId);
  if (!target) {
    return { nextState: state, deleted: false, hadCloudVm: false, error: null };
  }
  if (isImmutableOrchestratorBot(target)) {
    return {
      nextState: state,
      deleted: false,
      hadCloudVm: false,
      error: `${ORCHESTRATOR_BOT_NAME} cannot be deleted.`,
    };
  }

  const hadCloudVm =
    target.runtimeMode === "eigna_cloud" ||
    target.cloudVmState !== "local_only" ||
    Boolean(state.cloudVmsByBotId[coworkerId]);

  const nextCoworkers = state.coworkers.filter((c) => c.id !== coworkerId);
  const removedConvIds = new Set(
    state.conversations
      .filter((c) => c.coworkerId === coworkerId && !c.groupId)
      .map((c) => c.id)
  );
  const nextConversations = state.conversations.filter((c) => !removedConvIds.has(c.id));
  const nextMessages: Record<string, ChatMessage[]> = {};
  for (const [cid, list] of Object.entries(state.messagesByConversation)) {
    if (!removedConvIds.has(cid)) {
      nextMessages[cid] = list;
    }
  }
  const nextGroups = state.groups.map((g) => ({
    ...g,
    memberBotIds: g.memberBotIds.filter((id) => id !== coworkerId),
  }));
  const nextCloudVmsByBotId = { ...state.cloudVmsByBotId };
  delete nextCloudVmsByBotId[coworkerId];

  const nextDeletedBotIds = capDeletedBotTombstones([
    ...(state.deletedBotIds ?? []),
    coworkerId,
  ]);

  let nextSelectedCoworkerId =
    state.selectedCoworkerId === coworkerId
      ? ORCHESTRATOR_BOT_ID
      : state.selectedCoworkerId;
  if (!nextCoworkers.some((c) => c.id === nextSelectedCoworkerId)) {
    nextSelectedCoworkerId = ORCHESTRATOR_BOT_ID;
  }

  let nextSelectedConvId = state.selectedConversationId;
  if (
    removedConvIds.has(nextSelectedConvId) ||
    !nextConversations.some((c) => c.id === nextSelectedConvId)
  ) {
    const existing = nextConversations.find(
      (c) => c.coworkerId === nextSelectedCoworkerId && !c.groupId
    );
    if (existing) {
      nextSelectedConvId = existing.id;
    } else {
      const freshId = `conv-${Date.now()}`;
      nextConversations.unshift({
        id: freshId,
        title: "New conversation",
        coworkerId: nextSelectedCoworkerId,
        preview: "Ready when you are.",
        updatedAt: "Now",
        hasUnread: false,
      });
      nextMessages[freshId] = [];
      nextSelectedConvId = freshId;
    }
  }

  const savedCloudBots = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud"
  ).length;
  const activeCloudVms = nextCoworkers.filter(
    (c) => c.runtimeMode === "eigna_cloud" && c.cloudVmState === "awake"
  ).length;
  const localHostedIds = nextCoworkers
    .filter((cw) => {
      if (cw.runtimeMode !== "local_free") return false;
      const pinned = (cw.hostDeviceId ?? "").trim();
      return !pinned || pinned === state.currentDevice.deviceId;
    })
    .map((c) => c.id);
  const nextCurrentDevice = {
    ...state.currentDevice,
    hostedBotIds: localHostedIds,
  };
  const nextWorkspaceDevices = mergeWorkspaceDevices(
    nextCurrentDevice,
    state.workspaceDevices.filter(
      (d) => !d.isCurrentDevice && d.deviceId !== nextCurrentDevice.deviceId
    )
  );

  const nextState = ensureOrchestratorBot({
    ...state,
    coworkers: nextCoworkers,
    conversations: nextConversations,
    messagesByConversation: nextMessages,
    groups: nextGroups,
    cloudVmsByBotId: nextCloudVmsByBotId,
    deletedBotIds: nextDeletedBotIds,
    selectedCoworkerId: nextSelectedCoworkerId,
    selectedConversationId: nextSelectedConvId,
    currentDevice: nextCurrentDevice,
    workspaceDevices: nextWorkspaceDevices,
    cloudQuota: {
      ...state.cloudQuota,
      savedCloudBots,
      activeCloudVms,
    },
    statusBanner: hadCloudVm
      ? `Deleted ${target.name} · cleaning up Cloud microVM…`
      : `Deleted ${target.name}.`,
  });

  return { nextState, deleted: true, hadCloudVm, error: null };
}

export function toggleBotPin(state: AppState, botId: string): AppState {
  return {
    ...state,
    coworkers: state.coworkers.map((c) =>
      c.id === botId ? { ...c, pinned: !(c.pinned ?? true) } : c
    ),
  };
}

export function createBotGroup(
  state: AppState,
  name: string,
  memberBotIds: readonly string[]
): { nextState: AppState; group: BotGroup | null; error: string | null } {
  const cleanName = name.trim();
  if (!cleanName) {
    return { nextState: state, group: null, error: "Group name cannot be empty." };
  }
  const uniqueIds: string[] = [];
  for (const rawId of memberBotIds) {
    const cleanId = rawId.trim();
    if (!cleanId) continue;
    if (!state.coworkers.some((c) => c.id === cleanId)) {
      return {
        nextState: state,
        group: null,
        error: `Unknown Bot '${cleanId}'. Groups can only include existing created Bots.`,
      };
    }
    if (!uniqueIds.includes(cleanId)) {
      uniqueIds.push(cleanId);
    }
  }
  if (uniqueIds.length < 2) {
    return {
      nextState: state,
      group: null,
      error: "A Bot Group requires at least 2 existing created Bots.",
    };
  }

  let groupNum = state.groups.length + 1;
  let groupId = `grp-${groupNum}`;
  while (state.groups.some((g) => g.id === groupId)) {
    groupNum += 1;
    groupId = `grp-${groupNum}`;
  }
  const convId = `conv-grp-${Date.now()}-${state.conversations.length + 1}`;
  const groupConv: ConversationSummary = {
    id: convId,
    title: cleanName,
    coworkerId: uniqueIds[0],
    preview: `Group chat with ${uniqueIds.length} Bots.`,
    updatedAt: "Now",
    hasUnread: false,
    groupId,
  };
  const group: BotGroup = {
    id: groupId,
    name: cleanName,
    memberBotIds: uniqueIds,
    pinned: true,
    createdAt: "Just now",
    activeConversationId: convId,
  };

  return {
    nextState: {
      ...state,
      groups: [...state.groups, group],
      conversations: [groupConv, ...state.conversations],
      messagesByConversation: {
        ...state.messagesByConversation,
        [convId]: [],
      },
      statusBanner: `Created group ${cleanName}.`,
    },
    group,
    error: null,
  };
}

export function toggleGroupPin(state: AppState, groupId: string): AppState {
  return {
    ...state,
    groups: state.groups.map((g) =>
      g.id === groupId ? { ...g, pinned: !g.pinned } : g
    ),
  };
}

export function deleteBotGroup(state: AppState, groupId: string): AppState {
  const nextDeleted = state.deletedGroupIds.includes(groupId)
    ? state.deletedGroupIds
    : [...state.deletedGroupIds, groupId];
  return {
    ...state,
    groups: state.groups.filter((g) => g.id !== groupId),
    deletedGroupIds: nextDeleted,
    activeGroupId: state.activeGroupId === groupId ? null : state.activeGroupId,
  };
}

export function openBotGroup(state: AppState, groupId: string): AppState {
  const group = state.groups.find((g) => g.id === groupId);
  if (!group) return state;
  const firstMember = group.memberBotIds[0] ?? state.selectedCoworkerId;
  const existingConv = group.activeConversationId
    ? state.conversations.find((c) => c.id === group.activeConversationId)
    : undefined;
  if (existingConv) {
    return {
      ...state,
      route: "chat",
      drawerOpen: false,
      activeGroupId: group.id,
      selectedConversationId: existingConv.id,
      selectedCoworkerId: firstMember,
      conversations: state.conversations.map((c) =>
        c.id === existingConv.id ? { ...c, hasUnread: false } : c
      ),
    };
  }
  const convId = `conv-grp-${Date.now()}-${state.conversations.length + 1}`;
  const groupConv: ConversationSummary = {
    id: convId,
    title: group.name,
    coworkerId: firstMember,
    preview: `Group chat with ${group.memberBotIds.length} Bots.`,
    updatedAt: "Now",
    hasUnread: false,
    groupId: group.id,
  };
  return {
    ...state,
    route: "chat",
    drawerOpen: false,
    activeGroupId: group.id,
    selectedConversationId: convId,
    selectedCoworkerId: firstMember,
    groups: state.groups.map((g) =>
      g.id === group.id ? { ...g, activeConversationId: convId } : g
    ),
    conversations: [groupConv, ...state.conversations],
    messagesByConversation: {
      ...state.messagesByConversation,
      [convId]: [],
    },
  };
}

/**
 * Opens `botId`'s current active non-group conversation in Chat, reusing an existing
 * conversation rather than creating duplicate empty threads.
 */
export function openBotWorkspace(state: AppState, botId: string): AppState {
  const current = state.conversations.find(
    (c) =>
      c.id === state.selectedConversationId &&
      c.coworkerId === botId &&
      !c.groupId
  );
  const existing =
    current ??
    state.conversations.find((c) => c.coworkerId === botId && !c.groupId);
  if (existing) {
    return {
      ...state,
      route: "chat",
      drawerOpen: false,
      activeGroupId: null,
      selectedCoworkerId: botId,
      selectedConversationId: existing.id,
      conversations: state.conversations.map((c) =>
        c.id === existing.id ? { ...c, hasUnread: false } : c
      ),
    };
  }
  return {
    ...startNewConversation(state, botId),
    activeGroupId: null,
  };
}

/**
 * Resolves which member Bot inside `groupId` should answer `messageText`:
 * 1. Explicit `@BotName` or `@botId` mention matching a member of `groupId` (longest match wins).
 * 2. Orchestrator Bot if present among `groupId`'s members.
 * 3. First member Bot in `groupId`.
 */
export function resolveGroupTurnTarget(
  state: AppState,
  groupId: string,
  messageText: string
): string | null {
  const group = state.groups.find((g) => g.id === groupId);
  if (!group) return null;
  const members = group.memberBotIds
    .map((id) => state.coworkers.find((c) => c.id === id))
    .filter((c): c is CoWorker => Boolean(c));
  if (members.length === 0) return null;

  const lower = messageText.toLowerCase();
  let bestLen = -1;
  let bestId: string | null = null;
  for (let i = 0; i < lower.length; i += 1) {
    if (lower[i] !== "@") continue;
    const afterAt = lower.slice(i + 1);
    for (const member of members) {
      const fullName = member.name.toLowerCase();
      const firstWord = fullName.split(/\s+/)[0] ?? "";
      const candidates = [fullName, member.id.toLowerCase(), firstWord];
      for (const cand of candidates) {
        if (!cand || !afterAt.startsWith(cand)) continue;
        const nextChar = afterAt[cand.length];
        const boundaryOk = !nextChar || !/[a-z0-9_-]/i.test(nextChar);
        if (boundaryOk && cand.length > bestLen) {
          bestLen = cand.length;
          bestId = member.id;
        }
      }
    }
  }
  if (bestId) return bestId;

  const orchestrator = members.find((m) => Boolean(m.isOrchestrator));
  return orchestrator ? orchestrator.id : members[0].id;
}

function commonPrefixLenAsciiCi(a: string, b: string): number {
  const la = a.toLowerCase();
  const lb = b.toLowerCase();
  const limit = Math.min(la.length, lb.length);
  let idx = 0;
  while (idx < limit && la[idx] === lb[idx]) {
    idx += 1;
  }
  return idx;
}

function effectiveMobileModelCaps(model: ModelItem): ModelCapabilities {
  return (
    model.capabilities ??
    parseEignaModelCapabilities(model.id, model.business ?? model.kind)
  );
}

/**
 * Picks the best active replacement from `synced` for a retired or upgraded Eigna model ID:
 * 1. Longest meaningful common prefix (for example `studio-video-v2` to `studio-video-v2.1`).
 * 2. Matching media, video, image, or duplex capability (or non-generic kind).
 * 3. First synced company/custom model, else `synced[0]`.
 */
export function pickReplacementEignaModel(
  staleId: string,
  staleCaps: ModelCapabilities,
  staleKind: string | null | undefined,
  synced: ReadonlyArray<ModelItem>
): string | null {
  if (synced.length === 0) return null;
  const clean = staleId.trim();
  const exact = synced.find((m) => m.id === clean);
  if (exact) return exact.id;

  const lowerStale = clean.toLowerCase();
  const minPrefix = lowerStale.startsWith("eigna-") ? "eigna-".length + 1 : 4;
  let best: { id: string; plen: number; sameMedia: boolean; isCompany: boolean } | null = null;
  for (const m of synced) {
    const plen = commonPrefixLenAsciiCi(clean, m.id);
    if (plen < minPrefix) continue;
    const candCaps = effectiveMobileModelCaps(m);
    const sameMedia =
      (staleCaps.videoGen && candCaps.videoGen) ||
      (staleCaps.imageGen && candCaps.imageGen) ||
      (staleCaps.audioDuplexLive && candCaps.audioDuplexLive);
    const isCompany = m.tier !== "base";
    if (
      !best ||
      plen > best.plen ||
      (plen === best.plen && Number(sameMedia) > Number(best.sameMedia)) ||
      (plen === best.plen &&
        sameMedia === best.sameMedia &&
        Number(isCompany) > Number(best.isCompany))
    ) {
      best = { id: m.id, plen, sameMedia, isCompany };
    }
  }
  if (best) return best.id;

  const inferredCaps = parseEignaModelCapabilities(clean, staleKind ?? undefined);
  const wantsVideo =
    staleCaps.videoGen ||
    staleCaps.videoEdit ||
    inferredCaps.videoGen ||
    inferredCaps.videoEdit;
  const wantsImage = !wantsVideo && (staleCaps.imageGen || inferredCaps.imageGen);
  const wantsDuplex = staleCaps.audioDuplexLive || inferredCaps.audioDuplexLive;

  if (wantsVideo) {
    const vid = synced.find((m) => {
      const c = effectiveMobileModelCaps(m);
      const idL = m.id.toLowerCase();
      return (
        c.videoGen ||
        c.videoEdit ||
        m.kind.toLowerCase() === "media" ||
        idL.includes("video") ||
        idL.includes("media")
      );
    });
    if (vid) return vid.id;
    const img = synced.find((m) => effectiveMobileModelCaps(m).imageGen);
    if (img) return img.id;
  } else if (wantsImage) {
    const img = synced.find(
      (m) =>
        effectiveMobileModelCaps(m).imageGen || m.id.toLowerCase().includes("image")
    );
    if (img) return img.id;
    const vid = synced.find((m) => effectiveMobileModelCaps(m).videoGen);
    if (vid) return vid.id;
  } else if (wantsDuplex) {
    const duplex = synced.find((m) => effectiveMobileModelCaps(m).audioDuplexLive);
    if (duplex) return duplex.id;
  }

  const normalizedKind = staleKind?.trim().toLowerCase();
  if (normalizedKind && normalizedKind !== "base") {
    const byKind = synced.find((m) => m.kind.toLowerCase() === normalizedKind);
    if (byKind) return byKind.id;
  }

  const firstCompany = synced.find((m) => m.tier !== "base");
  return (firstCompany ?? synced[0])?.id ?? null;
}

/**
 * Applies freshly synced `/v1/models` from Eigna and automatically migrates stale pinned Eigna
 * model IDs across `selectedModelId`, Eigna Bots, and Eigna conversations while leaving valid
 * pins and external harness Bots/conversations untouched.
 */
export function applySyncedEignaModels(
  state: AppState,
  synced: ModelItem[]
): { nextState: AppState; migratedCount: number } {
  if (synced.length === 0) {
    return {
      nextState: { ...state, models: synced },
      migratedCount: 0,
    };
  }

  const activeIds = new Set(synced.map((m) => m.id));
  const resolveStale = (staleId: string): string | null => {
    const clean = staleId.trim();
    if (!clean || activeIds.has(clean)) return null;
    const prevMeta = state.models.find((m) => m.id === clean);
    const staleCaps = prevMeta
      ? effectiveMobileModelCaps(prevMeta)
      : parseEignaModelCapabilities(clean);
    return pickReplacementEignaModel(clean, staleCaps, prevMeta?.kind, synced);
  };

  let migratedCount = 0;

  let nextSelectedModelId = state.selectedModelId;
  if (!nextSelectedModelId) {
    nextSelectedModelId = synced[0]?.id ?? DEFAULT_EIGNA_MODEL_ID;
  } else {
    const replacement = resolveStale(nextSelectedModelId);
    if (replacement) {
      nextSelectedModelId = replacement;
      migratedCount += 1;
    }
  }

  const nextCoworkers = state.coworkers.map((cw) => {
    if (cw.modelChoice.kind !== "eigna") return cw;
    const replacement = resolveStale(cw.modelChoice.modelId);
    if (!replacement) return cw;
    migratedCount += 1;
    return {
      ...cw,
      modelChoice: { kind: "eigna" as const, modelId: replacement },
    };
  });

  const nextConversations = state.conversations.map((conv) => {
    const isEignaConv =
      !conv.engineAccountId || conv.engineAccountId === "h-eigna-gateway";
    if (!isEignaConv || !conv.modelOverride || conv.modelOverride === "auto") {
      return conv;
    }
    const replacement = resolveStale(conv.modelOverride);
    if (!replacement) return conv;
    migratedCount += 1;
    return {
      ...conv,
      modelOverride: replacement,
    };
  });

  return {
    migratedCount,
    nextState: {
      ...state,
      models: synced,
      selectedModelId: nextSelectedModelId,
      coworkers: nextCoworkers,
      conversations: nextConversations,
    },
  };
}

export function reconcileStaleEignaModelPins(
  state: AppState
): { nextState: AppState; migratedCount: number } {
  if (state.models.length === 0) {
    return { nextState: state, migratedCount: 0 };
  }
  return applySyncedEignaModels(state, state.models);
}

/**
 * Builds a single-line compact quote (<= 140 chars) for replying to any user or Bot message.
 */
export function buildReplyQuote(msg: ChatMessage, botName: string): ReplyQuote {
  const senderLabel =
    msg.role === "user" ? "You" : botName.trim() || "Bot";
  const collapsed = msg.content.replace(/\s+/g, " ").trim();
  let preview: string;
  if (!collapsed) {
    if (msg.generatedMedia?.kind === "video") {
      preview = "Video";
    } else if (
      msg.generatedMedia?.kind === "image" ||
      (msg.attachedImageUris && msg.attachedImageUris.length > 0)
    ) {
      preview = "Image";
    } else {
      preview = "Message";
    }
  } else if (collapsed.length > MAX_REPLY_PREVIEW_CHARS) {
    preview = `${collapsed.slice(0, MAX_REPLY_PREVIEW_CHARS - 1).trimEnd()}…`;
  } else {
    preview = collapsed;
  }
  return {
    messageId: msg.id,
    senderLabel,
    preview,
  };
}

/**
 * Prepends reply quote context to an outgoing model prompt while keeping stored message text clean.
 */
export function formatPromptWithReply(
  prompt: string,
  reply?: ReplyQuote | null
): string {
  if (!reply) return prompt;
  const clean = prompt.trim();
  if (!clean) {
    return `Replying to ${reply.senderLabel}: "${reply.preview}"`;
  }
  return `Replying to ${reply.senderLabel}: "${reply.preview}"\n\n${clean}`;
}
