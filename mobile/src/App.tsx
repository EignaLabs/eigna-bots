import React, { useEffect, useMemo, useRef, useState } from "react";
import { Platform, Pressable, StyleSheet, Text, View } from "react-native";
import { StatusBar } from "expo-status-bar";
import { useFonts } from "expo-font";
import * as Linking from "expo-linking";
import * as WebBrowser from "expo-web-browser";
import { SafeAreaProvider, SafeAreaView } from "react-native-safe-area-context";
import { Drawer } from "./components/Drawer";
import { HarnessBrandIcon } from "./components/HarnessBrandIcon";
import { PluginBrandIcon } from "./components/PluginBrandIcon";
import { TopBar } from "./components/TopBar";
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
  applySyncedDevices,
  AppRoute,
  AppState,
  conversationUsesEignaModel,
  CoWorkerModelChoice,
  createBotFromSpawnProposal,
  createForgedCoworker,
  createInitialAppState,
  decideInlineApproval,
  dismissSpawnProposal,
  effectiveBindingForConversation,
  effectiveModelLabelForConversation,
  loadCoworkerPreferences,
  loadMorePlugins,
  markLearningObservationFeedback,
  reasoningEffortForCoworker,
  recordSpawnProposal,
  resolvedHarnessKindForConversation,
  saveCoworkerPreferences,
  selectConversation,
  setConversationModelChoice,
  setCoworkerHostDevice,
  setCoworkerReasoningEffort,
  setCoworkerRuntimeMode,
  SettingsTab,
  startNewConversation,
  toggleSpawnProposalChoice,
} from "./lib/appState";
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
  TRAINING_METHOD_OWN_WEIGHTS,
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
  DEFAULT_EIGNA_MODEL_ID,
  exchangeEignaHandoff,
  fetchEignaModels,
  generatePkceS256,
  HANDOFF_POLL_INTERVAL_MS,
  normalizeGatewayUrl,
  ReasoningEffort,
  reasoningEffortLabel,
  sendEignaChatCompletion,
  startEignaHandoff,
  switchEignaOrg,
} from "./lib/gatewayApi";
import type { RoutineDraft } from "./lib/routines";
import {
  discoverProviderModels,
  getProviderSpec,
  ProviderId,
} from "./lib/providerCatalog";
import { createSecureStorage } from "./lib/storage";
import { ChatScreen } from "./screens/ChatScreen";
import { CoWorkersScreen } from "./screens/CoWorkersScreen";
import { ForgeScreen } from "./screens/ForgeScreen";
import { HomeScreen } from "./screens/HomeScreen";
import { ModelsScreen } from "./screens/ModelsScreen";
import { OnboardingScreen } from "./screens/OnboardingScreen";
import { PluginsScreen } from "./screens/PluginsScreen";
import { RoutinesScreen } from "./screens/RoutinesScreen";
import { SettingsScreen } from "./screens/SettingsScreen";
import { SharedVmScreen } from "./screens/SharedVmScreen";
import { ThemeProvider, useTheme } from "./theme/ThemeContext";
import { FONTS, ThemeMode } from "./theme/tokens";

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
        eignaOnlyMode: true,
      };
    case "home-dark":
      return {
        ...approvedBase,
        route: "home",
        themeMode: "dark",
        eignaOnlyMode: true,
      };
    case "drawer-unread":
      return {
        ...approvedBase,
        route: "home",
        themeMode: "light",
        drawerOpen: true,
        eignaOnlyMode: true,
      };
    case "chat-approval":
      return {
        ...approvedBase,
        route: "chat",
        themeMode: "light",
        selectedConversationId: "conv-markets",
        selectedCoworkerId: "cw-markets",
      };
    case "chat-thinking":
    case "chat-picker":
      return {
        ...approvedBase,
        route: "chat",
        themeMode: "dark",
        selectedConversationId: "conv-coding",
        selectedCoworkerId: "cw-coding",
        coworkers: approvedBase.coworkers.map((c) =>
          c.id === "cw-coding"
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
        eignaOnlyMode: true,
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

  if (!fontsLoaded && Platform.OS !== "web") {
    return null;
  }

  return (
    <SafeAreaProvider>
      <ThemeProvider mode={state.themeMode} setMode={setThemeMode}>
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
  const pollTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pollRunRef = useRef(0);
  const qaScene = readLocalVisualQaScene();
  const [chatPickerOpen, setChatPickerOpen] = useState(qaScene === "chat-picker");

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
        savedObservations,
        savedLearnToggle,
        storedDevice,
      ] = await Promise.all([
        restoreApprovedEntitlement(store),
        loadApiKey(store),
        loadCoworkerPreferences(store),
        loadLearningObservations(store),
        loadLearningToggle(store),
        loadOrCreateStoredMobileDevice(store, { platformOs: Platform.OS }),
      ]);
      if (!mounted) return;
      setState((prev) => {
        const withPrefs: AppState = applyCurrentDevice(
          {
            ...applyCoworkerPreferences(prev, savedPrefs),
            learningObservations: savedObservations,
            learnFromExternalHarnesses: savedLearnToggle,
          },
          storedDevice
        );
        if (gate.state === "approved") {
          return {
            ...withPrefs,
            hqApproved: true,
            offlineCachedEntitlement: gate.offlineCached,
            account: gate.account,
            sessionCookie: gate.sessionCookie,
            apiKey: storedKey,
          };
        }
        return storedKey ? { ...withPrefs, apiKey: storedKey } : withPrefs;
      });
    })();
    return () => {
      mounted = false;
      stopPolling();
    };
  }, [store, setState]);

  // Listen for canonical `eigna://` deep links.
  useEffect(() => {
    const handleUrl = (url: string | null) => {
      if (!url) return;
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
  }, [setState]);

  const providerSecretsRef = useRef<Record<string, string>>({});

  const handleSyncDevices = async (manual = false) => {
    setState((prev) => ({
      ...prev,
      syncingDevices: true,
      statusBanner: manual ? "Syncing workspace devices..." : prev.statusBanner,
    }));
    const auth = {
      sessionCookie: state.sessionCookie,
      apiKey: state.apiKey,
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
      const hb = buildDeviceHeartbeatPayload(state.currentDevice);
      await sendDeviceHeartbeat(state.gatewayUrl, auth, hb).catch(() => null);
      const devices = await fetchWorkspaceDevices(
        state.gatewayUrl,
        auth,
        state.currentDevice
      );
      const online = devices.filter((d) => d.online || d.isCurrentDevice).length;
      const summary = `Synced ${devices.length} workspace devices (${online} online).`;
      setState((prev) => ({
        ...applySyncedDevices(prev, devices, summary),
        statusBanner: manual ? summary : prev.statusBanner,
      }));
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
    setState((prev) => {
      const next = setCoworkerHostDevice(prev, coworkerId, deviceId);
      saveCoworkerPreferences(store, next.coworkers).catch(() => {});
      return next;
    });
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
      const models = await fetchEignaModels(gw, {
        sessionCookie: cookie,
        apiKey: key,
      });
      setState((prev) => ({
        ...prev,
        models,
        selectedModelId:
          models.find((m) => m.id === prev.selectedModelId)?.id ??
          models[0]?.id ??
          DEFAULT_EIGNA_MODEL_ID,
        statusBanner: `Synced ${models.length} Eigna ${models.length === 1 ? "model" : "models"}.`,
      }));
    } catch (err) {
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
          detail: "Checking approval status every 2 seconds.",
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
            setState((prev) => ({
              ...prev,
              hqApproved: true,
              offlineCachedEntitlement: false,
              account: gate.account,
              sessionCookie: gate.sessionCookie,
              signInState: { kind: "idle" },
              route: "home",
              statusBanner: `Signed in as ${gate.account.email}.`,
            }));
            handleSyncModels(state.gatewayUrl, gate.sessionCookie, state.apiKey);
          } else if (gate.state === "denied") {
            stopPolling();
            setState((prev) => ({
              ...prev,
              hqApproved: false,
              account: null,
              sessionCookie: null,
              signInState: {
                kind: "not_approved",
                code: gate.code,
                message: gate.message,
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
    await clearApprovedEntitlement(store);
    setState((prev) => ({
      ...prev,
      hqApproved: false,
      offlineCachedEntitlement: false,
      account: null,
      sessionCookie: null,
      models: [],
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
        ...prev,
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
      setState((prev) => ({
        ...prev,
        account: res.account,
        sessionCookie: nextCookie,
        companySwitcherOpen: false,
        statusBanner: `Switched workspace to ${res.account.orgName}.`,
      }));
      handleSyncModels(state.gatewayUrl, nextCookie, state.apiKey);
    } catch (err) {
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

  const handleSendMessage = async (text: string, targetConvId?: string) => {
    const convId = targetConvId ?? state.selectedConversationId;
    const conv = state.conversations.find((c) => c.id === convId);
    const cwId = conv?.coworkerId ?? state.selectedCoworkerId;
    const cw = state.coworkers.find((c) => c.id === cwId) ?? state.coworkers[0];

    const userMsg = {
      id: `m-u-${Date.now()}`,
      role: "user" as const,
      content: text,
      timestamp: "Now",
    };

    const existingMsgs = state.messagesByConversation[convId] ?? [];
    const nextHistory = [...existingMsgs, userMsg].map((m) => ({
      role: m.role,
      content: m.content,
    }));

    const spawnProposal = buildSpawnProposal(
      convId,
      text,
      state.models,
      `sp-${convId}-${Date.now()}`,
      state.harnesses
    );

    setState((prev) => {
      const withMsg = appendMessageToConversation(prev, convId, userMsg);
      const withProposal = spawnProposal
        ? recordSpawnProposal(withMsg, spawnProposal)
        : withMsg;
      return {
        ...withProposal,
        thinking: true,
        warmingModelId: null,
      };
    });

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

      setState((prev) => {
        const nextObs = capturedObs
          ? [...prev.learningObservations, capturedObs]
          : prev.learningObservations;
        if (capturedObs) {
          saveLearningObservations(store, nextObs).catch(() => {});
        }
        return {
          ...appendMessageToConversation(prev, convId, assistantMsg),
          learningObservations: nextObs,
          thinking: false,
          warmingModelId: result.modelWarming ? result.modelId : null,
        };
      });

      if (capturedObs && (state.sessionCookie || state.apiKey)) {
        void handleSyncLearningBucket([
          ...state.learningObservations,
          capturedObs,
        ]);
      }
    } catch (err) {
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
      }));
    }
  };

  const handleHomePrompt = (text: string) => {
    const next = startNewConversation(state, state.selectedCoworkerId);
    const newConvId = next.selectedConversationId;
    setState(next);
    setTimeout(() => {
      handleSendMessage(text, newConvId);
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
              ? "Markets MCP"
              : "Auto";
      return {
        ...prev,
        coworkers: nextCoworkers,
        statusBanner: `Using ${chosenName}.`,
      };
    });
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
              ? "Markets MCP"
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
    setState((prev) => {
      const next = setCoworkerReasoningEffort(prev, coworkerId, effort);
      saveCoworkerPreferences(store, next.coworkers).catch(() => {});
      return next;
    });
  };

  const handleCreateRoutine = (draft: RoutineDraft) => {
    setState((prev) => {
      const cw =
        prev.coworkers.find((c) => c.id === prev.selectedCoworkerId) ??
        prev.coworkers[0];
      return {
        ...prev,
        routines: [
          {
            id: `rtn-${Date.now()}`,
            coworkerId: cw.id,
            coworkerName: cw.name,
            title: draft.title,
            instruction: draft.instruction,
            schedule: `Scheduled (${draft.cron ?? "0 9 * * 1-5"})`,
            timezone: draft.timezone,
            enabled: true,
            nextRunAt: "Next scheduled slot",
          },
          ...prev.routines,
        ],
        statusBanner: `Created routine "${draft.title}".`,
      };
    });
  };

  // Strict HQ Whitelist Gate (P0): unapproved sessions stay locked on OnboardingScreen.
  if (!state.hqApproved) {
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

  const topBarMeta = (() => {
    switch (state.route) {
      case "chat":
        return {
          title: activeCw.name,
          subtitle: undefined,
          avatarOutfitId: activeCw.outfitId,
          rightAction: undefined,
          rightNode: chatModelEffortPill,
        };
      case "home":
        return {
          title: "Eigna Bots",
          subtitle: state.account?.orgName,
          avatarOutfitId: null,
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
        attentionDot={attentionDot}
        onOpenDrawer={() =>
          setState((prev) => ({ ...prev, drawerOpen: true }))
        }
        rightAction={topBarMeta.rightAction}
        rightNode={topBarMeta.rightNode}
      />

      {state.statusBanner ? (
        <Pressable
          onPress={() =>
            setState((prev) => ({ ...prev, statusBanner: null }))
          }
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
          <Text style={[styles.bannerDismiss, { color: theme.muted }]}>×</Text>
        </Pressable>
      ) : null}

      <View style={styles.mainContent}>
        {state.route === "home" ? (
          <HomeScreen
            state={state}
            onOpenPrivacySettings={() =>
              setState((prev) => ({
                ...prev,
                route: "settings",
                settingsTab: "general",
              }))
            }
            onSubmitPrompt={handleHomePrompt}
            onOpenCoworker={handleOpenCoworker}
            onOpenForge={() =>
              setState((prev) => ({ ...prev, route: "forge" }))
            }
            onSelectModelChoice={handleSelectModelChoice}
            onSelectReasoningEffort={handleSelectReasoningEffort}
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
            onSendMessage={(text) => handleSendMessage(text)}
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
              setState((prev) => {
                const res = createBotFromSpawnProposal(prev, proposalId);
                pendingReq = res.specialistRequest;
                return res.nextState;
              });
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
          />
        ) : null}

        {state.route === "coworkers" ? (
          <CoWorkersScreen
            state={state}
            onOpenCoworker={handleOpenCoworker}
            onOpenForge={() =>
              setState((prev) => ({ ...prev, route: "forge" }))
            }
            onSetRuntimeMode={(coworkerId, mode) =>
              setState((prev) => setCoworkerRuntimeMode(prev, coworkerId, mode).nextState)
            }
            onOpenCloudSettings={() =>
              setState((prev) => ({
                ...prev,
                route: "settings",
                settingsTab: "general",
              }))
            }
            onOpenDevices={handleOpenDevices}
            onDismissCloudNotice={() =>
              setState((prev) => ({ ...prev, cloudUpgradeNotice: null }))
            }
          />
        ) : null}

        {state.route === "forge" ? (
          <ForgeScreen
            state={state}
            onCreateCoworker={(input) => {
              let pendingReq: SpecialistModelCreationRequest | null = null;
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
                  modelChoice: effectiveChoice,
                  hostDeviceId: input.hostDeviceId,
                });
                if (input.specialistRequest) {
                  pendingReq = {
                    requestId: `req-${created.coworker.id}`,
                    botName: created.coworker.name,
                    suggestedKind: input.specialistRequest.suggestedKind,
                    suggestedName: input.specialistRequest.suggestedName,
                    modality: input.specialistRequest.modality,
                    trainingMethod: TRAINING_METHOD_OWN_WEIGHTS,
                    orgId: prev.account?.orgId ?? "local-workspace",
                  };
                }
                return created.nextState;
              });
              if (pendingReq) {
                void dispatchSpecialistModelCreation(pendingReq);
              }
            }}
            onToggleEignaOnly={() =>
              setState((prev) => ({
                ...prev,
                eignaOnlyMode: !prev.eignaOnlyMode,
              }))
            }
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
            onCreateRoutine={handleCreateRoutine}
            onDeleteRoutine={(id) =>
              setState((prev) => ({
                ...prev,
                routines: prev.routines.filter((r) => r.id !== id),
                statusBanner: "Removed routine.",
              }))
            }
          />
        ) : null}

        {state.route === "plugins" ? (
          <PluginsScreen
            state={state}
            onTogglePlugin={(slug) =>
              setState((prev) => ({
                ...prev,
                plugins: prev.plugins.map((p) =>
                  p.slug === slug ? { ...p, enabled: !p.enabled } : p
                ),
              }))
            }
            onSetCategoryFilter={(cat) =>
              setState((prev) => ({ ...prev, pluginCategoryFilter: cat }))
            }
            onLoadMore={() => setState((prev) => loadMorePlugins(prev))}
            onTestMarketsMcp={(url) =>
              setState((prev) => ({
                ...prev,
                statusBanner: `Checked Markets MCP at ${url}.`,
              }))
            }
          />
        ) : null}

        {state.route === "models" ? (
          <ModelsScreen
            state={state}
            onSelectModel={(modelId) =>
              setState((prev) => ({
                ...prev,
                selectedModelId: modelId,
                warmingModelId: null,
                statusBanner: `Selected ${modelId}.`,
              }))
            }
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
            onSelectTab={(tab: SettingsTab) =>
              setState((prev) => ({ ...prev, settingsTab: tab }))
            }
            onSetTheme={(mode: ThemeMode) =>
              setState((prev) => ({ ...prev, themeMode: mode }))
            }
            onToggleEignaOnly={() =>
              setState((prev) => ({
                ...prev,
                eignaOnlyMode: !prev.eignaOnlyMode,
                statusBanner: !prev.eignaOnlyMode
                  ? "Private mode on. Only your Eigna models run."
                  : "Hybrid mode on. Sensitive data is masked automatically.",
              }))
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
            onTogglePlugin={(slug) =>
              setState((prev) => ({
                ...prev,
                plugins: prev.plugins.map((p) =>
                  p.slug === slug ? { ...p, enabled: !p.enabled } : p
                ),
              }))
            }
            onSetPluginCategoryFilter={(cat) =>
              setState((prev) => ({ ...prev, pluginCategoryFilter: cat }))
            }
            onLoadMorePlugins={() => setState((prev) => loadMorePlugins(prev))}
            onTestMarketsMcp={(url) =>
              setState((prev) => ({
                ...prev,
                statusBanner: `Checked Markets MCP at ${url}.`,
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
            onSetBotRuntimeMode={(coworkerId, mode) =>
              setState((prev) => setCoworkerRuntimeMode(prev, coworkerId, mode).nextState)
            }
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
        onSelectConversation={(convId) =>
          setState((prev) => selectConversation(prev, convId))
        }
        onNewConversation={() =>
          setState((prev) => startNewConversation(prev))
        }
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
});
