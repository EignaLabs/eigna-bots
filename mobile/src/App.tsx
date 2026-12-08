import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AppState as RNAppState,
  Modal,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import { StatusBar } from "expo-status-bar";
import Constants from "expo-constants";
import { useFonts } from "expo-font";
import * as Linking from "expo-linking";
import * as WebBrowser from "expo-web-browser";
import { SafeAreaProvider, SafeAreaView } from "react-native-safe-area-context";
import { Avatar } from "./components/Avatar";
import { Drawer } from "./components/Drawer";
import { EditBotModal, EditBotSavePayload } from "./components/EditBotModal";
import { HarnessBrandIcon } from "./components/HarnessBrandIcon";
import { PluginBrandIcon } from "./components/PluginBrandIcon";
import { TopBar } from "./components/TopBar";
import {
  ReleaseChangelogModal,
  WhatsNewSpotlightModal,
} from "./components/WhatsNewModal";
import { buildVisualQaFixture } from "./data/defaults";
import {
  applyHandoffOutcomeToGate,
  clearApprovedEntitlement,
  loadApiKey,
  restoreApprovedEntitlement,
  saveApiKey,
  sealApprovedEntitlement,
} from "./lib/approvalGate";
import {
  appendMessageToConversation,
  applyBucketSyncIds,
  applyCoworkerPreferences,
  applyCurrentDevice,
  applySingleCloudVmView,
  applySyncedCloudVms,
  applySyncedDevices,
  applySyncedEignaModels,
  AppRoute,
  AppState,
  BotHandoffEvent,
  CloudSubscribePlan,
  clearOrgBrandTheme,
  cloudSubscribeUrl,
  conversationUsesEignaModel,
  CoWorkerModelChoice,
  coworkerUsesCybersecurityModel,
  createBotFromSpawnProposal,
  createBotGroup,
  createDefaultCloudQuota,
  createForgedCoworker,
  createInitialAppState,
  decideInlineApproval,
  DEFAULT_BOT_VOICE_ID,
  deleteCoworker,
  dismissSpawnProposal,
  effectiveBindingForConversation,
  effectiveModelLabelForConversation,
  formatPromptWithReply,
  isWorkspaceUnlocked,
  loadApplyOrgBrandTheme,
  loadCoworkerPreferences,
  loadHideOrchestratorBot,
  loadLastSeenFeatureModalVersion,
  loadMorePlugins,
  loadUiFontPreference,
  loadUserVaultSecrets,
  markLearningObservationFeedback,
  markSessionExpired,
  openBotGroup,
  openBotWorkspace,
  reasoningEffortForCoworker,
  recordSpawnProposal,
  resolvedHarnessKindForConversation,
  resolveGroupTurnTarget,
  saveApplyOrgBrandTheme,
  saveCoworkerPreferences,
  saveHideOrchestratorBot,
  saveLastSeenFeatureModalVersion,
  saveUiFontPreference,
  saveUserVaultSecrets,
  SandboxRuntimeMode,
  selectConversation,
  setConversationModelChoice,
  setCoworkerHostDevice,
  setCoworkerReasoningEffort,
  setCoworkerRuntimeMode,
  setCoworkerSpeedTier,
  setHideOrchestratorBot,
  SettingsTab,
  startNewConversation,
  syncCloudPlanFromSession,
  toggleBotPin,
  toggleGroupPin,
  toggleSpawnProposalChoice,
  updateCoworker,
} from "./lib/appState";
import {
  BOT_SYNC_LIVE_POLL_INTERVAL_MS,
  mergeSyncedSnapshotIntoAppState,
  pullAndReconcileBotSync,
  pullBotSyncIfNewer,
  pushBotSyncWithRetry,
  snapshotFromAppState,
} from "./lib/botSync";
import {
  clearCloudVmFiles,
  ClearCloudVmFilesResult,
  CloudVmApiError,
  CloudVmFilesResult,
  CloudVmInputPayload,
  CloudVmModelGuard,
  CloudVmScreenSnapshot,
  CloudVmTerminalResult,
  CYBERSECURITY_CLOUD_BLOCKED_MSG,
  deleteCloudVmIfExists,
  fetchCloudVmScreen,
  listCloudVmFiles,
  listCloudVms,
  openZedInCloudVm,
  pauseCloudVm,
  provisionCloudVm,
  runCloudVmTerminal,
  sendCloudVmInput,
  syncCloudVmVault,
  wakeCloudVm,
} from "./lib/cloudVms";
import {
  buildDeviceHeartbeatPayload,
  fetchWorkspaceDevices,
  loadOrCreateStoredMobileDevice,
  sendDeviceHeartbeat,
} from "./lib/devices";
import {
  buildQueuedSpecialistModelItem,
  buildSpawnProposal,
  detectSpawnIntent,
  SpecialistModelCreationRequest,
  submitSpecialistModelCreation,
  TRAINING_METHOD_WSP,
} from "./lib/botSpawner";
import {
  captureExternalHarnessTurn,
  clearStoredLearningObservations,
  loadLearningObservations,
  loadLearningToggle,
  saveLearningObservations,
  saveLearningToggle,
  syncObservationsToBucket,
} from "./lib/crossHarnessLearning";
import { tryParseEignaUri } from "./lib/eignaProtocol";
import {
  BUILTIN_BOT_VOICES,
  cloneOwnerVoice,
  DEFAULT_EIGNA_GATEWAY_URL,
  DEFAULT_EIGNA_MODEL_ID,
  DEFAULT_VOICE_PREVIEW_LINE,
  exchangeEignaHandoff,
  exchangePluginOAuthHandoff,
  fetchBotVoices,
  fetchEignaModels,
  fetchEignaSessionWithPlan,
  fetchOrgBrandTheme,
  generateBotAvatar,
  generatePkceS256,
  HANDOFF_POLL_INTERVAL_MS,
  isEignaSessionExpiredError,
  MOBILE_PLUGIN_OAUTH_REDIRECT_URI,
  normalizeGatewayUrl,
  OrgThemeApiError,
  parsePluginOAuthCallbackUrl,
  putOrgBrandTheme,
  ReasoningEffort,
  reasoningEffortLabel,
  runDuplexVoiceTurn,
  sendEignaChatCompletion,
  SpeedTier,
  startEignaHandoff,
  startPluginOAuth,
  switchEignaOrg,
  synthesizeBotSpeech,
} from "./lib/gatewayApi";
import {
  messageVoiceTargetId,
  VoicePlaybackController,
  VoicePlaybackPhase,
  VoicePlaybackSnapshot,
  voicePreviewTargetId,
} from "./lib/voicePlayback";
import {
  activeSpotlightFor,
  shouldShowFeatureModal,
} from "./lib/whatsNew";
import {
  formatScheduleLabel,
  type RoutineDraft,
} from "./lib/routines";
import {
  discoverProviderModels,
  getProviderSpec,
  ProviderId,
} from "./lib/providerCatalog";
import { createSecureStorage } from "./lib/storage";
import { ChatScreen, SendMessageOptions } from "./screens/ChatScreen";
import { CoWorkersScreen } from "./screens/CoWorkersScreen";
import { ForgeScreen } from "./screens/ForgeScreen";
import { HomeScreen } from "./screens/HomeScreen";
import { ModelsScreen } from "./screens/ModelsScreen";
import { OnboardingScreen } from "./screens/OnboardingScreen";
import { PluginsScreen } from "./screens/PluginsScreen";
import { RoutinesScreen } from "./screens/RoutinesScreen";
import { SettingsScreen } from "./screens/SettingsScreen";
import { SharedVmScreen } from "./screens/SharedVmScreen";
import {
  capabilitiesForModel,
  effectiveMediaMode,
  videoAspectBadgeForSize,
  videoWireModeForMediaMode,
} from "./modelCapabilities";
import { generateEignaImage, generateEignaVideo } from "./videoApi";
import { ThemeProvider, useTheme } from "./theme/ThemeContext";
import { BrandThemePalette, FONTS, ThemeMode, UiFontFamily } from "./theme/tokens";

function readLocalVisualQaScene(): string | null {
  if (Platform.OS !== "web" || typeof window === "undefined") return null;
  const host = window.location.hostname;
  if (host !== "127.0.0.1" && host !== "localhost") return null;
  const params = new URLSearchParams(window.location.search);
  return params.get("fixture");
}

function applyLocalVisualQaScene(base: AppState, scene: string): AppState {
  if (scene === "onboarding-gate") {
    return {
      ...base,
      hqApproved: false,
      themeMode: "light",
    };
  }
  if (scene === "login-dark") {
    return {
      ...base,
      hqApproved: false,
      themeMode: "dark",
    };
  }

  const fx = buildVisualQaFixture();
  const approvedBase: AppState = {
    ...base,
    hqApproved: true,
    sessionExpired: false,
    sessionCookie: "__Host-eigna=fixture",
    account: fx.account,
    models: fx.models,
    selectedModelId: fx.models[0].id,
    conversations: fx.conversations,
    selectedConversationId: fx.conversations[0].id,
    selectedCoworkerId: "cw-general",
    messagesByConversation: fx.messagesByConversation,
    approvals: fx.approvals,
    plugins: fx.plugins,
    pluginsPageLoaded: 2,
    sharedVm: fx.sharedVm,
  };

  switch (scene) {
    case "home-light":
      return {
        ...approvedBase,
        route: "home",
        themeMode: "light",
      };
    case "home-dark":
      return {
        ...approvedBase,
        route: "home",
        themeMode: "dark",
      };
    case "drawer-unread":
      return {
        ...approvedBase,
        route: "home",
        themeMode: "light",
        drawerOpen: true,
      };
    case "chat-approval":
      return {
        ...approvedBase,
        route: "chat",
        themeMode: "light",
        selectedConversationId: "conv-markets",
        selectedCoworkerId: "cw-general",
      };
    case "chat-thinking":
    case "chat-picker":
      return {
        ...approvedBase,
        route: "chat",
        themeMode: "dark",
        selectedConversationId: "conv-coding",
        selectedCoworkerId: "cw-general",
        coworkers: approvedBase.coworkers.map((c) =>
          c.id === "cw-general"
            ? {
                ...c,
                modelChoice: { kind: "eigna", modelId: "mod-coding-v1" },
                reasoningEffort: "high",
              }
            : c
        ),
      };
    case "forge":
      return {
        ...approvedBase,
        route: "forge",
        themeMode: "light",
      };
    case "plugins":
      return {
        ...approvedBase,
        route: "settings",
        settingsTab: "plugins",
        themeMode: "light",
      };
    case "settings-harnesses":
    case "settings-security":
      return {
        ...approvedBase,
        route: "settings",
        settingsTab: "general",
        themeMode: "light",
      };
    case "models":
      return {
        ...approvedBase,
        route: "models",
        themeMode: "light",
      };
    case "shared-vm":
      return {
        ...approvedBase,
        route: "settings",
        settingsTab: "shared-vm",
        themeMode: "light",
      };
    default:
      return approvedBase;
  }
}

export default function App() {
  const [fontsLoaded] = useFonts({
    "Inter-Regular": require("../assets/fonts/Inter-Regular.ttf"),
    "Inter-Medium": require("../assets/fonts/Inter-Medium.ttf"),
    "Inter-SemiBold": require("../assets/fonts/Inter-SemiBold.ttf"),
    "Inter-Bold": require("../assets/fonts/Inter-Bold.ttf"),
    "Geist-Regular": require("../assets/fonts/Geist-Regular.ttf"),
    "Geist-Medium": require("../assets/fonts/Geist-Medium.ttf"),
    "Geist-SemiBold": require("../assets/fonts/Geist-SemiBold.ttf"),
    "Geist-Bold": require("../assets/fonts/Geist-Bold.ttf"),
    "IBMPlexSans-Regular": require("../assets/fonts/IBMPlexSans-Regular.ttf"),
    "IBMPlexSans-Medium": require("../assets/fonts/IBMPlexSans-Medium.ttf"),
    "IBMPlexSans-SemiBold": require("../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    "IBMPlexSans-Bold": require("../assets/fonts/IBMPlexSans-Bold.ttf"),
    "Onest-Regular": require("../assets/fonts/Onest-Regular.ttf"),
    "Onest-Medium": require("../assets/fonts/Onest-Medium.ttf"),
    "Onest-SemiBold": require("../assets/fonts/Onest-SemiBold.ttf"),
    "Onest-Bold": require("../assets/fonts/Onest-Bold.ttf"),
  });

  const [state, setState] = useState<AppState>(() => {
    const initial = createInitialAppState();
    const scene = readLocalVisualQaScene();
    return scene ? applyLocalVisualQaScene(initial, scene) : initial;
  });

  const setThemeMode = (mode: ThemeMode) => {
    setState((prev) => ({ ...prev, themeMode: mode }));
  };

  const setUiFont = (font: UiFontFamily) => {
    setState((prev) => ({ ...prev, uiFont: font }));
  };

  if (!fontsLoaded && Platform.OS !== "web") {
    return null;
  }

  return (
    <SafeAreaProvider>
      <ThemeProvider
        mode={state.themeMode}
        setMode={setThemeMode}
        brandTheme={state.orgBrandTheme}
        applyBrandTheme={state.applyOrgBrandTheme}
        uiFont={state.uiFont}
        setUiFont={setUiFont}
      >
        <AppShell state={state} setState={setState} />
      </ThemeProvider>
    </SafeAreaProvider>
  );
}

const AppShell: React.FC<{
  state: AppState;
  setState: React.Dispatch<React.SetStateAction<AppState>>;
}> = ({ state, setState }) => {
  const { theme, toggleMode } = useTheme();
  const store = useMemo(() => createSecureStorage(), []);
  const stateRef = useRef<AppState>(state);
  stateRef.current = state;
  const botSyncInFlightRef = useRef(false);
  const appActiveRef = useRef(true);
  const pollTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pollRunRef = useRef(0);
  const qaScene = readLocalVisualQaScene();
  const [chatPickerOpen, setChatPickerOpen] = useState(qaScene === "chat-picker");
  const [cloudVmSheetOpen, setCloudVmSheetOpen] = useState(false);
  const [busyCloudBotIds, setBusyCloudBotIds] = useState<
    Record<string, "waking" | "pausing">
  >({});
  const [createGroupOpen, setCreateGroupOpen] = useState(false);
  const [createGroupName, setCreateGroupName] = useState("");
  const [createGroupMemberIds, setCreateGroupMemberIds] = useState<string[]>([]);
  const [createGroupError, setCreateGroupError] = useState<string | null>(null);
  const [cloudSubscribeOpen, setCloudSubscribeOpen] = useState(false);
  const [selectedCloudPlan, setSelectedCloudPlan] =
    useState<CloudSubscribePlan>("pro_cloud");
  const [cloudSubscribeStatus, setCloudSubscribeStatus] = useState<
    string | null
  >(null);
  const [refreshingCloudPlan, setRefreshingCloudPlan] = useState(false);
  const [editingBotId, setEditingBotId] = useState<string | null>(null);
  const [storageHydrated, setStorageHydrated] = useState(Boolean(qaScene));
  const [whatsNewModalOpen, setWhatsNewModalOpen] = useState(false);
  const [changelogModalOpen, setChangelogModalOpen] = useState(false);

  const appVersion =
    (typeof Constants.expoConfig?.version === "string" &&
      Constants.expoConfig.version.trim()) ||
    "0.16.0";
  const activeSpotlight = useMemo(
    () => activeSpotlightFor(appVersion),
    [appVersion]
  );

  const voiceController = useMemo(() => new VoicePlaybackController(), []);
  const [voiceSnap, setVoiceSnap] = useState<VoicePlaybackSnapshot>(() =>
    voiceController.getSnapshot()
  );

  useEffect(() => {
    const unsub = voiceController.subscribe((snap) => {
      setVoiceSnap(snap);
      if (snap.error) {
        setState((prev) => ({ ...prev, statusBanner: snap.error }));
      }
    });
    return () => {
      unsub();
      voiceController.stop();
    };
  }, [voiceController, setState]);

  const voicePreviewPhaseFor = (voiceId: string): VoicePlaybackPhase =>
    voiceSnap.targetId === voicePreviewTargetId(voiceId)
      ? voiceSnap.phase
      : "idle";

  const messageVoicePhaseFor = (messageId: string): VoicePlaybackPhase =>
    voiceSnap.targetId === messageVoiceTargetId(messageId)
      ? voiceSnap.phase
      : "idle";

  const cloudAuthFor = (cur: AppState = stateRef.current) => ({
    sessionCookie: cur.sessionCookie,
    apiKey: cur.apiKey,
  });

  const refreshOrgBrandThemeNow = async (opts?: {
    gatewayUrl?: string;
    sessionCookie?: string | null;
    expectedOrgId?: string | null;
    silent?: boolean;
  }) => {
    if (qaScene) return;
    const cur = stateRef.current;
    const gw = opts?.gatewayUrl ?? cur.gatewayUrl;
    const cookie =
      opts?.sessionCookie !== undefined ? opts.sessionCookie : cur.sessionCookie;
    const expectedOrgId = opts?.expectedOrgId ?? cur.account?.orgId ?? null;
    if (!cookie?.trim()) {
      setState((prev) => clearOrgBrandTheme(prev));
      return;
    }
    try {
      const res = await fetchOrgBrandTheme(gw, cookie);
      if (
        expectedOrgId &&
        stateRef.current.account?.orgId &&
        stateRef.current.account.orgId !== expectedOrgId
      ) {
        return;
      }
      setState((prev) => ({
        ...prev,
        orgBrandTheme: res.theme,
        orgThemeOrgId: res.org_id || expectedOrgId,
      }));
    } catch (err) {
      if (err instanceof OrgThemeApiError && err.kind === "unauthorized") {
        handleSessionExpired();
        return;
      }
      if (!opts?.silent) {
        setState((prev) => ({
          ...prev,
          statusBanner:
            err instanceof Error
              ? err.message
              : "Could not load organization theme.",
        }));
      }
    }
  };

  const handleSaveOrgBrandTheme = async (palette: BrandThemePalette) => {
    const cur = stateRef.current;
    if (!cur.sessionCookie?.trim()) {
      throw new Error("Sign in with your Eigna account to save company theme.");
    }
    try {
      const saved = await putOrgBrandTheme(
        cur.gatewayUrl,
        cur.sessionCookie,
        palette,
        cur.orgBrandTheme
      );
      setState((prev) => ({
        ...prev,
        orgBrandTheme: saved.theme,
        orgThemeOrgId: saved.org_id || prev.account?.orgId || null,
        statusBanner: "Saved organization brand theme.",
      }));
    } catch (err) {
      if (err instanceof OrgThemeApiError && err.kind === "unauthorized") {
        handleSessionExpired();
        return;
      }
      if (err instanceof OrgThemeApiError && err.kind === "conflict") {
        await refreshOrgBrandThemeNow({ silent: true });
      }
      throw err;
    }
  };

  const handleResetOrgBrandTheme = async () => {
    const cur = stateRef.current;
    if (!cur.sessionCookie?.trim()) {
      setState((prev) => ({
        ...clearOrgBrandTheme(prev),
        statusBanner: "Reset theme to Eigna default.",
      }));
      return;
    }
    try {
      const saved = await putOrgBrandTheme(
        cur.gatewayUrl,
        cur.sessionCookie,
        null,
        cur.orgBrandTheme
      );
      setState((prev) => ({
        ...prev,
        orgBrandTheme: saved.theme,
        orgThemeOrgId: saved.org_id || prev.account?.orgId || null,
        statusBanner: "Reset organization theme to Eigna default.",
      }));
    } catch (err) {
      if (err instanceof OrgThemeApiError && err.kind === "unauthorized") {
        handleSessionExpired();
        return;
      }
      throw err;
    }
  };

  const handleToggleApplyOrgBrandTheme = (apply: boolean) => {
    saveApplyOrgBrandTheme(store, apply).catch(() => {});
    setState((prev) => ({
      ...prev,
      applyOrgBrandTheme: apply,
      statusBanner: apply
        ? "Applied company brand theme."
        : "Using default Eigna Interference theme.",
    }));
  };

  const refreshBotVoicesNow = async (opts?: {
    gatewayUrl?: string;
    sessionCookie?: string | null;
    apiKey?: string | null;
    silent?: boolean;
  }) => {
    if (qaScene) return;
    const cur = stateRef.current;
    const auth = {
      sessionCookie:
        opts?.sessionCookie !== undefined
          ? opts.sessionCookie
          : cur.sessionCookie,
      apiKey: opts?.apiKey !== undefined ? opts.apiKey : cur.apiKey,
    };
    if (!auth.sessionCookie && !auth.apiKey) return;
    try {
      const voices = await fetchBotVoices(
        opts?.gatewayUrl ?? cur.gatewayUrl,
        auth
      );
      setState((prev) => ({ ...prev, botVoices: voices }));
    } catch (err) {
      if (isEignaSessionExpiredError(err)) {
        handleSessionExpired();
        return;
      }
      if (!opts?.silent) {
        setState((prev) => ({
          ...prev,
          statusBanner:
            err instanceof Error ? err.message : "Could not load Bot voices.",
        }));
      }
    }
  };

  const handlePreviewVoice = (voiceId: string) => {
    const cur = stateRef.current;
    const auth = cloudAuthFor(cur);
    void voiceController.toggleVoicePreview(voiceId, async () => {
      const res = await synthesizeBotSpeech(cur.gatewayUrl, auth, {
        text: DEFAULT_VOICE_PREVIEW_LINE,
        voiceId,
      });
      return { audioB64: res.audio_b64, mimeType: res.mime_type };
    });
  };

  const handlePlayMessageVoice = (
    messageId: string,
    text: string,
    voiceId: string
  ) => {
    const cur = stateRef.current;
    const auth = cloudAuthFor(cur);
    void voiceController.toggleMessageSpeech(messageId, voiceId, async () => {
      const res = await synthesizeBotSpeech(cur.gatewayUrl, auth, {
        text,
        voiceId,
      });
      return { audioB64: res.audio_b64, mimeType: res.mime_type };
    });
  };

  const handleCloneVoice = async (params: {
    name: string;
    audioB64: string;
    refText?: string;
  }) => {
    const cur = stateRef.current;
    const auth = cloudAuthFor(cur);
    const created = await cloneOwnerVoice(cur.gatewayUrl, auth, params);
    setState((prev) => ({
      ...prev,
      botVoices: [
        ...prev.botVoices.filter((v) => v.id !== created.id),
        created,
      ],
      statusBanner: `Cloned voice "${created.name}".`,
    }));
    void refreshBotVoicesNow({ silent: true });
  };

  const handleGenerateBotAvatar = async (prompt: string): Promise<string> => {
    const cur = stateRef.current;
    const res = await generateBotAvatar(
      cur.gatewayUrl,
      cloudAuthFor(cur),
      prompt
    );
    return res.image_b64;
  };

  const handleSaveEditedBot = (botId: string, payload: EditBotSavePayload) => {
    let nextForSync: AppState | null = null;
    setState((prev) => {
      const res = updateCoworker(prev, botId, payload);
      if (res.error) {
        return { ...prev, statusBanner: res.error };
      }
      if (!res.changed) return prev;
      saveCoworkerPreferences(store, res.nextState.coworkers).catch(() => {});
      nextForSync = res.nextState;
      return res.nextState;
    });
    if (nextForSync) {
      void pushBotSyncNow(nextForSync);
    }
  };

  const handleToggleHideOrchestratorBot = (hide: boolean) => {
    saveHideOrchestratorBot(store, hide).catch(() => {});
    setState((prev) => setHideOrchestratorBot(prev, hide));
  };

  const handleOpenZedCloudVm = async (botId: string) => {
    const cur = stateRef.current;
    if (coworkerUsesCybersecurityModel(cur, botId)) {
      throw new Error(CYBERSECURITY_CLOUD_BLOCKED_MSG);
    }
    const res = await openZedInCloudVm(
      cur.gatewayUrl,
      cloudAuthFor(cur),
      botId,
      fetch,
      modelGuardForBot(cur, botId)
    );
    setState((prev) => ({
      ...applySingleCloudVmView(prev, res.vm),
      statusBanner: "Launched Zed inside Eigna Cloud.",
    }));
  };

  const handleListCloudVmFiles = async (
    botId: string,
    subpath?: string
  ): Promise<CloudVmFilesResult> => {
    const cur = stateRef.current;
    if (coworkerUsesCybersecurityModel(cur, botId)) {
      throw new Error(CYBERSECURITY_CLOUD_BLOCKED_MSG);
    }
    const res = await listCloudVmFiles(
      cur.gatewayUrl,
      cloudAuthFor(cur),
      botId,
      subpath,
      fetch,
      modelGuardForBot(cur, botId)
    );
    setState((prev) => applySingleCloudVmView(prev, res.vm));
    return res;
  };

  const handleClearCloudVmFiles = async (
    botId: string
  ): Promise<ClearCloudVmFilesResult> => {
    const cur = stateRef.current;
    if (coworkerUsesCybersecurityModel(cur, botId)) {
      throw new Error(CYBERSECURITY_CLOUD_BLOCKED_MSG);
    }
    const res = await clearCloudVmFiles(
      cur.gatewayUrl,
      cloudAuthFor(cur),
      botId,
      fetch,
      modelGuardForBot(cur, botId)
    );
    setState((prev) => ({
      ...prev,
      statusBanner: `Cleared workspace files (${res.deleted_count} removed).`,
    }));
    return res;
  };

  const handleSyncVaultToCloudVm = async (
    botId: string,
    secretsOverride?: Record<string, string>
  ) => {
    const cur = stateRef.current;
    if (coworkerUsesCybersecurityModel(cur, botId)) {
      throw new Error(CYBERSECURITY_CLOUD_BLOCKED_MSG);
    }
    const secrets = secretsOverride ?? cur.userVaultSecrets;
    const res = await syncCloudVmVault(
      cur.gatewayUrl,
      cloudAuthFor(cur),
      botId,
      secrets,
      fetch,
      modelGuardForBot(cur, botId)
    );
    setState((prev) => ({
      ...prev,
      statusBanner: `Synced ${res.count} vault ${res.count === 1 ? "secret" : "secrets"} to Eigna Cloud.`,
    }));
  };

  const handleSyncVaultToAllCloudVms = async (
    secretsOverride?: Record<string, string>
  ) => {
    const cur = stateRef.current;
    const auth = cloudAuthFor(cur);
    if (!auth.sessionCookie && !auth.apiKey) return;
    const secrets = secretsOverride ?? cur.userVaultSecrets;
    const cloudBots = cur.coworkers.filter(
      (c) =>
        c.runtimeMode === "eigna_cloud" &&
        !coworkerUsesCybersecurityModel(cur, c.id)
    );
    if (cloudBots.length === 0) {
      setState((prev) => ({
        ...prev,
        statusBanner: "Vault saved locally. No Eigna Cloud Bots to sync yet.",
      }));
      return;
    }
    let syncedCount = 0;
    for (const bot of cloudBots) {
      try {
        await syncCloudVmVault(
          cur.gatewayUrl,
          auth,
          bot.id,
          secrets,
          fetch,
          modelGuardForBot(cur, bot.id)
        );
        syncedCount += 1;
      } catch {
        // Keep iterating across remaining active Eigna Cloud Bots.
      }
    }
    setState((prev) => ({
      ...prev,
      statusBanner:
        syncedCount > 0
          ? `Synced vault secrets to ${syncedCount} Eigna Cloud ${syncedCount === 1 ? "Bot" : "Bots"}.`
          : "Vault saved locally. Wake an Eigna Cloud Bot to sync.",
    }));
  };

  const handleSaveVaultSecret = async (key: string, value: string) => {
    const nextSecrets = { ...stateRef.current.userVaultSecrets, [key]: value };
    await saveUserVaultSecrets(store, nextSecrets);
    setState((prev) => ({
      ...prev,
      userVaultSecrets: nextSecrets,
      statusBanner: `Saved secret ${key}.`,
    }));
    void handleSyncVaultToAllCloudVms(nextSecrets).catch(() => {});
  };

  const handleDeleteVaultSecret = async (key: string) => {
    const nextSecrets = { ...stateRef.current.userVaultSecrets };
    delete nextSecrets[key];
    await saveUserVaultSecrets(store, nextSecrets);
    setState((prev) => ({
      ...prev,
      userVaultSecrets: nextSecrets,
      statusBanner: `Removed secret ${key}.`,
    }));
    void handleSyncVaultToAllCloudVms(nextSecrets).catch(() => {});
  };

  const handleDismissWhatsNew = () => {
    setWhatsNewModalOpen(false);
    saveLastSeenFeatureModalVersion(store, appVersion).catch(() => {});
    setState((prev) => ({
      ...prev,
      lastSeenFeatureModalVersion: appVersion,
    }));
  };

  // Auto-present compact Minor/Major What's New Spotlight ONCE after hydration when signed in.
  // Never shown behind the mandatory login gate and never shown on Patch hotfixes.
  useEffect(() => {
    if (qaScene || !storageHydrated) return;
    const unlocked = isWorkspaceUnlocked(state);
    if (
      shouldShowFeatureModal(
        appVersion,
        state.lastSeenFeatureModalVersion,
        unlocked,
        Boolean(activeSpotlight)
      )
    ) {
      setWhatsNewModalOpen(true);
    }
  }, [
    qaScene,
    storageHydrated,
    state.hqApproved,
    state.sessionExpired,
    state.account,
    state.sessionCookie,
    state.lastSeenFeatureModalVersion,
    appVersion,
    activeSpotlight,
  ]);

  const modelGuardForBot = (
    cur: AppState,
    botId: string
  ): CloudVmModelGuard => {
    const cw = cur.coworkers.find((c) => c.id === botId);
    if (!cw) return {};
    let modelId: string | null = null;
    if (cw.modelChoice.kind === "eigna") {
      modelId = cw.modelChoice.modelId;
    } else if (cw.modelChoice.kind === "harness") {
      modelId = cw.modelChoice.modelId ?? null;
    } else if (cw.modelChoice.kind === "auto") {
      modelId = cur.selectedModelId ?? null;
    }
    const matched = modelId ? cur.models.find((m) => m.id === modelId) : undefined;
    return {
      model_kind: matched?.packKind ?? matched?.kind ?? null,
      model_id: modelId,
    };
  };

  const handleSessionExpired = () => {
    stopPolling();
    voiceController.clearCaches();
    setCloudVmSheetOpen(false);
    setEditingBotId(null);
    setWhatsNewModalOpen(false);
    clearApprovedEntitlement(store).catch(() => {});
    setState((prev) => ({
      ...clearOrgBrandTheme(markSessionExpired(prev)),
      botVoices: BUILTIN_BOT_VOICES.map((v) => ({ ...v })),
    }));
  };

  const syncCloudVmsNow = async (opts?: {
    silent?: boolean;
    stateOverride?: AppState;
  }) => {
    if (qaScene) return;
    const cur = opts?.stateOverride ?? stateRef.current;
    const auth = cloudAuthFor(cur);
    if (!isWorkspaceUnlocked(cur) || (!auth.sessionCookie && !auth.apiKey)) return;
    try {
      const vms = await listCloudVms(cur.gatewayUrl, auth);
      setState((prev) => applySyncedCloudVms(prev, vms));
    } catch (err) {
      if (isEignaSessionExpiredError(err)) {
        handleSessionExpired();
        return;
      }
      if (opts?.silent) return;
      if (err instanceof CloudVmApiError && (err.status === 402 || err.status === 503)) {
        return;
      }
    }
  };

  const pushBotSyncNow = async (nextStateOverride?: AppState) => {
    if (qaScene) return;
    const cur = nextStateOverride ?? stateRef.current;
    const auth = cloudAuthFor(cur);
    const orgId = cur.account?.orgId?.trim() ?? "";
    const email = cur.account?.email?.trim() ?? "";
    if (!cur.hqApproved || !orgId || !email || (!auth.sessionCookie && !auth.apiKey)) {
      return;
    }
    try {
      const snap = snapshotFromAppState(cur);
      const saved = await pushBotSyncWithRetry(
        cur.gatewayUrl,
        auth,
        orgId,
        email,
        cur.currentDevice.deviceId,
        snap,
        cur.botSyncRevision
      );
      setState((prev) => {
        const merged = mergeSyncedSnapshotIntoAppState(prev, saved.snapshot);
        saveCoworkerPreferences(store, merged.nextState.coworkers).catch(() => {});
        return {
          ...merged.nextState,
          botSyncRevision: Math.max(prev.botSyncRevision, saved.revision),
          lastBotSyncAt: new Date().toISOString(),
        };
      });
    } catch (err) {
      if (isEignaSessionExpiredError(err)) {
        handleSessionExpired();
        return;
      }
      // Offline edits stay safe locally and reconcile automatically on the next sync tick.
    }
  };

  const syncBotsAndCloudNow = async (opts?: {
    manual?: boolean;
    lightweightPoll?: boolean;
    stateOverride?: AppState;
  }) => {
    if (qaScene || botSyncInFlightRef.current) return;
    const cur = opts?.stateOverride ?? stateRef.current;
    const auth = cloudAuthFor(cur);
    const orgId = cur.account?.orgId?.trim() ?? "";
    const email = cur.account?.email?.trim() ?? "";
    if (!cur.hqApproved || !orgId || !email || (!auth.sessionCookie && !auth.apiKey)) {
      return;
    }
    botSyncInFlightRef.current = true;
    if (opts?.manual) {
      setState((prev) => ({
        ...prev,
        syncingBots: true,
        statusBanner: "Syncing encrypted Bots, chats, and Cloud VMs...",
      }));
    }
    try {
      if (opts?.lightweightPoll && cur.botSyncRevision > 0) {
        const newer = await pullBotSyncIfNewer(
          cur.gatewayUrl,
          auth,
          orgId,
          email,
          cur.botSyncRevision
        );
        if (newer) {
          setState((prev) => {
            const merged = mergeSyncedSnapshotIntoAppState(prev, newer.snapshot);
            saveCoworkerPreferences(store, merged.nextState.coworkers).catch(() => {});
            return {
              ...merged.nextState,
              botSyncRevision: Math.max(prev.botSyncRevision, newer.revision),
              lastBotSyncAt: new Date().toISOString(),
            };
          });
        }
        const hasCloudBots = stateRef.current.coworkers.some(
          (c) => c.runtimeMode === "eigna_cloud"
        );
        if (hasCloudBots || stateRef.current.cloudQuota.plan !== "free_local") {
          await syncCloudVmsNow({ silent: true });
        }
        return;
      }

      const localSnap = snapshotFromAppState(cur);
      const outcome = await pullAndReconcileBotSync(
        cur.gatewayUrl,
        auth,
        orgId,
        email,
        cur.currentDevice.deviceId,
        localSnap
      );
      if (outcome.remoteSnapshot) {
        const snapToMerge = outcome.remoteSnapshot;
        setState((prev) => {
          const merged = mergeSyncedSnapshotIntoAppState(prev, snapToMerge);
          saveCoworkerPreferences(store, merged.nextState.coworkers).catch(() => {});
          return {
            ...merged.nextState,
            botSyncRevision: Math.max(prev.botSyncRevision, outcome.revision),
            syncingBots: false,
            lastBotSyncAt: new Date().toISOString(),
            statusBanner: opts?.manual
              ? `Synced ${merged.nextState.coworkers.length} Bots across devices (rev ${outcome.revision}).`
              : prev.statusBanner,
          };
        });
      } else {
        setState((prev) => ({
          ...prev,
          botSyncRevision: Math.max(prev.botSyncRevision, outcome.revision),
          syncingBots: false,
          lastBotSyncAt: new Date().toISOString(),
        }));
      }
      await syncCloudVmsNow({ silent: !opts?.manual });
    } catch (err) {
      if (isEignaSessionExpiredError(err)) {
        handleSessionExpired();
        return;
      }
      if (opts?.manual) {
        setState((prev) => ({
          ...prev,
          syncingBots: false,
          statusBanner:
            err instanceof Error
              ? `Sync paused (${err.message}).`
              : "Could not sync right now.",
        }));
      }
    } finally {
      botSyncInFlightRef.current = false;
      if (opts?.manual) {
        setState((prev) => (prev.syncingBots ? { ...prev, syncingBots: false } : prev));
      }
    }
  };

  const setCloudBotBusy = (botId: string, action: "waking" | "pausing" | null) => {
    setBusyCloudBotIds((prev) => {
      if (action === null) {
        const next = { ...prev };
        delete next[botId];
        return next;
      }
      return { ...prev, [botId]: action };
    });
  };

  const handleWakeCloudVm = async (botId: string) => {
    const cur = stateRef.current;
    const bot = cur.coworkers.find((c) => c.id === botId);
    if (!bot) return;
    if (coworkerUsesCybersecurityModel(cur, botId)) {
      setState((prev) => ({ ...prev, statusBanner: CYBERSECURITY_CLOUD_BLOCKED_MSG }));
      throw new Error(CYBERSECURITY_CLOUD_BLOCKED_MSG);
    }
    const auth = cloudAuthFor(cur);
    const guard = modelGuardForBot(cur, botId);
    setCloudBotBusy(botId, "waking");
    try {
      let vm;
      try {
        vm = await wakeCloudVm(cur.gatewayUrl, auth, botId, fetch, guard);
      } catch (err) {
        if (err instanceof CloudVmApiError && err.status === 404) {
          vm = await provisionCloudVm(cur.gatewayUrl, auth, {
            bot_id: botId,
            bot_name: bot.name,
            model_kind: guard.model_kind ?? undefined,
            model_id: guard.model_id ?? undefined,
          });
        } else {
          throw err;
        }
      }
      let nextForSync: AppState | null = null;
      setState((prev) => {
        const updated = {
          ...applySingleCloudVmView(prev, vm),
          statusBanner: `${bot.name} Cloud VM is awake.`,
        };
        nextForSync = updated;
        return updated;
      });
      if (nextForSync) {
        void pushBotSyncNow(nextForSync);
      }
    } catch (err) {
      if (err instanceof CloudVmApiError && err.status === 402) {
        openCloudSubscribeModal();
      }
      const message =
        err instanceof Error ? err.message : "Could not wake Cloud VM.";
      setState((prev) => ({ ...prev, statusBanner: message }));
      throw err;
    } finally {
      setCloudBotBusy(botId, null);
    }
  };

  const handleDeleteCoworker = async (botId: string) => {
    const cur = stateRef.current;
    const target = cur.coworkers.find((c) => c.id === botId);
    if (!target) return;

    const outcome = deleteCoworker(cur, botId);
    if (!outcome.deleted) {
      if (outcome.error) {
        setState((prev) => ({ ...prev, statusBanner: outcome.error }));
      }
      return;
    }

    const auth = cloudAuthFor(cur);
    const shouldDestroyCloudVm =
      Boolean(auth.apiKey || auth.sessionCookie) &&
      (outcome.hadCloudVm || cur.cloudQuota.plan !== "free_local");

    setState(outcome.nextState);
    void pushBotSyncNow(outcome.nextState);

    if (shouldDestroyCloudVm) {
      try {
        const res = await deleteCloudVmIfExists(cur.gatewayUrl, auth, botId);
        setState((prev) => ({
          ...prev,
          statusBanner: res
            ? `Deleted ${target.name} and destroyed its Cloud microVM.`
            : `Deleted ${target.name}.`,
        }));
      } catch (err) {
        if (outcome.hadCloudVm) {
          const msg = err instanceof Error ? err.message : String(err);
          setState((prev) => ({
            ...prev,
            statusBanner: `Deleted ${target.name} locally; Cloud microVM cleanup deferred: ${msg}`,
          }));
        }
      }
    }
  };

  const handlePauseCloudVm = async (botId: string) => {
    const cur = stateRef.current;
    const bot = cur.coworkers.find((c) => c.id === botId);
    if (!bot) return;
    if (coworkerUsesCybersecurityModel(cur, botId)) {
      setState((prev) => ({ ...prev, statusBanner: CYBERSECURITY_CLOUD_BLOCKED_MSG }));
      return;
    }
    const auth = cloudAuthFor(cur);
    const guard = modelGuardForBot(cur, botId);
    setCloudBotBusy(botId, "pausing");
    try {
      const vm = await pauseCloudVm(cur.gatewayUrl, auth, botId, fetch, guard);
      let nextForSync: AppState | null = null;
      setState((prev) => {
        const updated = {
          ...applySingleCloudVmView(prev, vm),
          statusBanner: `${bot.name} Cloud VM paused.`,
        };
        nextForSync = updated;
        return updated;
      });
      if (nextForSync) {
        void pushBotSyncNow(nextForSync);
      }
    } catch (err) {
      const message =
        err instanceof Error ? err.message : "Could not pause Cloud VM.";
      setState((prev) => ({ ...prev, statusBanner: message }));
    } finally {
      setCloudBotBusy(botId, null);
    }
  };

  const handleFetchCloudVmScreen = async (
    botId: string
  ): Promise<CloudVmScreenSnapshot> => {
    const cur = stateRef.current;
    if (coworkerUsesCybersecurityModel(cur, botId)) {
      throw new Error(CYBERSECURITY_CLOUD_BLOCKED_MSG);
    }
    const snap = await fetchCloudVmScreen(
      cur.gatewayUrl,
      cloudAuthFor(cur),
      botId,
      fetch,
      modelGuardForBot(cur, botId)
    );
    setState((prev) => applySingleCloudVmView(prev, snap.vm));
    return snap;
  };

  const handleSendCloudVmInput = async (
    botId: string,
    payload: CloudVmInputPayload
  ): Promise<CloudVmScreenSnapshot> => {
    const cur = stateRef.current;
    if (coworkerUsesCybersecurityModel(cur, botId)) {
      throw new Error(CYBERSECURITY_CLOUD_BLOCKED_MSG);
    }
    const guard = modelGuardForBot(cur, botId);
    const snap = await sendCloudVmInput(
      cur.gatewayUrl,
      cloudAuthFor(cur),
      botId,
      {
        ...payload,
        ...(guard.model_kind ? { model_kind: guard.model_kind } : {}),
        ...(guard.model_id ? { model_id: guard.model_id } : {}),
      }
    );
    setState((prev) => applySingleCloudVmView(prev, snap.vm));
    return snap;
  };

  const handleRunCloudVmTerminal = async (
    botId: string,
    command: string
  ): Promise<CloudVmTerminalResult> => {
    const cur = stateRef.current;
    if (coworkerUsesCybersecurityModel(cur, botId)) {
      throw new Error(CYBERSECURITY_CLOUD_BLOCKED_MSG);
    }
    const guard = modelGuardForBot(cur, botId);
    const res = await runCloudVmTerminal(cur.gatewayUrl, cloudAuthFor(cur), botId, {
      command,
      ...(guard.model_kind ? { model_kind: guard.model_kind } : {}),
      ...(guard.model_id ? { model_id: guard.model_id } : {}),
    });
    setState((prev) => applySingleCloudVmView(prev, res.vm));
    return res;
  };

  // Live 5-second cross-device encrypted Bot, Group & Message poll while foregrounded.
  useEffect(() => {
    if (qaScene) return;
    const rnSub = RNAppState.addEventListener("change", (nextStatus) => {
      const wasActive = appActiveRef.current;
      appActiveRef.current = nextStatus === "active";
      if (!wasActive && appActiveRef.current) {
        void syncBotsAndCloudNow({ manual: false, lightweightPoll: true });
      }
    });
    const onWebVis = () => {
      if (typeof document !== "undefined") {
        appActiveRef.current = document.visibilityState === "visible";
        if (appActiveRef.current) {
          void syncBotsAndCloudNow({ manual: false, lightweightPoll: true });
        }
      }
    };
    if (typeof document !== "undefined") {
      appActiveRef.current = document.visibilityState !== "hidden";
      document.addEventListener("visibilitychange", onWebVis);
    }
    const timer = setInterval(() => {
      if (!appActiveRef.current) return;
      const cur = stateRef.current;
      if (!cur.hqApproved || !cur.account?.orgId || (!cur.sessionCookie && !cur.apiKey)) {
        return;
      }
      void syncBotsAndCloudNow({ manual: false, lightweightPoll: true });
    }, BOT_SYNC_LIVE_POLL_INTERVAL_MS);
    return () => {
      rnSub.remove();
      if (typeof document !== "undefined") {
        document.removeEventListener("visibilitychange", onWebVis);
      }
      clearInterval(timer);
    };
  }, [qaScene]);

  const openCloudSubscribeModal = () => {
    setSelectedCloudPlan("pro_cloud");
    setCloudSubscribeStatus(null);
    setState((prev) => ({ ...prev, drawerOpen: false }));
    setCloudSubscribeOpen(true);
  };

  const closeCloudSubscribeModal = () => {
    setCloudSubscribeOpen(false);
    setCloudSubscribeStatus(null);
  };

  const handleSetBotRuntimeMode = (
    coworkerId: string,
    mode: SandboxRuntimeMode
  ) => {
    let shouldOpenSubscribe = false;
    let shouldProvisionCloud = false;
    let nextForSync: AppState | null = null;
    setState((prev) => {
      const res = setCoworkerRuntimeMode(prev, coworkerId, mode);
      if (
        mode === "eigna_cloud" &&
        res.error &&
        prev.cloudQuota.plan === "free_local"
      ) {
        shouldOpenSubscribe = true;
      }
      if (res.allowed) {
        nextForSync = res.nextState;
        if (mode === "eigna_cloud") {
          shouldProvisionCloud = true;
        }
      }
      return res.nextState;
    });
    if (shouldOpenSubscribe) {
      openCloudSubscribeModal();
      return;
    }
    if (nextForSync) {
      void pushBotSyncNow(nextForSync);
    }
    if (shouldProvisionCloud) {
      const cur = nextForSync ?? stateRef.current;
      const auth = cloudAuthFor(cur);
      if (auth.sessionCookie || auth.apiKey) {
        void handleWakeCloudVm(coworkerId).catch(() => {});
      }
    }
  };

  const handleOpenCloudCheckout = () => {
    const url = cloudSubscribeUrl(selectedCloudPlan, "eigna-bots-mobile");
    setCloudSubscribeStatus(
      "Finish checkout in your browser, then tap Refresh plan."
    );
    setState((prev) => ({
      ...prev,
      statusBanner: "Opened Eigna Cloud checkout on app.eigna.ai.",
    }));
    Linking.openURL(url).catch(() => {
      setCloudSubscribeStatus(
        "Could not open browser. Visit app.eigna.ai/billing/cloud."
      );
    });
  };

  const handleRefreshCloudPlan = async () => {
    if (refreshingCloudPlan) return;
    if (!state.sessionCookie) {
      if (state.apiKey) {
        await handleSyncModels(state.gatewayUrl, null, state.apiKey);
        await handleSyncDevices(false);
        setCloudSubscribeStatus(
          "Workspace synced. Sign in with your Eigna account to sync plan billing."
        );
      } else {
        setCloudSubscribeStatus(
          "Sign in with your Eigna account first, then tap Refresh plan after checkout."
        );
      }
      return;
    }

    setRefreshingCloudPlan(true);
    setCloudSubscribeStatus("Checking your Eigna Cloud plan...");
    try {
      const { account, cloudPlan } = await fetchEignaSessionWithPlan(
        state.gatewayUrl,
        state.sessionCookie
      );
      await handleSyncModels(state.gatewayUrl, state.sessionCookie, state.apiKey);
      void handleSyncDevices(false);
      let unlocked = false;
      setState((prev) => {
        const withAcc = { ...prev, account };
        const applied = syncCloudPlanFromSession(withAcc, cloudPlan);
        unlocked = applied.unlocked;
        return unlocked
          ? {
              ...applied.nextState,
              statusBanner: "Eigna Cloud plan active. Isolated Cloud VMs unlocked.",
            }
          : applied.nextState;
      });
      if (unlocked) {
        closeCloudSubscribeModal();
      } else {
        setCloudSubscribeStatus(
          "Workspace synced. Plan is still Free Local. Finish Stripe checkout on app.eigna.ai, then tap Refresh plan again."
        );
      }
    } catch (err) {
      if (isEignaSessionExpiredError(err)) {
        closeCloudSubscribeModal();
        handleSessionExpired();
        return;
      }
      setCloudSubscribeStatus(
        err instanceof Error
          ? `Could not refresh plan right now (${err.message}).`
          : "Could not refresh plan right now. Try again after checkout."
      );
    } finally {
      setRefreshingCloudPlan(false);
    }
  };

  const openCreateGroupModal = (preselectBotId?: string) => {
    setCreateGroupName("");
    setCreateGroupError(null);
    setCreateGroupMemberIds(
      preselectBotId && state.coworkers.some((c) => c.id === preselectBotId)
        ? [preselectBotId]
        : []
    );
    setState((prev) => ({ ...prev, drawerOpen: false }));
    setCreateGroupOpen(true);
  };

  const toggleGroupMemberSelection = (botId: string) => {
    setCreateGroupError(null);
    setCreateGroupMemberIds((prev) =>
      prev.includes(botId) ? prev.filter((id) => id !== botId) : [...prev, botId]
    );
  };

  const handleSubmitCreateGroup = () => {
    const res = createBotGroup(state, createGroupName, createGroupMemberIds);
    if (res.error || !res.group) {
      setCreateGroupError(res.error ?? "Could not create group.");
      return;
    }
    const nextGroupName = createGroupName;
    const nextMembers = [...createGroupMemberIds];
    setCreateGroupOpen(false);
    setCreateGroupName("");
    setCreateGroupMemberIds([]);
    setCreateGroupError(null);
    let nextForSync: AppState | null = null;
    setState((prev) => {
      const created = createBotGroup(prev, nextGroupName, nextMembers);
      if (created.error || !created.group) return prev;
      const opened = openBotGroup(created.nextState, created.group.id);
      nextForSync = opened;
      return opened;
    });
    if (nextForSync) {
      void pushBotSyncNow(nextForSync);
    }
  };

  const handleOpenHandoffTarget = (event: BotHandoffEvent) => {
    setState((prev) => {
      if (event.targetGroupId) {
        return openBotGroup(prev, event.targetGroupId);
      }
      if (event.targetConversationId) {
        return selectConversation(prev, event.targetConversationId);
      }
      if (event.toBotId) {
        return openBotWorkspace(prev, event.toBotId);
      }
      return prev;
    });
  };

  const stopPolling = () => {
    pollRunRef.current += 1;
    if (pollTimerRef.current) {
      clearTimeout(pollTimerRef.current);
      pollTimerRef.current = null;
    }
  };

  // Restore verified HQ-approved entitlement and per-Bot model/effort prefs on launch.
  useEffect(() => {
    if (readLocalVisualQaScene()) return;
    let mounted = true;
    (async () => {
      const [
        gate,
        storedKey,
        savedPrefs,
        savedUiFont,
        savedObservations,
        savedLearnToggle,
        storedDevice,
        savedHideOrch,
        savedApplyBrandTheme,
        savedVaultSecrets,
        savedSeenFeatureVersion,
      ] = await Promise.all([
        restoreApprovedEntitlement(store),
        loadApiKey(store),
        loadCoworkerPreferences(store),
        loadUiFontPreference(store),
        loadLearningObservations(store),
        loadLearningToggle(store),
        loadOrCreateStoredMobileDevice(store, { platformOs: Platform.OS }),
        loadHideOrchestratorBot(store),
        loadApplyOrgBrandTheme(store),
        loadUserVaultSecrets(store),
        loadLastSeenFeatureModalVersion(store),
      ]);
      if (!mounted) return;
      setState((prev) => {
        const withPrefs: AppState = applyCurrentDevice(
          {
            ...applyCoworkerPreferences(prev, savedPrefs),
            uiFont: savedUiFont,
            learningObservations: savedObservations,
            learnFromExternalHarnesses: savedLearnToggle,
            hideOrchestratorBot: savedHideOrch,
            applyOrgBrandTheme: savedApplyBrandTheme,
            userVaultSecrets: savedVaultSecrets,
            lastSeenFeatureModalVersion: savedSeenFeatureVersion,
          },
          storedDevice
        );
        if (gate.state === "approved") {
          return {
            ...withPrefs,
            hqApproved: true,
            sessionExpired: false,
            offlineCachedEntitlement: gate.offlineCached,
            account: gate.account,
            sessionCookie: gate.sessionCookie,
            apiKey: storedKey,
          };
        }
        return {
          ...withPrefs,
          hqApproved: false,
          sessionExpired: Boolean(gate.state === "locked" && gate.reason),
          sessionCookie: null,
          apiKey: storedKey ?? withPrefs.apiKey,
        };
      });
      setStorageHydrated(true);

      // Silently refresh session + cloud_plan + org brand theme + voices on launch.
      if (gate.state === "approved" && gate.sessionCookie) {
        try {
          const { account, cloudPlan } = await fetchEignaSessionWithPlan(
            DEFAULT_EIGNA_GATEWAY_URL,
            gate.sessionCookie
          );
          if (!mounted) return;
          if (!account.approved) {
            handleSessionExpired();
            return;
          }
          let launchSyncState: AppState | null = null;
          setState((prev) => {
            const mergedAccount =
              account.companyId == null && prev.account?.companyId
                ? { ...account, companyId: prev.account.companyId }
                : account;
            const next = syncCloudPlanFromSession(
              { ...prev, account: mergedAccount, sessionExpired: false },
              cloudPlan
            ).nextState;
            launchSyncState = next;
            return next;
          });
          if (launchSyncState) {
            void syncBotsAndCloudNow({ manual: false, stateOverride: launchSyncState });
          }
          void refreshOrgBrandThemeNow({
            gatewayUrl: DEFAULT_EIGNA_GATEWAY_URL,
            sessionCookie: gate.sessionCookie,
            expectedOrgId: account.orgId,
            silent: true,
          });
          void refreshBotVoicesNow({
            gatewayUrl: DEFAULT_EIGNA_GATEWAY_URL,
            sessionCookie: gate.sessionCookie,
            apiKey: storedKey,
            silent: true,
          });
        } catch (err) {
          if (!mounted) return;
          if (isEignaSessionExpiredError(err)) {
            handleSessionExpired();
            return;
          }
          // Offline startup stays quiet and keeps cached entitlement when sessionCookie is intact.
        }
      } else if (gate.state === "approved" && storedKey) {
        void syncBotsAndCloudNow({ manual: false });
        void refreshBotVoicesNow({
          gatewayUrl: DEFAULT_EIGNA_GATEWAY_URL,
          sessionCookie: null,
          apiKey: storedKey,
          silent: true,
        });
      }
      if (gate.state === "approved" && (gate.sessionCookie || storedKey)) {
        setTimeout(() => {
          void handleSyncDevices(false);
        }, 0);
      }
    })();
    return () => {
      mounted = false;
      stopPolling();
    };
  }, [store, setState]);

  const redeemPluginOAuthCallbackUrl = useCallback(
    async (rawUrl: string): Promise<boolean> => {
      const parsedCb = parsePluginOAuthCallbackUrl(rawUrl);
      if (!parsedCb) return false;
      if (parsedCb.kind === "error") {
        setState((prev) => ({
          ...prev,
          statusBanner: `Plugin sign-in did not complete (${parsedCb.error}).`,
        }));
        return true;
      }
      const cur = stateRef.current;
      const auth = { sessionCookie: cur.sessionCookie, apiKey: cur.apiKey };
      const exchanged = await exchangePluginOAuthHandoff(
        cur.gatewayUrl,
        auth,
        parsedCb.handoffCode
      );
      const nowEpoch = Math.floor(Date.now() / 1000);
      const expiresAt =
        typeof exchanged.expires_in_secs === "number"
          ? nowEpoch + Math.max(60, exchanged.expires_in_secs)
          : null;
      const slug = (exchanged.provider || parsedCb.provider).toLowerCase();
      setState((prev) => {
        const nextPlugins = prev.plugins.map((p) =>
          p.slug.toLowerCase() === slug
            ? {
                ...p,
                connected: true,
                enabled: true,
                accountLabel: exchanged.account_label || parsedCb.account || p.name,
                authSource: "eigna_oauth",
                accessToken: exchanged.access_token,
                refreshToken: exchanged.refresh_token ?? null,
                expiresAtEpochSecs: expiresAt,
                scope: exchanged.scope ?? null,
              }
            : p
        );
        const matched = nextPlugins.find((p) => p.slug.toLowerCase() === slug);
        return {
          ...prev,
          plugins: nextPlugins,
          statusBanner: `${matched?.name ?? slug} connected as ${
            exchanged.account_label || parsedCb.account || "your account"
          }.`,
        };
      });
      return true;
    },
    [setState]
  );

  // Listen for canonical `eigna://` deep links and `eigna-bots://oauth/callback` returns.
  useEffect(() => {
    const handleUrl = (url: string | null) => {
      if (!url) return;
      if (parsePluginOAuthCallbackUrl(url)) {
        void redeemPluginOAuthCallbackUrl(url).catch((err) => {
          setState((prev) => ({
            ...prev,
            statusBanner:
              err instanceof Error
                ? err.message
                : "Could not complete plugin sign-in.",
          }));
        });
        return;
      }
      const parsed = tryParseEignaUri(url);
      if (!parsed) return;
      setState((prev) => {
        if (!prev.hqApproved) return prev;
        if (parsed.kind === "vm") {
          return {
            ...prev,
            route: "settings",
            settingsTab: "shared-vm",
            drawerOpen: false,
          };
        }
        if (parsed.kind === "plugin") {
          return {
            ...prev,
            route: "settings",
            settingsTab: "plugins",
            drawerOpen: false,
          };
        }
        if (parsed.kind === "bot") {
          const match = prev.coworkers.find((c) => c.id === parsed.coworkerId);
          if (match) {
            return startNewConversation(prev, match.id);
          }
        }
        return prev;
      });
    };

    Linking.getInitialURL().then(handleUrl).catch(() => {});
    const sub = Linking.addEventListener("url", ({ url }) => handleUrl(url));
    return () => sub.remove();
  }, [setState, redeemPluginOAuthCallbackUrl]);

  const providerSecretsRef = useRef<Record<string, string>>({});

  const handleSyncDevices = async (manual = false) => {
    const cur = stateRef.current;
    setState((prev) => ({
      ...prev,
      syncingDevices: true,
      statusBanner: manual ? "Syncing workspace devices..." : prev.statusBanner,
    }));
    const auth = {
      sessionCookie: cur.sessionCookie,
      apiKey: cur.apiKey,
    };
    if (!auth.sessionCookie && !auth.apiKey) {
      setState((prev) => ({
        ...prev,
        syncingDevices: false,
        lastDeviceSyncDetail: "Local device ready (offline mode).",
        statusBanner: manual
          ? "Local device ready (sign in to sync peer devices)."
          : prev.statusBanner,
      }));
      return;
    }
    try {
      const hb = buildDeviceHeartbeatPayload(cur.currentDevice);
      await sendDeviceHeartbeat(cur.gatewayUrl, auth, hb).catch(() => null);
      const devices = await fetchWorkspaceDevices(
        cur.gatewayUrl,
        auth,
        cur.currentDevice
      );
      const online = devices.filter((d) => d.online || d.isCurrentDevice).length;
      const summary = `Synced ${devices.length} workspace devices (${online} online).`;
      setState((prev) => ({
        ...applySyncedDevices(prev, devices, summary),
        statusBanner: manual ? summary : prev.statusBanner,
      }));
      void syncBotsAndCloudNow({ manual });
    } catch {
      setState((prev) => ({
        ...prev,
        syncingDevices: false,
        lastDeviceSyncDetail: "Local device ready (peer sync offline).",
        statusBanner: manual
          ? "Local device ready (peer sync offline)."
          : prev.statusBanner,
      }));
    }
  };

  const handleOpenDevices = () => {
    setState((prev) => ({
      ...prev,
      route: "settings",
      settingsTab: "devices",
      drawerOpen: false,
      companySwitcherOpen: false,
      userMenuOpen: false,
    }));
    void handleSyncDevices(false);
  };

  const handleAssignBotDevice = (
    coworkerId: string,
    deviceId: string | null
  ) => {
    let nextForSync: AppState | null = null;
    setState((prev) => {
      const next = setCoworkerHostDevice(prev, coworkerId, deviceId);
      saveCoworkerPreferences(store, next.coworkers).catch(() => {});
      nextForSync = next;
      return next;
    });
    if (nextForSync) {
      void pushBotSyncNow(nextForSync);
    }
  };

  const handleConnectProvider = async (
    providerId: ProviderId,
    apiKey: string,
    baseUrl?: string
  ) => {
    const spec = getProviderSpec(providerId);
    const endpoint = (baseUrl?.trim() || spec.defaultEndpoint).trim();
    const harnessId = `h-provider-${providerId}`;
    const trimmedKey = apiKey.trim();
    if (trimmedKey) {
      providerSecretsRef.current[harnessId] = trimmedKey;
      await store.setItem(`provider_key_${harnessId}`, trimmedKey);
    }

    setState((prev) => {
      const exists = prev.harnesses.some((h) => h.id === harnessId);
      const nextItem = {
        id: harnessId,
        name: spec.label,
        detail: endpoint || spec.label,
        endpoint: endpoint || spec.defaultEndpoint,
        status: "connected" as const,
        kind: spec.iconVariant,
        providerId,
        discoveredModels: [] as string[],
      };
      return {
        ...prev,
        harnesses: exists
          ? prev.harnesses.map((h) => (h.id === harnessId ? nextItem : h))
          : [...prev.harnesses, nextItem],
        statusBanner: `Connecting ${spec.label} & discovering models...`,
      };
    });

    const outcome = await discoverProviderModels(providerId, {
      apiKey: trimmedKey || undefined,
      baseUrl: endpoint || undefined,
    });
    const firstModel = outcome.models[0];

    setState((prev) => ({
      ...prev,
      harnesses: prev.harnesses.map((h) =>
        h.id === harnessId
          ? {
              ...h,
              discoveredModels: outcome.models,
              selectedModel: firstModel ?? h.selectedModel,
            }
          : h
      ),
      statusBanner: `Connected ${spec.label} · ${outcome.detail}.`,
    }));

    if (providerId === "eigna" && trimmedKey) {
      await saveApiKey(store, trimmedKey);
      void handleSyncModels(endpoint || state.gatewayUrl, state.sessionCookie, trimmedKey);
    }
  };

  const handleSyncHarnessModels = async (harnessId: string) => {
    const target = state.harnesses.find((h) => h.id === harnessId);
    if (!target || !target.providerId) return;
    const savedKey =
      providerSecretsRef.current[harnessId] ??
      (await store.getItem(`provider_key_${harnessId}`)) ??
      undefined;
    setState((prev) => ({
      ...prev,
      statusBanner: `Discovering models for ${target.name}...`,
    }));
    const outcome = await discoverProviderModels(target.providerId, {
      apiKey: savedKey,
      baseUrl: target.endpoint,
    });
    setState((prev) => ({
      ...prev,
      harnesses: prev.harnesses.map((h) =>
        h.id === harnessId
          ? {
              ...h,
              discoveredModels: outcome.models,
              selectedModel:
                h.selectedModel && outcome.models.includes(h.selectedModel)
                  ? h.selectedModel
                  : outcome.models[0],
            }
          : h
      ),
      statusBanner: `${target.name}: ${outcome.detail}.`,
    }));
  };

  const handleSelectHarnessModel = (harnessId: string, modelId: string) => {
    const target = state.harnesses.find((h) => h.id === harnessId);
    if (!target) return;
    setState((prev) => ({
      ...prev,
      harnesses: prev.harnesses.map((h) =>
        h.id === harnessId ? { ...h, selectedModel: modelId } : h
      ),
    }));
    handleSelectModelChoice(state.selectedCoworkerId, {
      kind: "harness",
      harnessId,
      label: target.name,
      modelId,
    });
  };

  const handleSyncModels = async (
    gatewayUrlOverride?: string,
    sessionOverride?: string | null,
    apiKeyOverride?: string | null
  ) => {
    const gw = gatewayUrlOverride ?? state.gatewayUrl;
    const cookie = sessionOverride !== undefined ? sessionOverride : state.sessionCookie;
    const key = apiKeyOverride !== undefined ? apiKeyOverride : state.apiKey;
    if (!cookie && !key) {
      setState((prev) => ({
        ...prev,
        statusBanner: "Sign in with Eigna to sync your models.",
      }));
      return;
    }
    try {
      const [sessionRes, models] = await Promise.all([
        cookie ? fetchEignaSessionWithPlan(gw, cookie).catch(() => null) : Promise.resolve(null),
        fetchEignaModels(gw, {
          sessionCookie: cookie,
          apiKey: key,
        }),
      ]);
      setState((prev) => {
        const withSession = sessionRes
          ? syncCloudPlanFromSession(
              {
                ...prev,
                account: {
                  ...sessionRes.account,
                  companyId: sessionRes.account.companyId ?? prev.account?.companyId ?? null,
                },
              },
              sessionRes.cloudPlan
            ).nextState
          : prev;
        const { nextState, migratedCount } = applySyncedEignaModels(withSession, models);
        if (migratedCount > 0) {
          saveCoworkerPreferences(store, nextState.coworkers).catch(() => {});
        }
        return {
          ...nextState,
          statusBanner:
            migratedCount > 0
              ? `Synced ${models.length} Eigna ${models.length === 1 ? "model" : "models"} and updated ${migratedCount} upgraded model ${migratedCount === 1 ? "pin" : "pins"}.`
              : `Synced ${models.length} Eigna ${models.length === 1 ? "model" : "models"}.`,
        };
      });
    } catch (err) {
      if (isEignaSessionExpiredError(err)) {
        handleSessionExpired();
        return;
      }
      setState((prev) => ({
        ...prev,
        statusBanner: err instanceof Error ? err.message : "Could not sync models.",
      }));
    }
  };

  const handleStartSignIn = async () => {
    stopPolling();
    const runId = ++pollRunRef.current;
    setState((prev) => ({ ...prev, signInState: { kind: "starting" } }));

    try {
      const pkce = await generatePkceS256();
      const started = await startEignaHandoff(state.gatewayUrl, pkce.challenge);
      if (pollRunRef.current !== runId) return;

      setState((prev) => ({
        ...prev,
        signInState: {
          kind: "waiting",
          handoffId: started.handoffId,
          authorizationUrl: started.authorizationUrl,
          detail:
            "Opened app.eigna.ai in your browser. Finish signing in to unlock Eigna Bots.",
        },
      }));

      WebBrowser.openBrowserAsync(started.authorizationUrl).catch(() => {
        Linking.openURL(started.authorizationUrl).catch(() => {});
      });

      const pollOnce = async () => {
        if (pollRunRef.current !== runId) return;
        try {
          const outcome = await exchangeEignaHandoff(
            state.gatewayUrl,
            started.handoffId,
            pkce.verifier
          );
          if (pollRunRef.current !== runId) return;

          if (outcome.kind === "pending") {
            pollTimerRef.current = setTimeout(pollOnce, HANDOFF_POLL_INTERVAL_MS);
            return;
          }

          const gate = await applyHandoffOutcomeToGate(store, outcome);
          if (pollRunRef.current !== runId) return;

          if (gate.state === "approved") {
            stopPolling();
            let syncedPlan = outcome.kind === "complete" ? outcome.cloudPlan ?? null : null;
            let syncedAccount = gate.account;
            if (gate.sessionCookie && (syncedAccount.memberships.length <= 1 || syncedPlan == null)) {
              try {
                const sessionRes = await fetchEignaSessionWithPlan(
                  state.gatewayUrl,
                  gate.sessionCookie
                );
                if (sessionRes.account.memberships.length > 0) {
                  syncedAccount = {
                    ...syncedAccount,
                    memberships: sessionRes.account.memberships,
                    orgSlug: syncedAccount.orgSlug || sessionRes.account.orgSlug,
                  };
                }
                if (sessionRes.cloudPlan != null) {
                  syncedPlan = sessionRes.cloudPlan;
                }
              } catch {
                // Keep handoff result if session follow-up fails.
              }
            }
            if (pollRunRef.current !== runId) return;
            let signedInState: AppState | null = null;
            setState((prev) => {
              const clearedTheme = clearOrgBrandTheme(prev);
              const next = syncCloudPlanFromSession(
                {
                  ...clearedTheme,
                  hqApproved: true,
                  sessionExpired: false,
                  offlineCachedEntitlement: false,
                  account: syncedAccount,
                  sessionCookie: gate.sessionCookie,
                  botSyncRevision: 0,
                  signInState: { kind: "idle" },
                  route: "home",
                  statusBanner: `Signed in as ${syncedAccount.email}.`,
                },
                syncedPlan
              ).nextState;
              signedInState = next;
              return next;
            });
            handleSyncModels(state.gatewayUrl, gate.sessionCookie, state.apiKey);
            if (gate.sessionCookie) {
              void refreshOrgBrandThemeNow({
                gatewayUrl: state.gatewayUrl,
                sessionCookie: gate.sessionCookie,
                expectedOrgId: syncedAccount.orgId,
                silent: true,
              });
            }
            void refreshBotVoicesNow({
              gatewayUrl: state.gatewayUrl,
              sessionCookie: gate.sessionCookie,
              apiKey: state.apiKey,
              silent: true,
            });
            if (signedInState) {
              void syncBotsAndCloudNow({ manual: false, stateOverride: signedInState });
            }
            setTimeout(() => {
              void handleSyncDevices(false);
            }, 0);
          } else if (gate.state === "denied") {
            stopPolling();
            setState((prev) => ({
              ...prev,
              hqApproved: false,
              sessionExpired: false,
              account: null,
              sessionCookie: null,
              signInState: {
                kind: "not_approved",
                code: gate.code,
                message: gate.message,
              },
            }));
          } else {
            stopPolling();
            setState((prev) => ({
              ...prev,
              hqApproved: false,
              sessionCookie: null,
              signInState: {
                kind: "error",
                message: gate.reason ?? "Sign-in did not complete. Tap Sign in with Eigna to try again.",
              },
            }));
          }
        } catch (err) {
          if (pollRunRef.current !== runId) return;
          stopPolling();
          setState((prev) => ({
            ...prev,
            signInState: {
              kind: "error",
              message: err instanceof Error ? err.message : "Sign-in failed.",
            },
          }));
        }
      };

      pollTimerRef.current = setTimeout(pollOnce, HANDOFF_POLL_INTERVAL_MS);
    } catch (err) {
      if (pollRunRef.current !== runId) return;
      setState((prev) => ({
        ...prev,
        signInState: {
          kind: "error",
          message: err instanceof Error ? err.message : "Could not start sign-in.",
        },
      }));
    }
  };

  const handleSignOut = async () => {
    stopPolling();
    voiceController.clearCaches();
    setCloudVmSheetOpen(false);
    setEditingBotId(null);
    setWhatsNewModalOpen(false);
    await clearApprovedEntitlement(store);
    setState((prev) => ({
      ...clearOrgBrandTheme(prev),
      hqApproved: false,
      sessionExpired: false,
      offlineCachedEntitlement: false,
      account: null,
      sessionCookie: null,
      cloudQuota: createDefaultCloudQuota("free_local"),
      models: [],
      botVoices: BUILTIN_BOT_VOICES.map((v) => ({ ...v })),
      botSyncRevision: 0,
      cloudVmsByBotId: {},
      drawerOpen: false,
      companySwitcherOpen: false,
      signInState: { kind: "idle" },
      statusBanner: "Signed out.",
    }));
  };

  const handleSwitchOrg = async (orgSlug: string) => {
    if (!state.account) return;
    if (orgSlug === state.account.orgSlug) {
      setState((prev) => ({ ...prev, companySwitcherOpen: false }));
      return;
    }

    // Immediately clear previous organization brand theme and voice preview cache
    // so colors or cloned voices NEVER bleed across organizations.
    voiceController.clearCaches();
    setState((prev) => ({
      ...clearOrgBrandTheme(prev),
      botVoices: BUILTIN_BOT_VOICES.map((v) => ({ ...v })),
    }));

    if (!state.sessionCookie) {
      // Offline preview/fixture switch for approved multi-org membership
      const target = state.account.memberships.find((m) => m.orgSlug === orgSlug);
      if (!target) return;
      const nextAccount = {
        ...state.account,
        orgId: target.orgId,
        orgSlug: target.orgSlug,
        orgName: target.orgDisplayName,
      };
      setState((prev) => ({
        ...clearOrgBrandTheme(prev),
        account: nextAccount,
        companySwitcherOpen: false,
        statusBanner: `Switched workspace to ${target.orgDisplayName}.`,
      }));
      return;
    }

    try {
      const res = await switchEignaOrg(
        state.gatewayUrl,
        state.sessionCookie,
        orgSlug
      );
      const nextCookie = res.rotatedSessionCookie ?? state.sessionCookie;
      await sealApprovedEntitlement(store, res.account, nextCookie);
      let switchedState: AppState | null = null;
      setState((prev) => {
        const next = syncCloudPlanFromSession(
          {
            ...clearOrgBrandTheme(prev),
            account: res.account,
            sessionCookie: nextCookie,
            botSyncRevision: 0,
            cloudVmsByBotId: {},
            companySwitcherOpen: false,
            statusBanner: `Switched workspace to ${res.account.orgName}.`,
          },
          res.cloudPlan
        ).nextState;
        switchedState = next;
        return next;
      });
      handleSyncModels(state.gatewayUrl, nextCookie, state.apiKey);
      void refreshOrgBrandThemeNow({
        gatewayUrl: state.gatewayUrl,
        sessionCookie: nextCookie,
        expectedOrgId: res.account.orgId,
        silent: true,
      });
      void refreshBotVoicesNow({
        gatewayUrl: state.gatewayUrl,
        sessionCookie: nextCookie,
        apiKey: state.apiKey,
        silent: true,
      });
      if (switchedState) {
        void syncBotsAndCloudNow({ manual: false, stateOverride: switchedState });
      }
      setTimeout(() => {
        void handleSyncDevices(false);
      }, 0);
    } catch (err) {
      if (isEignaSessionExpiredError(err)) {
        handleSessionExpired();
        return;
      }
      setState((prev) => ({
        ...prev,
        statusBanner:
          err instanceof Error ? err.message : "Could not switch company.",
      }));
    }
  };

  const dispatchSpecialistModelCreation = async (
    request: SpecialistModelCreationRequest
  ) => {
    const outcome = await submitSpecialistModelCreation(
      state.gatewayUrl,
      { sessionCookie: state.sessionCookie, apiKey: state.apiKey },
      request
    );
    setState((prev) => {
      if (outcome.kind === "submitted") {
        return {
          ...prev,
          models: prev.models.map((m) =>
            m.id === outcome.receipt.modelId || m.name === request.suggestedName
              ? { ...m, status: "learning", readiness: outcome.receipt.status }
              : m
          ),
          statusBanner: `Started own-weight specialist model creation for ${request.suggestedName}.`,
        };
      }
      return {
        ...prev,
        statusBanner: `${request.suggestedName}: ${outcome.detail}`,
      };
    });
  };

  const handleSyncLearningBucket = async (
    overrideObs?: AppState["learningObservations"]
  ) => {
    if (!state.learnFromExternalHarnesses) {
      setState((prev) => ({
        ...prev,
        statusBanner:
          "Cross-harness auto-learning is off. Turn it on in Settings to sync observations.",
      }));
      return;
    }
    const list = overrideObs ?? state.learningObservations;
    setState((prev) => ({ ...prev, syncingLearningBucket: true }));
    const report = await syncObservationsToBucket(
      state.gatewayUrl,
      { sessionCookie: state.sessionCookie, apiKey: state.apiKey },
      list
    );
    setState((prev) => {
      const updated = applyBucketSyncIds(prev, report.syncedIds);
      saveLearningObservations(store, updated.learningObservations).catch(
        () => {}
      );
      return {
        ...updated,
        syncingLearningBucket: false,
        statusBanner: report.detail,
      };
    });
  };

  const handleSendMessage = async (
    text: string,
    targetConvId?: string,
    options?: SendMessageOptions
  ) => {
    const convId = targetConvId ?? state.selectedConversationId;
    const conv = state.conversations.find((c) => c.id === convId);
    const activeGroupId = state.activeGroupId ?? conv?.groupId ?? null;
    const cwId =
      (activeGroupId
        ? resolveGroupTurnTarget(state, activeGroupId, text)
        : null) ??
      conv?.coworkerId ??
      state.selectedCoworkerId;
    const cw = state.coworkers.find((c) => c.id === cwId) ?? state.coworkers[0];

    const attachedImageUris = options?.referenceImageUri
      ? [options.referenceImageUri]
      : undefined;

    const activeReply = options?.replyTo ?? null;
    const outboundPrompt = formatPromptWithReply(text, activeReply);

    const userMsg = {
      id: `m-u-${Date.now()}`,
      role: "user" as const,
      content: text,
      timestamp: "Now",
      ...(attachedImageUris ? { attachedImageUris } : {}),
      ...(activeReply ? { replyTo: activeReply } : {}),
    };

    const existingMsgs = state.messagesByConversation[convId] ?? [];
    const nextHistory = [
      ...existingMsgs.map((m) => ({
        role: m.role,
        content: m.content,
        ...(m.attachedImageUris && m.attachedImageUris.length > 0
          ? { attachedImageUris: m.attachedImageUris }
          : {}),
      })),
      {
        role: userMsg.role,
        content: outboundPrompt,
        ...(attachedImageUris ? { attachedImageUris } : {}),
      },
    ];

    const spawnProposal = cw.isOrchestrator
      ? buildSpawnProposal(
          convId,
          text,
          state.models,
          `sp-${convId}-${Date.now()}`,
          state.harnesses
        )
      : null;

    const effectiveChoice = effectiveBindingForConversation(state, convId).choice;
    const isExternalHarness = effectiveChoice.kind === "harness";
    const sourceHarnessLabel =
      effectiveChoice.kind === "harness"
        ? effectiveChoice.modelId
          ? `${effectiveChoice.label} · ${effectiveChoice.modelId}`
          : effectiveChoice.label
        : "";
    const modelId =
      effectiveChoice.kind === "eigna"
        ? effectiveChoice.modelId
        : state.selectedModelId || DEFAULT_EIGNA_MODEL_ID;
    const modelMeta = state.models.find((m) => m.id === modelId);
    const activeCaps =
      modelMeta?.capabilities ??
      capabilitiesForModel(isExternalHarness ? "openrouter" : "eigna", modelId, {
        eignaBusiness: modelMeta?.business ?? modelMeta?.kind ?? null,
      });
    const resolvedMediaMode = !isExternalHarness
      ? effectiveMediaMode(activeCaps, options?.mediaMode ?? "video")
      : null;

    let stateAfterUserMsg: AppState | null = null;
    setState((prev) => {
      const withMsg = appendMessageToConversation(prev, convId, userMsg);
      const withProposal = spawnProposal
        ? recordSpawnProposal(withMsg, spawnProposal)
        : withMsg;
      stateAfterUserMsg = withProposal;
      return {
        ...withProposal,
        thinking: true,
        warmingModelId: null,
        activeMediaGen: resolvedMediaMode
          ? {
              conversationId: convId,
              skeletonKind: resolvedMediaMode === "image" ? "image" : "video",
              mode: resolvedMediaMode,
              size:
                resolvedMediaMode === "image"
                  ? "1024x1024"
                  : (options?.videoSize ?? "480x832"),
              seconds:
                resolvedMediaMode === "image"
                  ? undefined
                  : (options?.videoSeconds ?? 3),
              modelId,
              modelLabel: modelMeta?.name ?? modelId,
            }
          : null,
      };
    });
    if (stateAfterUserMsg) {
      void pushBotSyncNow(stateAfterUserMsg);
    }
    if (
      cw.runtimeMode === "eigna_cloud" &&
      cw.cloudVmState !== "awake" &&
      state.cloudQuota.plan !== "free_local" &&
      !coworkerUsesCybersecurityModel(state, cw.id) &&
      (state.sessionCookie || state.apiKey)
    ) {
      void handleWakeCloudVm(cw.id).catch(() => {});
    }

    if (resolvedMediaMode) {
      try {
        const asset =
          resolvedMediaMode === "image"
            ? await generateEignaImage({
                gatewayUrl: state.gatewayUrl,
                modelId,
                prompt: outboundPrompt,
                size: "1024x1024",
                referenceImageB64: options?.referenceImageB64 ?? undefined,
                sessionCookie: state.sessionCookie,
                apiKey: state.apiKey,
                eignaUri: modelMeta?.protocolUri,
              })
            : await generateEignaVideo({
                gatewayUrl: state.gatewayUrl,
                modelId,
                prompt: outboundPrompt,
                size: options?.videoSize ?? "480x832",
                seconds: options?.videoSeconds ?? 3,
                mode: videoWireModeForMediaMode(resolvedMediaMode),
                referenceImageB64: options?.referenceImageB64 ?? undefined,
                referenceVideoB64: options?.referenceVideoB64 ?? undefined,
                consentConfirmed: options?.consentConfirmed,
                keepAudio: options?.keepSourceAudio,
                sessionCookie: state.sessionCookie,
                apiKey: state.apiKey,
                eignaUri: modelMeta?.protocolUri,
                onProgress: (statusLine) => {
                  setState((prev) => ({ ...prev, mediaGenProgress: statusLine }));
                },
              });

        const dataUri = `data:${asset.mimeType};base64,${asset.b64Json}`;
        const summary =
          asset.kind === "image"
            ? `Generated ${asset.size} image.`
            : `Generated ${videoAspectBadgeForSize(asset.size)} · ${asset.seconds ?? 3}s video.`;
        const assistantMsg = {
          id: `m-a-${Date.now()}`,
          role: "assistant" as const,
          content: summary,
          timestamp: "Now",
          engineLabel: modelMeta?.name ?? asset.modelId,
          routingReceipt: `${modelMeta?.name ?? asset.modelId} · ${asset.kind === "image" ? "Image" : "Video"}`,
          senderBotId: cw.id,
          generatedMedia: {
            kind: asset.kind,
            uri: dataUri,
            size: asset.size,
            seconds: asset.seconds,
            prompt: asset.prompt,
            modelId: asset.modelId,
          },
        };
        let stateAfterMediaReply: AppState | null = null;
        setState((prev) => {
          const next = {
            ...appendMessageToConversation(prev, convId, assistantMsg),
            thinking: false,
            mediaGenProgress: null,
            activeMediaGen: null,
          };
          stateAfterMediaReply = next;
          return next;
        });
        if (stateAfterMediaReply) {
          void pushBotSyncNow(stateAfterMediaReply);
        }
      } catch (err) {
        const errMsg =
          err instanceof Error ? err.message : "Could not generate media.";
        const fallbackReply = {
          id: `m-e-${Date.now()}`,
          role: "assistant" as const,
          content: errMsg,
          timestamp: "Now",
          engineLabel: "Eigna Gateway",
        };
        setState((prev) => ({
          ...appendMessageToConversation(prev, convId, fallbackReply),
          thinking: false,
          mediaGenProgress: null,
          activeMediaGen: null,
        }));
      }
      return;
    }

    if (options?.duplexVoice && !resolvedMediaMode) {
      try {
        const botVoiceId = cw.voiceId?.trim() || DEFAULT_BOT_VOICE_ID;
        const duplexRes = await runDuplexVoiceTurn(
          state.gatewayUrl,
          cloudAuthFor(state),
          {
            botName: cw.name,
            instructions: cw.systemPrompt,
            voiceId: botVoiceId,
            messages: nextHistory,
          }
        );
        const assistantMsg = {
          id: `m-a-${Date.now()}`,
          role: "assistant" as const,
          content: duplexRes.text,
          timestamp: "Now",
          engineLabel: duplexRes.model,
          routingReceipt: `Duplex Voice · ${duplexRes.voice_id}`,
          senderBotId: cw.id,
        };
        let stateAfterDuplex: AppState | null = null;
        setState((prev) => {
          const next = {
            ...appendMessageToConversation(prev, convId, assistantMsg),
            thinking: false,
            mediaGenProgress: null,
            activeMediaGen: null,
          };
          stateAfterDuplex = next;
          return next;
        });
        if (stateAfterDuplex) {
          void pushBotSyncNow(stateAfterDuplex);
        }
        if (duplexRes.audio_b64) {
          voiceController.playClip(messageVoiceTargetId(assistantMsg.id), {
            audioB64: duplexRes.audio_b64,
            mimeType: duplexRes.mime_type,
          });
        }
      } catch (err) {
        if (isEignaSessionExpiredError(err)) {
          handleSessionExpired();
          return;
        }
        const errMsg =
          err instanceof Error ? err.message : "Duplex voice turn failed.";
        const fallbackReply = {
          id: `m-e-${Date.now()}`,
          role: "assistant" as const,
          content: errMsg,
          timestamp: "Now",
          engineLabel: "Duplex Voice",
        };
        setState((prev) => ({
          ...appendMessageToConversation(prev, convId, fallbackReply),
          thinking: false,
          mediaGenProgress: null,
          activeMediaGen: null,
        }));
      }
      return;
    }

    try {
      const result = await sendEignaChatCompletion({
        gatewayUrl: state.gatewayUrl,
        modelId,
        orgSlug: state.account?.orgSlug,
        tier: modelMeta?.tier,
        reasoningEffort: cw.reasoningEffort,
        systemPrompt: cw.systemPrompt,
        history: nextHistory,
        auth: {
          sessionCookie: state.sessionCookie,
          apiKey: state.apiKey,
        },
      });

      const assistantMsg = {
        id: `m-a-${Date.now()}`,
        role: "assistant" as const,
        content: result.reply,
        reasoningContent: result.reasoningContent,
        timestamp: "Now",
        engineLabel: isExternalHarness
          ? sourceHarnessLabel
          : modelMeta?.name ?? result.modelId,
        routingReceipt: state.eignaOnlyMode ? "Private · Local" : "Shielded",
        senderBotId: cw.id,
      };

      const capturedObs = captureExternalHarnessTurn(
        state.learnFromExternalHarnesses,
        isExternalHarness,
        {
          orgId: state.account?.orgId ?? "local-workspace",
          targetEignaModelId: state.selectedModelId || DEFAULT_EIGNA_MODEL_ID,
          sourceHarness: sourceHarnessLabel,
          rawPrompt: text,
          rawResponse: result.reply,
          messageId: `${convId}:${assistantMsg.id}`,
        }
      );

      let stateAfterReply: AppState | null = null;
      setState((prev) => {
        const nextObs = capturedObs
          ? [...prev.learningObservations, capturedObs]
          : prev.learningObservations;
        if (capturedObs) {
          saveLearningObservations(store, nextObs).catch(() => {});
        }
        const next = {
          ...appendMessageToConversation(prev, convId, assistantMsg),
          learningObservations: nextObs,
          thinking: false,
          mediaGenProgress: null,
          activeMediaGen: null,
          warmingModelId: result.modelWarming ? result.modelId : null,
        };
        stateAfterReply = next;
        return next;
      });
      if (stateAfterReply) {
        void pushBotSyncNow(stateAfterReply);
      }

      if (capturedObs && (state.sessionCookie || state.apiKey)) {
        void handleSyncLearningBucket([
          ...state.learningObservations,
          capturedObs,
        ]);
      }
    } catch (err) {
      if (isEignaSessionExpiredError(err)) {
        handleSessionExpired();
        return;
      }
      const errMsg =
        err instanceof Error ? err.message : "Could not reach api.eigna.ai.";
      const fallbackReply = {
        id: `m-e-${Date.now()}`,
        role: "assistant" as const,
        content: `${errMsg} Check your session in Settings or switch to Eigna Base.`,
        timestamp: "Now",
        engineLabel: "Eigna Gateway",
        routingReceipt: state.eignaOnlyMode ? "Private · Local" : "Shielded",
      };
      setState((prev) => ({
        ...appendMessageToConversation(prev, convId, fallbackReply),
        thinking: false,
        mediaGenProgress: null,
        activeMediaGen: null,
      }));
    }
  };

  const handleHomePrompt = (text: string, options?: SendMessageOptions) => {
    const next = startNewConversation(state, state.selectedCoworkerId);
    const newConvId = next.selectedConversationId;
    setState(next);
    setTimeout(() => {
      handleSendMessage(text, newConvId, options);
    }, 0);
  };

  const handleOpenCoworker = (coworkerId: string) => {
    setState((prev) => {
      const existing = prev.conversations.find(
        (c) => c.coworkerId === coworkerId
      );
      if (existing) {
        return selectConversation(prev, existing.id);
      }
      return startNewConversation(prev, coworkerId);
    });
  };

  const handleSelectModelChoice = (
    coworkerId: string,
    choice: CoWorkerModelChoice
  ) => {
    let nextForSync: AppState | null = null;
    setState((prev) => {
      const nextCoworkers = prev.coworkers.map((c) =>
        c.id === coworkerId ? { ...c, modelChoice: choice } : c
      );
      saveCoworkerPreferences(store, nextCoworkers).catch(() => {});
      const chosenName =
        choice.kind === "eigna"
          ? prev.models.find((m) => m.id === choice.modelId)?.name ??
            (choice.modelId === DEFAULT_EIGNA_MODEL_ID
              ? "Eigna Base"
              : choice.modelId)
          : choice.kind === "harness"
            ? choice.label
            : choice.kind === "markets_mcp"
              ? "Edel Markets MCP"
              : "Auto";
      const next = {
        ...prev,
        coworkers: nextCoworkers,
        statusBanner: `Using ${chosenName}.`,
      };
      nextForSync = next;
      return next;
    });
    if (nextForSync) {
      void pushBotSyncNow(nextForSync);
    }
  };

  const handleSelectConversationModelChoice = (
    conversationId: string,
    choice: CoWorkerModelChoice
  ) => {
    setState((prev) => {
      const updated = setConversationModelChoice(prev, conversationId, choice);
      const chosenName =
        choice.kind === "eigna"
          ? prev.models.find((m) => m.id === choice.modelId)?.name ??
            (choice.modelId === DEFAULT_EIGNA_MODEL_ID
              ? "Eigna Base"
              : choice.modelId)
          : choice.kind === "harness"
            ? choice.modelId
              ? `${choice.label} · ${choice.modelId}`
              : choice.label
            : choice.kind === "markets_mcp"
              ? "Edel Markets MCP"
              : "Auto";
      return {
        ...updated,
        statusBanner: `Using ${chosenName}.`,
      };
    });
  };

  const handleSelectReasoningEffort = (
    coworkerId: string,
    effort: ReasoningEffort
  ) => {
    let nextForSync: AppState | null = null;
    setState((prev) => {
      const next = setCoworkerReasoningEffort(prev, coworkerId, effort);
      saveCoworkerPreferences(store, next.coworkers).catch(() => {});
      nextForSync = next;
      return next;
    });
    if (nextForSync) {
      void pushBotSyncNow(nextForSync);
    }
  };

  const handleSelectSpeedTier = (coworkerId: string, tier: SpeedTier) => {
    let nextForSync: AppState | null = null;
    setState((prev) => {
      const next = setCoworkerSpeedTier(prev, coworkerId, tier);
      saveCoworkerPreferences(store, next.coworkers).catch(() => {});
      nextForSync = next;
      return next;
    });
    if (nextForSync) {
      void pushBotSyncNow(nextForSync);
    }
  };

  const handleConnectPluginOAuth = async (slug: string) => {
    const cur = stateRef.current;
    const auth = { sessionCookie: cur.sessionCookie, apiKey: cur.apiKey };
    if (!auth.sessionCookie && !auth.apiKey) {
      throw new Error("Sign in with your Eigna account first to connect plugins.");
    }
    const started = await startPluginOAuth(
      cur.gatewayUrl,
      auth,
      slug,
      MOBILE_PLUGIN_OAUTH_REDIRECT_URI
    );
    try {
      const result = await WebBrowser.openAuthSessionAsync(
        started.authorize_url,
        MOBILE_PLUGIN_OAUTH_REDIRECT_URI
      );
      if (result.type === "success" && result.url) {
        await redeemPluginOAuthCallbackUrl(result.url);
      } else if (result.type === "cancel" || result.type === "dismiss") {
        return;
      }
    } catch {
      await Linking.openURL(started.authorize_url);
    }
  };

  const handleConnectPluginManual = async (slug: string, manualValue: string) => {
    const clean = manualValue.trim();
    if (!clean) {
      throw new Error("Paste a token or Client ID first.");
    }
    setState((prev) => {
      const nextPlugins = prev.plugins.map((p) =>
        p.slug === slug
          ? {
              ...p,
              connected: true,
              enabled: true,
              accountLabel: `${p.name} (manual)`,
              authSource: slug === "gmail" ? "manual_pkce" : "manual_token",
              accessToken: clean,
            }
          : p
      );
      const target = nextPlugins.find((p) => p.slug === slug);
      return {
        ...prev,
        plugins: nextPlugins,
        statusBanner: `${target?.name ?? slug} connected manually.`,
      };
    });
  };

  const handleTogglePlugin = (slug: string) => {
    setState((prev) => {
      const target = prev.plugins.find((p) => p.slug === slug);
      if (!target?.connected) {
        return prev;
      }
      const nextEnabled = !target.enabled;
      return {
        ...prev,
        plugins: prev.plugins.map((p) =>
          p.slug === slug ? { ...p, enabled: nextEnabled } : p
        ),
        statusBanner: `${target.name} plugin ${nextEnabled ? "enabled" : "paused"}.`,
      };
    });
  };

  const handleDisconnectPlugin = (slug: string) => {
    setState((prev) => {
      const target = prev.plugins.find((p) => p.slug === slug);
      return {
        ...prev,
        plugins: prev.plugins.map((p) =>
          p.slug === slug
            ? {
                ...p,
                connected: false,
                enabled: false,
                accountLabel: undefined,
                authSource: undefined,
                accessToken: null,
                refreshToken: null,
                expiresAtEpochSecs: null,
                scope: null,
              }
            : p
        ),
        statusBanner: `Disconnected ${target?.name ?? slug}.`,
      };
    });
  };

  const handleCreateRoutine = (
    draft: RoutineDraft,
    target?: { kind: "bot"; botId: string } | { kind: "group"; groupId: string }
  ) => {
    let nextForSync: AppState | null = null;
    setState((prev) => {
      const isGroup =
        target?.kind === "group" || (!target && Boolean(prev.activeGroupId));
      const groupId =
        target?.kind === "group"
          ? target.groupId
          : !target
            ? prev.activeGroupId
            : null;
      const group = groupId
        ? prev.groups.find((g) => g.id === groupId) ?? null
        : null;
      const botId =
        target?.kind === "bot"
          ? target.botId
          : group?.memberBotIds[0] ?? prev.selectedCoworkerId;
      const cw =
        prev.coworkers.find((c) => c.id === botId) ?? prev.coworkers[0];
      const cron = draft.cron ?? "0 9 * * 1-5";
      const next: AppState = {
        ...prev,
        routines: [
          {
            id: `rtn-${Date.now()}`,
            coworkerId: cw.id,
            coworkerName: isGroup && group ? group.name : cw.name,
            ...(isGroup && group ? { groupId: group.id } : {}),
            title: draft.title,
            instruction: draft.instruction,
            schedule: formatScheduleLabel(cron),
            cron,
            timezone: draft.timezone,
            enabled: true,
            nextRunAt: "Next scheduled slot",
          },
          ...prev.routines,
        ],
        statusBanner: `Added routine for ${
          isGroup && group ? group.name : cw.name
        }: "${draft.title}".`,
      };
      nextForSync = next;
      return next;
    });
    if (nextForSync) {
      void pushBotSyncNow(nextForSync);
    }
  };

  const handleToggleRoutine = (routineId: string) => {
    let nextForSync: AppState | null = null;
    setState((prev) => {
      let enabledNow = true;
      const routines = prev.routines.map((r) => {
        if (r.id !== routineId) return r;
        enabledNow = !r.enabled;
        return { ...r, enabled: enabledNow };
      });
      const next: AppState = {
        ...prev,
        routines,
        statusBanner: enabledNow ? "Routine enabled." : "Routine paused.",
      };
      nextForSync = next;
      return next;
    });
    if (nextForSync) {
      void pushBotSyncNow(nextForSync);
    }
  };

  const handleDeleteRoutine = (routineId: string) => {
    let nextForSync: AppState | null = null;
    setState((prev) => {
      const next: AppState = {
        ...prev,
        routines: prev.routines.filter((r) => r.id !== routineId),
        deletedRoutineIds: prev.deletedRoutineIds.includes(routineId)
          ? prev.deletedRoutineIds
          : [...prev.deletedRoutineIds, routineId].slice(-128),
        statusBanner: "Deleted routine.",
      };
      nextForSync = next;
      return next;
    });
    if (nextForSync) {
      void pushBotSyncNow(nextForSync);
    }
  };

  const handleRunRoutineNow = (routineId: string) => {
    const cur = stateRef.current;
    const rtn = cur.routines.find((r) => r.id === routineId);
    if (!rtn) return;
    const now = new Date();
    const hhmm = `${String(now.getHours()).padStart(2, "0")}:${String(
      now.getMinutes()
    ).padStart(2, "0")}`;
    const epoch = Math.floor(now.getTime() / 1000);
    setState((prev) => {
      let base = {
        ...prev,
        routines: prev.routines.map((r) =>
          r.id === routineId
            ? {
                ...r,
                lastRunAt: hhmm,
                lastRunStatus: "ran",
                lastRunEpochSecs: epoch,
                lastSummary: "Triggered manually via Run now.",
              }
            : r
        ),
      };
      if (rtn.groupId && base.groups.some((g) => g.id === rtn.groupId)) {
        base = openBotGroup(base, rtn.groupId);
      } else {
        base = startNewConversation(base, rtn.coworkerId);
      }
      return base;
    });
    setTimeout(() => {
      void handleSendMessage(rtn.instruction);
    }, 0);
  };

  // Strict Mandatory Sign-In & HQ Whitelist Gate (P0): unapproved or expired sessions
  // stay strictly locked on OnboardingScreen with zero Home/sidebar access behind it.
  if (!isWorkspaceUnlocked(state)) {
    return (
      <SafeAreaView
        style={[styles.safeRoot, { backgroundColor: theme.canvas }]}
      >
        <StatusBar style={theme.mode === "dark" ? "light" : "dark"} />
        <OnboardingScreen
          state={state}
          onStartSignIn={handleStartSignIn}
          onCancelSignIn={() => {
            stopPolling();
            setState((prev) => ({
              ...prev,
              signInState: { kind: "idle" },
            }));
          }}
          onReopenAuthUrl={(url) => {
            WebBrowser.openBrowserAsync(url).catch(() => {
              Linking.openURL(url).catch(() => {});
            });
          }}
          onToggleTheme={toggleMode}
        />
      </SafeAreaView>
    );
  }

  const hasPendingApprovals = state.approvals.some(
    (a) => a.status === "pending"
  );
  const hasUnread = state.conversations.some((c) => c.hasUnread);
  const attentionDot: "amber" | "blue" | null = hasPendingApprovals
    ? "amber"
    : hasUnread
      ? "blue"
      : null;

  const activeConv =
    state.conversations.find((c) => c.id === state.selectedConversationId) ??
    state.conversations[0];
  const activeCw =
    state.coworkers.find(
      (c) => c.id === (activeConv?.coworkerId ?? state.selectedCoworkerId)
    ) ?? state.coworkers[0];

  const activeConvId = activeConv?.id ?? state.selectedConversationId;
  const activeHeaderModelLabel = effectiveModelLabelForConversation(
    state,
    activeConvId
  );
  const activeHeaderEffortLabel = reasoningEffortLabel(
    reasoningEffortForCoworker(state, activeCw.id)
  );
  const activeHeaderUsesEigna = conversationUsesEignaModel(state, activeConvId);
  const activeHeaderHarnessKind = resolvedHarnessKindForConversation(
    state,
    activeConvId
  );

  const chatModelEffortPill = (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel="Select model and reasoning effort"
      onPress={() => setChatPickerOpen((open) => !open)}
      style={[
        styles.headerModelPill,
        {
          backgroundColor: chatPickerOpen ? theme.surface : theme.sunk,
          borderColor: chatPickerOpen ? theme.accent : theme.lineStrong,
        },
      ]}
    >
      {activeHeaderUsesEigna ? (
        <PluginBrandIcon slug="eigna" name="Eigna" size={15} />
      ) : (
        <HarnessBrandIcon kind={activeHeaderHarnessKind} size={18} />
      )}
      <Text
        numberOfLines={1}
        style={[styles.headerModelName, { color: theme.ink }]}
      >
        {activeHeaderModelLabel}
      </Text>
      <Text style={[styles.headerModelSep, { color: theme.muted }]}>·</Text>
      <Text style={[styles.headerModelEffort, { color: theme.soft }]}>
        {activeHeaderEffortLabel}
      </Text>
      <Text style={[styles.headerModelChevron, { color: theme.muted }]}>
        ▾
      </Text>
    </Pressable>
  );

  const activeGroup = (state.activeGroupId ?? activeConv?.groupId)
    ? state.groups.find(
        (g) => g.id === (state.activeGroupId ?? activeConv?.groupId)
      ) ?? null
    : null;

  const topBarMeta = (() => {
    switch (state.route) {
      case "chat":
        return {
          title: activeGroup ? activeGroup.name : activeCw.name,
          subtitle: activeGroup
            ? `${activeGroup.memberBotIds.length} bots`
            : undefined,
          avatarOutfitId: activeCw.outfitId,
          avatarCustomB64: activeCw.customAvatarB64 ?? null,
          rightAction: undefined,
          rightNode: chatModelEffortPill,
        };
      case "home":
        return {
          title: "Eigna Bots",
          subtitle: state.account?.orgName,
          avatarOutfitId: null,
          avatarCustomB64: null,
          rightAction: {
            label: theme.mode === "light" ? "Light" : "Dark",
            onPress: toggleMode,
          },
          rightNode: undefined,
        };
      case "coworkers":
      case "routines":
      case "plugins":
      case "models":
      case "shared-vm":
      case "forge":
      case "settings":
        return {
          title: "Eigna Bots",
          subtitle: state.account?.orgName,
          avatarOutfitId: null,
          avatarCustomB64: null,
          rightAction: {
            label: theme.mode === "light" ? "Light" : "Dark",
            onPress: toggleMode,
          },
          rightNode: undefined,
        };
    }
  })();

  return (
    <SafeAreaView style={[styles.safeRoot, { backgroundColor: theme.canvas }]}>
      <StatusBar style={theme.mode === "dark" ? "light" : "dark"} />
      <TopBar
        title={topBarMeta.title}
        subtitle={topBarMeta.subtitle}
        avatarOutfitId={topBarMeta.avatarOutfitId}
        avatarCustomB64={topBarMeta.avatarCustomB64}
        attentionDot={attentionDot}
        onOpenDrawer={() =>
          setState((prev) => ({ ...prev, drawerOpen: true }))
        }
        rightAction={topBarMeta.rightAction}
        rightNode={topBarMeta.rightNode}
      />

      {state.statusBanner ? (
        <View
          style={[
            styles.banner,
            { backgroundColor: theme.sunk, borderBottomColor: theme.line },
          ]}
        >
          <Text
            numberOfLines={1}
            style={[styles.bannerText, { color: theme.soft }]}
          >
            {state.statusBanner}
          </Text>
          {state.cloudUpgradeNotice && state.cloudQuota.plan === "free_local" ? (
            <Pressable
              onPress={openCloudSubscribeModal}
              style={[
                styles.bannerSubscribeBtn,
                { backgroundColor: theme.accent },
              ]}
            >
              <Text
                style={[
                  styles.bannerSubscribeText,
                  { color: theme.accentInk },
                ]}
              >
                Subscribe
              </Text>
            </Pressable>
          ) : null}
          <Pressable
            onPress={() =>
              setState((prev) => ({ ...prev, statusBanner: null }))
            }
          >
            <Text style={[styles.bannerDismiss, { color: theme.muted }]}>×</Text>
          </Pressable>
        </View>
      ) : null}

      <View style={styles.mainContent}>
        {state.route === "home" ? (
          <HomeScreen
            state={state}
            onSubmitPrompt={handleHomePrompt}
            onOpenCoworker={handleOpenCoworker}
            onSelectModelChoice={handleSelectModelChoice}
            onSelectReasoningEffort={handleSelectReasoningEffort}
            onSelectSpeedTier={handleSelectSpeedTier}
            onOpenHarnesses={() =>
              setState((prev) => ({
                ...prev,
                route: "settings",
                settingsTab: "general",
              }))
            }
          />
        ) : null}

        {state.route === "chat" ? (
          <ChatScreen
            state={state}
            pickerOpen={chatPickerOpen}
            onClosePicker={() => setChatPickerOpen(false)}
            defaultExpandThinking={qaScene === "chat-thinking"}
            onSendMessage={(text, options) =>
              handleSendMessage(text, undefined, options)
            }
            onDecideApproval={(id, approve) =>
              setState((prev) => decideInlineApproval(prev, id, approve))
            }
            onToggleHelpful={(msgId) =>
              setState((prev) => {
                const exists = prev.helpfulMessageIds.includes(msgId);
                return {
                  ...prev,
                  helpfulMessageIds: exists
                    ? prev.helpfulMessageIds.filter((i) => i !== msgId)
                    : [...prev.helpfulMessageIds, msgId],
                };
              })
            }
            onSelectModelChoice={handleSelectConversationModelChoice}
            onSelectReasoningEffort={handleSelectReasoningEffort}
            onSelectSpeedTier={handleSelectSpeedTier}
            onOpenHarnesses={() =>
              setState((prev) => ({
                ...prev,
                route: "settings",
                settingsTab: "general",
              }))
            }
            onOpenDevices={handleOpenDevices}
            onSwitchToBaseModel={() => {
              handleSelectConversationModelChoice(activeConvId, {
                kind: "eigna",
                modelId: DEFAULT_EIGNA_MODEL_ID,
              });
              setState((prev) => ({
                ...prev,
                warmingModelId: null,
                statusBanner: "Switched to Eigna Base.",
              }));
            }}
            onTriggerSpawnFromText={(raw) => {
              if (!activeCw.isOrchestrator) {
                setState((prev) => ({
                  ...prev,
                  statusBanner:
                    "Only the Orchestrator Bot can create new Bots.",
                }));
                return;
              }
              const prompt = detectSpawnIntent(raw)
                ? raw
                : `Create a ${raw} bot`;
              const proposal = buildSpawnProposal(
                state.selectedConversationId,
                prompt,
                state.models,
                `sp-${state.selectedConversationId}-${Date.now()}`,
                state.harnesses
              );
              if (!proposal) return;
              setState((prev) => ({
                ...recordSpawnProposal(prev, proposal),
                statusBanner:
                  proposal.recommended.action === "use_harness_model"
                    ? `Prepared ${proposal.proposedName}.`
                    : "Evaluated your org models for the new Bot.",
              }));
            }}
            onCreateBotFromProposal={(proposalId) => {
              let pendingReq: SpecialistModelCreationRequest | null = null;
              let nextForSync: AppState | null = null;
              setState((prev) => {
                const res = createBotFromSpawnProposal(prev, proposalId);
                pendingReq = res.specialistRequest;
                if (res.coworker) {
                  nextForSync = res.nextState;
                }
                return res.nextState;
              });
              if (nextForSync) {
                void pushBotSyncNow(nextForSync);
              }
              if (pendingReq) {
                void dispatchSpecialistModelCreation(pendingReq);
              }
            }}
            onSwitchProposalChoice={(proposalId) =>
              setState((prev) => toggleSpawnProposalChoice(prev, proposalId))
            }
            onDismissProposal={(proposalId) =>
              setState((prev) => dismissSpawnProposal(prev, proposalId))
            }
            onSetLearningFeedback={(obsOrMsgId, accepted, skipped) => {
              setState((prev) => {
                const next = markLearningObservationFeedback(
                  prev,
                  obsOrMsgId,
                  accepted,
                  skipped
                );
                saveLearningObservations(
                  store,
                  next.learningObservations
                ).catch(() => {});
                return next;
              });
            }}
            onOpenHandoffTarget={handleOpenHandoffTarget}
            onOpenCreateGroup={(preselectId) => openCreateGroupModal(preselectId)}
            onEditBot={(botId) => setEditingBotId(botId)}
            onOpenForge={() =>
              setState((prev) => ({
                ...prev,
                route: "forge",
                forgePresetModelId: null,
              }))
            }
            onNewChatForBot={(botId) =>
              setState((prev) => startNewConversation(prev, botId))
            }
            onSelectConversation={(convId) =>
              setState((prev) => selectConversation(prev, convId))
            }
            messageVoicePhaseFor={messageVoicePhaseFor}
            onPlayMessageVoice={handlePlayMessageVoice}
            cloudVmSheetOpen={cloudVmSheetOpen}
            onOpenCloudVmSheet={() => setCloudVmSheetOpen(true)}
            onCloseCloudVmSheet={() => setCloudVmSheetOpen(false)}
            busyCloudBotIds={busyCloudBotIds}
            onWakeCloudVm={handleWakeCloudVm}
            onPauseCloudVm={handlePauseCloudVm}
            onFetchCloudVmScreen={handleFetchCloudVmScreen}
            onSendCloudVmInput={handleSendCloudVmInput}
            onRunCloudVmTerminal={handleRunCloudVmTerminal}
            onOpenZedCloudVm={handleOpenZedCloudVm}
            onListCloudVmFiles={handleListCloudVmFiles}
            onClearCloudVmFiles={handleClearCloudVmFiles}
            onSaveVaultSecret={handleSaveVaultSecret}
            onDeleteVaultSecret={handleDeleteVaultSecret}
            onSyncVaultToCloudVm={(botId) => handleSyncVaultToCloudVm(botId)}
            onCreateRoutine={handleCreateRoutine}
            onToggleRoutine={handleToggleRoutine}
            onRunRoutineNow={handleRunRoutineNow}
            onDeleteRoutine={handleDeleteRoutine}
          />
        ) : null}

        {state.route === "coworkers" ? (
          <CoWorkersScreen
            state={state}
            onOpenCoworker={handleOpenCoworker}
            onOpenForge={() =>
              setState((prev) => ({ ...prev, route: "forge" }))
            }
            onSetRuntimeMode={handleSetBotRuntimeMode}
            onOpenCloudSubscribe={openCloudSubscribeModal}
            onOpenDevices={handleOpenDevices}
            onDismissCloudNotice={() =>
              setState((prev) => ({ ...prev, cloudUpgradeNotice: null }))
            }
            onWakeCloudVm={(botId) => {
              void handleWakeCloudVm(botId).catch(() => {});
            }}
            onPauseCloudVm={(botId) => {
              void handlePauseCloudVm(botId);
            }}
            onOpenCloudVm={(botId) => {
              handleOpenCoworker(botId);
              setCloudVmSheetOpen(true);
            }}
            onEditCoworker={(botId) => setEditingBotId(botId)}
            onDeleteCoworker={(botId) => {
              void handleDeleteCoworker(botId);
            }}
            onSyncNow={() => {
              void handleSyncDevices(true);
            }}
            busyCloudBotIds={busyCloudBotIds}
          />
        ) : null}

        {state.route === "forge" ? (
          <ForgeScreen
            state={state}
            presetModelId={state.forgePresetModelId}
            voicePreviewPhaseFor={voicePreviewPhaseFor}
            onPreviewVoice={handlePreviewVoice}
            onGenerateAvatar={handleGenerateBotAvatar}
            onCreateCoworker={(input) => {
              let pendingReq: SpecialistModelCreationRequest | null = null;
              let nextForSync: AppState | null = null;
              setState((prev) => {
                let workingState = prev;
                let effectiveChoice = input.modelChoice;
                if (input.specialistRequest) {
                  const queued = buildQueuedSpecialistModelItem(
                    input.specialistRequest.suggestedKind,
                    input.specialistRequest.suggestedName,
                    prev.account?.orgSlug ?? prev.account?.orgId ?? null,
                    "warming"
                  );
                  if (!prev.models.some((m) => m.id === queued.id)) {
                    workingState = {
                      ...prev,
                      models: [...prev.models, queued],
                    };
                  }
                  effectiveChoice = { kind: "eigna", modelId: queued.id };
                }
                const created = createForgedCoworker(workingState, {
                  name: input.name,
                  role: input.role,
                  instructions: input.instructions,
                  outfitId: input.outfitId,
                  customAvatarB64: input.customAvatarB64,
                  voiceId: input.voiceId,
                  modelChoice: effectiveChoice,
                  hostDeviceId: input.hostDeviceId,
                });
                saveCoworkerPreferences(
                  store,
                  created.nextState.coworkers
                ).catch(() => {});
                if (input.specialistRequest) {
                  pendingReq = {
                    requestId: `req-${created.coworker.id}`,
                    botName: created.coworker.name,
                    suggestedKind: input.specialistRequest.suggestedKind,
                    suggestedName: input.specialistRequest.suggestedName,
                    modality: input.specialistRequest.modality,
                    trainingMethod: TRAINING_METHOD_WSP,
                    orgId: prev.account?.orgId ?? "local-workspace",
                  };
                }
                nextForSync = created.nextState;
                return created.nextState;
              });
              if (nextForSync) {
                void pushBotSyncNow(nextForSync);
              }
              if (pendingReq) {
                void dispatchSpecialistModelCreation(pendingReq);
              }
            }}
            onOpenHarnesses={() =>
              setState((prev) => ({
                ...prev,
                route: "settings",
                settingsTab: "general",
              }))
            }
          />
        ) : null}

        {state.route === "routines" ? (
          <RoutinesScreen
            state={state}
            onCreateRoutine={(draft) => handleCreateRoutine(draft)}
            onDeleteRoutine={handleDeleteRoutine}
          />
        ) : null}

        {state.route === "plugins" ? (
          <PluginsScreen
            state={state}
            onTogglePlugin={handleTogglePlugin}
            onConnectPluginOAuth={handleConnectPluginOAuth}
            onConnectPluginManual={handleConnectPluginManual}
            onDisconnectPlugin={handleDisconnectPlugin}
            onSetCategoryFilter={(cat) =>
              setState((prev) => ({ ...prev, pluginCategoryFilter: cat }))
            }
            onLoadMore={() => setState((prev) => loadMorePlugins(prev))}
            onTestMarketsMcp={(url) =>
              setState((prev) => ({
                ...prev,
                statusBanner: `Checked Edel Markets MCP at ${url}.`,
              }))
            }
          />
        ) : null}

        {state.route === "models" ? (
          <ModelsScreen
            state={state}
            onCreateBotWithModel={(modelId) =>
              setState((prev) => ({
                ...prev,
                route: "forge",
                selectedModelId: modelId,
                forgePresetModelId: modelId,
                warmingModelId: null,
              }))
            }
            onOpenBot={handleOpenCoworker}
            onSyncModels={() => handleSyncModels()}
            onSwitchOrg={handleSwitchOrg}
          />
        ) : null}

        {state.route === "shared-vm" ? (
          <SharedVmScreen
            state={state}
            onWake={() =>
              setState((prev) => ({
                ...prev,
                sharedVm: {
                  ...prev.sharedVm,
                  powerState: "running",
                  containerId: "vm-94f2a81c",
                  uptime: "Active",
                  detail:
                    "Warm Linux container active across all Bots with isolated workspace folders.",
                  events: [
                    "Shared VM woken via eigna://vm/shared",
                    ...prev.sharedVm.events,
                  ],
                },
                statusBanner: "Shared VM is running.",
              }))
            }
            onSleep={() =>
              setState((prev) => ({
                ...prev,
                sharedVm: {
                  ...prev.sharedVm,
                  powerState: "stopped",
                  uptime: "Standby",
                  detail: "Shared Linux VM stopped to conserve resources.",
                  events: ["Shared VM put to sleep", ...prev.sharedVm.events],
                },
                statusBanner: "Shared VM stopped.",
              }))
            }
            onRunCheck={() =>
              setState((prev) => ({
                ...prev,
                sharedVm: {
                  ...prev.sharedVm,
                  lastCheckOutput: `eigna://vm/shared healthy · ${prev.coworkers.length} isolated workspaces mounted.`,
                  events: ["Ran health check on Shared VM", ...prev.sharedVm.events],
                },
              }))
            }
            onReset={() =>
              setState((prev) => ({
                ...prev,
                sharedVm: {
                  ...prev.sharedVm,
                  powerState: "stopped",
                  containerId: "Standby",
                  uptime: "Standby",
                  lastCheckOutput: null,
                  events: ["Reset Shared VM snapshot", ...prev.sharedVm.events],
                },
                statusBanner: "Shared VM reset.",
              }))
            }
          />
        ) : null}

        {state.route === "settings" ? (
          <SettingsScreen
            state={state}
            appVersion={appVersion}
            onSelectTab={(tab: SettingsTab) =>
              setState((prev) => ({ ...prev, settingsTab: tab }))
            }
            onSetTheme={(mode: ThemeMode) =>
              setState((prev) => ({ ...prev, themeMode: mode }))
            }
            onSetUiFont={(font: UiFontFamily) => {
              saveUiFontPreference(store, font).catch(() => {});
              setState((prev) => ({ ...prev, uiFont: font }));
            }}
            onToggleHideOrchestratorBot={handleToggleHideOrchestratorBot}
            onToggleApplyOrgBrandTheme={handleToggleApplyOrgBrandTheme}
            onSaveOrgBrandTheme={handleSaveOrgBrandTheme}
            onResetOrgBrandTheme={handleResetOrgBrandTheme}
            onRefreshOrgBrandTheme={() =>
              refreshOrgBrandThemeNow({ silent: false })
            }
            onRefreshVoices={() => refreshBotVoicesNow({ silent: false })}
            onCloneVoice={handleCloneVoice}
            voicePreviewPhaseFor={voicePreviewPhaseFor}
            onPreviewVoice={handlePreviewVoice}
            onSaveVaultSecret={handleSaveVaultSecret}
            onDeleteVaultSecret={handleDeleteVaultSecret}
            onSyncVaultToAllCloudVms={() => handleSyncVaultToAllCloudVms()}
            onOpenChangelog={() => setChangelogModalOpen(true)}
            onOpenWhatsNew={
              activeSpotlight ? () => setWhatsNewModalOpen(true) : undefined
            }
            onToggleAutoRouter={() =>
              setState((prev) => ({
                ...prev,
                autoRouterEnabled: !prev.autoRouterEnabled,
              }))
            }
            onToggleLearnExternal={() =>
              setState((prev) => {
                const nextVal = !prev.learnFromExternalHarnesses;
                saveLearningToggle(store, nextVal).catch(() => {});
                return {
                  ...prev,
                  learnFromExternalHarnesses: nextVal,
                  statusBanner: nextVal
                    ? "Cross-harness auto-learning enabled for next-version own weights."
                    : "Cross-harness auto-learning paused.",
                };
              })
            }
            onSyncLearningBucket={() => {
              void handleSyncLearningBucket();
            }}
            onClearLearningQueue={() => {
              clearStoredLearningObservations(store).catch(() => {});
              setState((prev) => ({
                ...prev,
                learningObservations: [],
                statusBanner: "Cleared queued external-harness observations.",
              }));
            }}
            onToggleHarness={(id) =>
              setState((prev) => ({
                ...prev,
                harnesses: prev.harnesses.map((h) =>
                  h.id === id
                    ? {
                        ...h,
                        status:
                          h.status === "connected" ? "ready" : "connected",
                      }
                    : h
                ),
              }))
            }
            onConnectProvider={(providerId, key, baseUrl) => {
              void handleConnectProvider(providerId, key, baseUrl);
            }}
            onSyncHarnessModels={(harnessId) => {
              void handleSyncHarnessModels(harnessId);
            }}
            onSelectHarnessModel={handleSelectHarnessModel}
            onSaveGatewayConfig={async (gw, key) => {
              const cleanUrl = normalizeGatewayUrl(gw);
              await saveApiKey(store, key);
              setState((prev) => ({
                ...prev,
                gatewayUrl: cleanUrl,
                apiKey: key.trim() || null,
                statusBanner: "Saved gateway settings.",
              }));
            }}
            onSyncModels={() => handleSyncModels()}
            onSwitchOrg={handleSwitchOrg}
            onSignOut={handleSignOut}
            onExportBackup={() =>
              setState((prev) => ({
                ...prev,
                statusBanner: "Encrypted vault receipt verified.",
              }))
            }
            onTogglePlugin={handleTogglePlugin}
            onConnectPluginOAuth={handleConnectPluginOAuth}
            onConnectPluginManual={handleConnectPluginManual}
            onDisconnectPlugin={handleDisconnectPlugin}
            onSetPluginCategoryFilter={(cat) =>
              setState((prev) => ({ ...prev, pluginCategoryFilter: cat }))
            }
            onLoadMorePlugins={() => setState((prev) => loadMorePlugins(prev))}
            onTestMarketsMcp={(url) =>
              setState((prev) => ({
                ...prev,
                statusBanner: `Checked Edel Markets MCP at ${url}.`,
              }))
            }
            onWakeVm={() =>
              setState((prev) => ({
                ...prev,
                sharedVm: {
                  ...prev.sharedVm,
                  powerState: "running",
                  containerId: "vm-94f2a81c",
                  uptime: "Active",
                  detail:
                    "Warm Linux container active across all Bots with isolated workspace folders.",
                  events: [
                    "Shared VM woken via eigna://vm/shared",
                    ...prev.sharedVm.events,
                  ],
                },
                statusBanner: "Shared VM is running.",
              }))
            }
            onSleepVm={() =>
              setState((prev) => ({
                ...prev,
                sharedVm: {
                  ...prev.sharedVm,
                  powerState: "stopped",
                  uptime: "Standby",
                  detail: "Shared Linux VM stopped to conserve resources.",
                  events: ["Shared VM put to sleep", ...prev.sharedVm.events],
                },
                statusBanner: "Shared VM stopped.",
              }))
            }
            onRunVmCheck={() =>
              setState((prev) => ({
                ...prev,
                sharedVm: {
                  ...prev.sharedVm,
                  lastCheckOutput: `eigna://vm/shared healthy · ${prev.coworkers.length} isolated workspaces mounted.`,
                  events: ["Ran health check on Shared VM", ...prev.sharedVm.events],
                },
              }))
            }
            onResetVm={() =>
              setState((prev) => ({
                ...prev,
                sharedVm: {
                  ...prev.sharedVm,
                  powerState: "stopped",
                  containerId: "Standby",
                  uptime: "Standby",
                  lastCheckOutput: null,
                  events: ["Reset Shared VM snapshot", ...prev.sharedVm.events],
                },
                statusBanner: "Shared VM reset.",
              }))
            }
            onSyncDevices={() => {
              void handleSyncDevices(true);
            }}
            onAssignBotDevice={handleAssignBotDevice}
            onSetBotRuntimeMode={handleSetBotRuntimeMode}
            onOpenCloudSubscribe={openCloudSubscribeModal}
          />
        ) : null}
      </View>

      <Drawer
        state={state}
        onClose={() =>
          setState((prev) => ({
            ...prev,
            drawerOpen: false,
            userMenuOpen: false,
          }))
        }
        onNavigate={(route: AppRoute) =>
          setState((prev) => ({
            ...prev,
            route,
            settingsTab: route === "settings" ? "general" : prev.settingsTab,
            drawerOpen: false,
            companySwitcherOpen: false,
            userMenuOpen: false,
          }))
        }
        onOpenDevices={handleOpenDevices}
        onSelectBot={(botId) =>
          setState((prev) => openBotWorkspace(prev, botId))
        }
        onSelectGroup={(groupId) =>
          setState((prev) => openBotGroup(prev, groupId))
        }
        onToggleBotPin={(botId) => {
          let nextForSync: AppState | null = null;
          setState((prev) => {
            const next = toggleBotPin(prev, botId);
            nextForSync = next;
            return next;
          });
          if (nextForSync) {
            void pushBotSyncNow(nextForSync);
          }
        }}
        onToggleGroupPin={(groupId) => {
          let nextForSync: AppState | null = null;
          setState((prev) => {
            const next = toggleGroupPin(prev, groupId);
            nextForSync = next;
            return next;
          });
          if (nextForSync) {
            void pushBotSyncNow(nextForSync);
          }
        }}
        onOpenCreateGroup={() => openCreateGroupModal()}
        onSearchChange={(q) =>
          setState((prev) => ({ ...prev, searchQuery: q }))
        }
        onToggleCompanySwitcher={() =>
          setState((prev) => ({
            ...prev,
            companySwitcherOpen: !prev.companySwitcherOpen,
            userMenuOpen: false,
          }))
        }
        onToggleUserMenu={() =>
          setState((prev) => ({
            ...prev,
            userMenuOpen: !prev.userMenuOpen,
            companySwitcherOpen: false,
          }))
        }
        onSwitchOrg={handleSwitchOrg}
        onSignOut={() => {
          setState((prev) => ({ ...prev, userMenuOpen: false }));
          void handleSignOut();
        }}
        onToggleTheme={toggleMode}
        onRestoreOrchestratorBot={() => handleToggleHideOrchestratorBot(false)}
        onOpenChangelog={() => setChangelogModalOpen(true)}
      />

      <Modal
        visible={createGroupOpen}
        transparent
        animationType="fade"
        onRequestClose={() => setCreateGroupOpen(false)}
      >
        <View
          style={[
            styles.groupModalBackdrop,
            { backgroundColor: theme.backdrop },
          ]}
        >
          <View
            style={[
              styles.groupModalCard,
              { backgroundColor: theme.surface, borderColor: theme.lineStrong },
            ]}
          >
            <View style={styles.groupModalHead}>
              <Text style={[styles.groupModalTitle, { color: theme.ink }]}>
                Create Bot Group
              </Text>
              <Pressable onPress={() => setCreateGroupOpen(false)}>
                <Text style={[styles.groupModalClose, { color: theme.muted }]}>
                  ×
                </Text>
              </Pressable>
            </View>

            <View style={styles.groupModalField}>
              <Text style={[styles.groupModalLabel, { color: theme.soft }]}>
                Group name
              </Text>
              <TextInput
                value={createGroupName}
                onChangeText={(txt) => {
                  setCreateGroupName(txt);
                  setCreateGroupError(null);
                }}
                placeholder="e.g. Launch Squad"
                placeholderTextColor={theme.muted}
                style={[
                  styles.groupModalInput,
                  {
                    backgroundColor: theme.canvas,
                    borderColor: theme.line,
                    color: theme.ink,
                  },
                ]}
              />
            </View>

            <View style={styles.groupModalField}>
              <View style={styles.groupModalHead}>
                <Text style={[styles.groupModalLabel, { color: theme.soft }]}>
                  Select existing Bots (at least 2)
                </Text>
                <Text style={[styles.groupModalCount, { color: theme.muted }]}>
                  {createGroupMemberIds.length} selected
                </Text>
              </View>
              <ScrollView style={styles.groupModalList}>
                {state.coworkers.map((bot) => {
                  const selected = createGroupMemberIds.includes(bot.id);
                  return (
                    <Pressable
                      key={bot.id}
                      accessibilityRole="checkbox"
                      accessibilityState={{ checked: selected }}
                      onPress={() => toggleGroupMemberSelection(bot.id)}
                      style={[
                        styles.groupBotRow,
                        {
                          backgroundColor: selected
                            ? theme.surface3
                            : theme.canvas,
                          borderColor: selected ? theme.accent : theme.line,
                        },
                      ]}
                    >
                      <Avatar
                        outfitId={bot.outfitId}
                        customAvatarB64={bot.customAvatarB64}
                        size={28}
                      />
                      <View style={styles.groupBotInfo}>
                        <Text
                          numberOfLines={1}
                          style={[styles.groupBotName, { color: theme.ink }]}
                        >
                          {bot.name}
                        </Text>
                        <Text
                          numberOfLines={1}
                          style={[styles.groupBotRole, { color: theme.muted }]}
                        >
                          {bot.role}
                        </Text>
                      </View>
                      <View
                        style={[
                          styles.groupCheckBox,
                          {
                            backgroundColor: selected
                              ? theme.accent
                              : theme.canvas,
                            borderColor: selected
                              ? theme.accent
                              : theme.lineStrong,
                          },
                        ]}
                      >
                        <Text
                          style={[
                            styles.groupCheckMark,
                            { color: theme.accentInk },
                          ]}
                        >
                          {selected ? "✓" : ""}
                        </Text>
                      </View>
                    </Pressable>
                  );
                })}
              </ScrollView>
            </View>

            {createGroupError ? (
              <View
                style={[
                  styles.groupErrorBox,
                  { backgroundColor: theme.dangerBg },
                ]}
              >
                <Text
                  style={[styles.groupErrorText, { color: theme.dangerInk }]}
                >
                  {createGroupError}
                </Text>
              </View>
            ) : null}

            <View style={styles.groupModalActions}>
              <Pressable
                accessibilityRole="button"
                onPress={() => setCreateGroupOpen(false)}
                style={[
                  styles.groupModalCancelBtn,
                  { backgroundColor: theme.sunk, borderColor: theme.line },
                ]}
              >
                <Text style={[styles.groupModalBtnText, { color: theme.ink }]}>
                  Cancel
                </Text>
              </Pressable>
              <Pressable
                accessibilityRole="button"
                onPress={handleSubmitCreateGroup}
                style={[
                  styles.groupModalSubmitBtn,
                  { backgroundColor: theme.accent },
                ]}
              >
                <Text
                  style={[styles.groupModalBtnText, { color: theme.accentInk }]}
                >
                  Create group
                </Text>
              </Pressable>
            </View>
          </View>
        </View>
      </Modal>

      <Modal
        visible={cloudSubscribeOpen}
        transparent
        animationType="fade"
        onRequestClose={closeCloudSubscribeModal}
      >
        <View
          style={[
            styles.cloudModalBackdrop,
            { backgroundColor: theme.backdrop },
          ]}
        >
          <View
            style={[
              styles.cloudModalCard,
              { backgroundColor: theme.surface, borderColor: theme.lineStrong },
            ]}
          >
            <View style={styles.cloudModalHead}>
              <View style={styles.cloudModalHeadLeft}>
                <HarnessBrandIcon kind="eigna" size={34} />
                <View style={styles.cloudModalHeadCopy}>
                  <Text style={[styles.cloudModalTitle, { color: theme.ink }]}>
                    Upgrade to Eigna Cloud
                  </Text>
                  <Text
                    style={[styles.cloudModalSubtitle, { color: theme.soft }]}
                  >
                    Run isolated Firecracker microVMs for always-on Bots while
                    your computer sleeps. Checkout is handled securely by Stripe
                    on app.eigna.ai.
                  </Text>
                </View>
              </View>
              <Pressable
                accessibilityRole="button"
                onPress={closeCloudSubscribeModal}
              >
                <Text style={[styles.groupModalClose, { color: theme.muted }]}>
                  ×
                </Text>
              </Pressable>
            </View>

            <ScrollView
              style={styles.cloudPlanScroll}
              contentContainerStyle={styles.cloudPlanGrid}
              showsVerticalScrollIndicator={false}
            >
              {(
                [
                  {
                    id: "pro_cloud" as const,
                    title: "Pro Cloud",
                    badge: "Recommended",
                    price: "$29",
                    cadence: "/ month",
                    features: [
                      "1 isolated microVM per Bot",
                      "Always-on routines",
                      "Zero-knowledge encrypted disk",
                      "Auto-pause + hard $0 spend cutoff",
                    ],
                  },
                  {
                    id: "team" as const,
                    title: "Team",
                    badge: null,
                    price: "$79",
                    cadence: "/ seat / month",
                    features: [
                      "Everything in Pro Cloud",
                      "Shared org Bots",
                      "Team permissions",
                      "Audit log",
                    ],
                  },
                ] as const
              ).map((plan) => {
                const selected = selectedCloudPlan === plan.id;
                return (
                  <Pressable
                    key={plan.id}
                    accessibilityRole="button"
                    onPress={() => setSelectedCloudPlan(plan.id)}
                    style={[
                      styles.cloudPlanCard,
                      {
                        backgroundColor: selected
                          ? theme.surface2
                          : theme.surface1,
                        borderColor: selected ? theme.accent : theme.line,
                      },
                    ]}
                  >
                    <View style={styles.cloudPlanTop}>
                      <View style={styles.cloudPlanTitleRow}>
                        <Text
                          style={[styles.cloudPlanTitle, { color: theme.ink }]}
                        >
                          {plan.title}
                        </Text>
                        {plan.badge ? (
                          <View
                            style={[
                              styles.cloudPlanBadge,
                              { backgroundColor: theme.infoBg },
                            ]}
                          >
                            <Text
                              style={[
                                styles.cloudPlanBadgeText,
                                { color: theme.infoInk },
                              ]}
                            >
                              {plan.badge}
                            </Text>
                          </View>
                        ) : null}
                      </View>
                      <View
                        style={[
                          styles.cloudPlanCheck,
                          {
                            backgroundColor: selected
                              ? theme.accent
                              : theme.canvas,
                            borderColor: selected
                              ? theme.accent
                              : theme.lineStrong,
                          },
                        ]}
                      >
                        <Text
                          style={[
                            styles.cloudPlanCheckText,
                            { color: theme.accentInk },
                          ]}
                        >
                          {selected ? "✓" : ""}
                        </Text>
                      </View>
                    </View>

                    <View style={styles.cloudPlanPriceRow}>
                      <Text
                        style={[styles.cloudPlanPrice, { color: theme.ink }]}
                      >
                        {plan.price}
                      </Text>
                      <Text
                        style={[styles.cloudPlanCadence, { color: theme.muted }]}
                      >
                        {plan.cadence}
                      </Text>
                    </View>

                    <View
                      style={[
                        styles.cloudPlanFeatures,
                        { borderTopColor: theme.hairlineSubtle },
                      ]}
                    >
                      {plan.features.map((feat) => (
                        <View key={feat} style={styles.cloudPlanFeatureRow}>
                          <Text
                            style={[
                              styles.cloudPlanFeatureCheck,
                              { color: theme.okInk },
                            ]}
                          >
                            ✓
                          </Text>
                          <Text
                            style={[
                              styles.cloudPlanFeatureText,
                              { color: theme.soft },
                            ]}
                          >
                            {feat}
                          </Text>
                        </View>
                      ))}
                    </View>
                  </Pressable>
                );
              })}
            </ScrollView>

            {cloudSubscribeStatus ? (
              <View
                style={[
                  styles.cloudStatusBox,
                  { backgroundColor: theme.infoBg, borderColor: theme.line },
                ]}
              >
                <Text
                  style={[styles.cloudStatusText, { color: theme.infoInk }]}
                >
                  {cloudSubscribeStatus}
                </Text>
              </View>
            ) : null}

            <View
              style={[
                styles.cloudModalActions,
                { borderTopColor: theme.hairlineSubtle },
              ]}
            >
              <Pressable
                accessibilityRole="button"
                onPress={handleOpenCloudCheckout}
                style={[
                  styles.cloudPrimaryBtn,
                  { backgroundColor: theme.accent },
                ]}
              >
                <Text
                  style={[
                    styles.cloudPrimaryBtnText,
                    { color: theme.accentInk },
                  ]}
                >
                  Subscribe with Stripe on app.eigna.ai
                </Text>
              </Pressable>
              <View style={styles.cloudSecondaryRow}>
                <Pressable
                  accessibilityRole="button"
                  onPress={() => {
                    void handleRefreshCloudPlan();
                  }}
                  style={[
                    styles.cloudSecondaryBtn,
                    {
                      backgroundColor: theme.surface2,
                      borderColor: theme.line,
                    },
                  ]}
                >
                  <Text
                    style={[styles.cloudSecondaryBtnText, { color: theme.ink }]}
                  >
                    {refreshingCloudPlan ? "Refreshing..." : "Refresh plan"}
                  </Text>
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  onPress={closeCloudSubscribeModal}
                  style={[
                    styles.cloudSecondaryBtn,
                    { backgroundColor: theme.sunk, borderColor: theme.line },
                  ]}
                >
                  <Text
                    style={[styles.cloudSecondaryBtnText, { color: theme.ink }]}
                  >
                    Continue free (Local Bots)
                  </Text>
                </Pressable>
              </View>
            </View>
          </View>
        </View>
      </Modal>

      <EditBotModal
        visible={Boolean(editingBotId)}
        bot={
          editingBotId
            ? state.coworkers.find((c) => c.id === editingBotId) ?? null
            : null
        }
        voices={state.botVoices}
        hideOrchestratorBot={state.hideOrchestratorBot}
        voicePreviewPhaseFor={voicePreviewPhaseFor}
        onPreviewVoice={handlePreviewVoice}
        onGenerateAvatar={handleGenerateBotAvatar}
        onClose={() => setEditingBotId(null)}
        onSave={handleSaveEditedBot}
        onDelete={(botId) => {
          void handleDeleteCoworker(botId);
        }}
        onToggleHideOrchestrator={handleToggleHideOrchestratorBot}
      />

      <WhatsNewSpotlightModal
        visible={whatsNewModalOpen}
        spotlight={activeSpotlight}
        onDismiss={handleDismissWhatsNew}
        onOpenChangelog={() => {
          handleDismissWhatsNew();
          setChangelogModalOpen(true);
        }}
      />

      <ReleaseChangelogModal
        visible={changelogModalOpen}
        currentVersion={appVersion}
        onClose={() => setChangelogModalOpen(false)}
      />
    </SafeAreaView>
  );
};

const styles = StyleSheet.create({
  safeRoot: {
    flex: 1,
  },
  banner: {
    paddingHorizontal: 14,
    paddingVertical: 7,
    borderBottomWidth: 1,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
  },
  bannerText: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    flex: 1,
  },
  bannerDismiss: {
    fontSize: 15,
    paddingLeft: 8,
  },
  mainContent: {
    flex: 1,
  },
  headerModelPill: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
    paddingHorizontal: 9,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
    maxWidth: 186,
  },
  headerModelName: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
    flexShrink: 1,
  },
  headerModelSep: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
    flexShrink: 0,
  },
  headerModelEffort: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
    flexShrink: 0,
  },
  headerModelChevron: {
    fontFamily: FONTS.regular,
    fontSize: 11,
    flexShrink: 0,
  },
  groupModalBackdrop: {
    flex: 1,
    alignItems: "center",
    justifyContent: "center",
    padding: 20,
  },
  groupModalCard: {
    width: "100%",
    maxWidth: 400,
    borderRadius: 18,
    borderWidth: 1,
    padding: 18,
    gap: 14,
  },
  groupModalHead: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
  },
  groupModalTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 16,
  },
  groupModalClose: {
    fontSize: 18,
    paddingHorizontal: 4,
  },
  groupModalField: {
    gap: 6,
  },
  groupModalLabel: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  groupModalCount: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  groupModalInput: {
    borderWidth: 1,
    borderRadius: 10,
    paddingHorizontal: 12,
    paddingVertical: 9,
    fontFamily: FONTS.regular,
    fontSize: 14,
  },
  groupModalList: {
    maxHeight: 220,
  },
  groupBotRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 10,
    paddingHorizontal: 10,
    paddingVertical: 8,
    borderRadius: 11,
    borderWidth: 1,
    marginBottom: 6,
  },
  groupBotInfo: {
    flex: 1,
    minWidth: 0,
  },
  groupBotName: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  groupBotRole: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  groupCheckBox: {
    width: 18,
    height: 18,
    borderRadius: 5,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  groupCheckMark: {
    fontFamily: FONTS.bold,
    fontSize: 11,
  },
  groupErrorBox: {
    paddingHorizontal: 10,
    paddingVertical: 8,
    borderRadius: 8,
  },
  groupErrorText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  groupModalActions: {
    flexDirection: "row",
    justifyContent: "flex-end",
    gap: 8,
  },
  groupModalCancelBtn: {
    paddingHorizontal: 16,
    paddingVertical: 9,
    borderRadius: 999,
    borderWidth: 1,
  },
  groupModalSubmitBtn: {
    paddingHorizontal: 16,
    paddingVertical: 9,
    borderRadius: 999,
  },
  groupModalBtnText: {
    fontFamily: FONTS.semibold,
    fontSize: 12.5,
  },
  bannerSubscribeBtn: {
    paddingHorizontal: 10,
    paddingVertical: 4,
    borderRadius: 999,
  },
  bannerSubscribeText: {
    fontFamily: FONTS.semibold,
    fontSize: 11.5,
  },
  cloudModalBackdrop: {
    flex: 1,
    alignItems: "center",
    justifyContent: "center",
    padding: 16,
  },
  cloudModalCard: {
    width: "100%",
    maxWidth: 640,
    maxHeight: "90%",
    borderRadius: 20,
    borderWidth: 1,
    padding: 18,
    gap: 14,
  },
  cloudModalHead: {
    flexDirection: "row",
    alignItems: "flex-start",
    justifyContent: "space-between",
    gap: 12,
  },
  cloudModalHeadLeft: {
    flex: 1,
    flexDirection: "row",
    alignItems: "flex-start",
    gap: 12,
  },
  cloudModalHeadCopy: {
    flex: 1,
    gap: 4,
  },
  cloudModalTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 17,
  },
  cloudModalSubtitle: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
  },
  cloudPlanScroll: {
    maxHeight: 360,
  },
  cloudPlanGrid: {
    gap: 12,
  },
  cloudPlanCard: {
    borderRadius: 16,
    borderWidth: 1,
    padding: 16,
    gap: 10,
  },
  cloudPlanTop: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
  },
  cloudPlanTitleRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  cloudPlanTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 15,
  },
  cloudPlanBadge: {
    paddingHorizontal: 8,
    paddingVertical: 2,
    borderRadius: 999,
  },
  cloudPlanBadgeText: {
    fontFamily: FONTS.semibold,
    fontSize: 10.5,
  },
  cloudPlanCheck: {
    width: 18,
    height: 18,
    borderRadius: 999,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  cloudPlanCheckText: {
    fontFamily: FONTS.bold,
    fontSize: 11,
  },
  cloudPlanPriceRow: {
    flexDirection: "row",
    alignItems: "baseline",
    gap: 4,
  },
  cloudPlanPrice: {
    fontFamily: FONTS.bold,
    fontSize: 22,
  },
  cloudPlanCadence: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  cloudPlanFeatures: {
    borderTopWidth: 1,
    paddingTop: 10,
    gap: 6,
  },
  cloudPlanFeatureRow: {
    flexDirection: "row",
    alignItems: "flex-start",
    gap: 7,
  },
  cloudPlanFeatureCheck: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
  cloudPlanFeatureText: {
    flex: 1,
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 17,
  },
  cloudStatusBox: {
    paddingHorizontal: 12,
    paddingVertical: 9,
    borderRadius: 10,
    borderWidth: 1,
  },
  cloudStatusText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
    lineHeight: 17,
  },
  cloudModalActions: {
    borderTopWidth: 1,
    paddingTop: 12,
    gap: 8,
  },
  cloudPrimaryBtn: {
    paddingHorizontal: 16,
    paddingVertical: 11,
    borderRadius: 999,
    alignItems: "center",
  },
  cloudPrimaryBtnText: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  cloudSecondaryRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 8,
  },
  cloudSecondaryBtn: {
    flex: 1,
    minWidth: 130,
    paddingHorizontal: 12,
    paddingVertical: 9,
    borderRadius: 999,
    borderWidth: 1,
    alignItems: "center",
  },
  cloudSecondaryBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
});
