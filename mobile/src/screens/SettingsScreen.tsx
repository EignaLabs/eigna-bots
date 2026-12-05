import React, { useState } from "react";
import {
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import { HarnessBrandIcon } from "../components/HarnessBrandIcon";
import {
  AppState,
  cloudPlanMeta,
  SETTINGS_TABS,
  SettingsTab,
} from "../lib/appState";
import {
  acceptedObservationCount,
  queuedForNextVersionCount,
} from "../lib/crossHarnessLearning";
import {
  buildLocalVaultUri,
  EIGNA_PROTOCOL_HEADER,
  EIGNA_PROTOCOL_VERSION,
} from "../lib/eignaProtocol";
import { displayNameForAccount } from "../lib/gatewayApi";
import {
  CONNECT_PROVIDERS,
  getProviderSpec,
  ProviderId,
} from "../lib/providerCatalog";
import { FONTS, RADII, ThemeMode } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";
import { PluginsScreen } from "./PluginsScreen";
import { SharedVmScreen } from "./SharedVmScreen";

interface SettingsScreenProps {
  state: AppState;
  onSelectTab: (tab: SettingsTab) => void;
  onSetTheme: (mode: ThemeMode) => void;
  onToggleEignaOnly: () => void;
  onToggleAutoRouter: () => void;
  onToggleLearnExternal: () => void;
  onSyncLearningBucket: () => void;
  onClearLearningQueue: () => void;
  onToggleHarness: (harnessId: string) => void;
  onConnectProvider: (
    providerId: ProviderId,
    apiKey: string,
    baseUrl?: string
  ) => void;
  onSyncHarnessModels: (harnessId: string) => void;
  onSelectHarnessModel: (harnessId: string, modelId: string) => void;
  onSaveGatewayConfig: (gatewayUrl: string, apiKey: string) => void;
  onSyncModels: () => void;
  onSwitchOrg: (orgSlug: string) => void;
  onSignOut: () => void;
  onExportBackup: () => void;
  onTogglePlugin: (slug: string) => void;
  onSetPluginCategoryFilter: (cat: string) => void;
  onLoadMorePlugins: () => void;
  onTestMarketsMcp: (url: string) => void;
  onWakeVm: () => void;
  onSleepVm: () => void;
  onRunVmCheck: () => void;
  onResetVm: () => void;
}

/**
 * Unified Settings hub matching desktop 1:1:
 * General | Plugins | Shared VM | Imports.
 */
export const SettingsScreen: React.FC<SettingsScreenProps> = ({
  state,
  onSelectTab,
  onSetTheme,
  onToggleEignaOnly,
  onToggleAutoRouter,
  onToggleLearnExternal,
  onSyncLearningBucket,
  onClearLearningQueue,
  onToggleHarness,
  onConnectProvider,
  onSyncHarnessModels,
  onSelectHarnessModel,
  onSaveGatewayConfig,
  onSyncModels,
  onSwitchOrg,
  onSignOut,
  onExportBackup,
  onTogglePlugin,
  onSetPluginCategoryFilter,
  onLoadMorePlugins,
  onTestMarketsMcp,
  onWakeVm,
  onSleepVm,
  onRunVmCheck,
  onResetVm,
}) => {
  const { theme } = useTheme();
  const [gatewayInput, setGatewayInput] = useState(state.gatewayUrl);
  const [apiKeyInput, setApiKeyInput] = useState(state.apiKey ?? "");
  const [selectedProviderId, setSelectedProviderId] = useState<ProviderId>(
    CONNECT_PROVIDERS[1].id
  );
  const [providerApiKey, setProviderApiKey] = useState("");
  const [providerBaseUrl, setProviderBaseUrl] = useState("");
  const selectedProvider = getProviderSpec(selectedProviderId);

  const handleSelectProvider = (id: ProviderId) => {
    const spec = getProviderSpec(id);
    setSelectedProviderId(id);
    setProviderApiKey("");
    setProviderBaseUrl(spec.needsBaseUrl ? spec.defaultEndpoint : "");
  };

  const handleConnectProvider = () => {
    const key = providerApiKey.trim();
    const url = selectedProvider.needsBaseUrl ? providerBaseUrl.trim() : undefined;
    if (selectedProvider.requiresApiKey && !key) return;
    if (selectedProvider.needsBaseUrl && !url && !selectedProvider.defaultEndpoint) return;
    onConnectProvider(selectedProviderId, key, url);
    setProviderApiKey("");
  };

  const accountHeading = (() => {
    if (!state.account) return "";
    const name = displayNameForAccount(state.account);
    if (name.toLowerCase() === state.account.email.toLowerCase()) {
      return state.account.orgName;
    }
    return `${name} · ${state.account.orgName}`;
  })();

  const memberships = state.account?.memberships ?? [];
  const queuedObsCount = queuedForNextVersionCount(state.learningObservations);
  const acceptedObsCount = acceptedObservationCount(state.learningObservations);
  const totalObsCount = state.learningObservations.length;

  return (
    <ScrollView
      style={[styles.screen, { backgroundColor: theme.canvas }]}
      contentContainerStyle={styles.content}
      keyboardShouldPersistTaps="handled"
      showsVerticalScrollIndicator={false}
    >
      {/* Header + 4-tab navigation (General | Plugins | Shared VM | Imports) */}
      <View style={styles.headerBlock}>
        <Text style={[styles.title, { color: theme.ink }]}>Settings</Text>
        <View style={styles.tabRow}>
          {SETTINGS_TABS.map((tab) => {
            const active = state.settingsTab === tab.id;
            return (
              <Pressable
                key={tab.id}
                accessibilityRole="tab"
                accessibilityState={{ selected: active }}
                onPress={() => onSelectTab(tab.id)}
                style={[
                  styles.tabPill,
                  {
                    backgroundColor: active ? theme.accent : theme.surface,
                    borderColor: active ? theme.accent : theme.line,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.tabText,
                    { color: active ? theme.accentInk : theme.ink },
                  ]}
                >
                  {tab.label}
                </Text>
              </Pressable>
            );
          })}
        </View>
      </View>

      {state.settingsTab === "general" ? (
        <>
          {/* Account & Organization card */}
          <View
            style={[
              styles.card,
              { backgroundColor: theme.surface, borderColor: theme.line },
            ]}
          >
            <View style={styles.cardHeader}>
              <Text style={[styles.cardTitle, { color: theme.ink }]}>
                Account
              </Text>
              <View style={[styles.pillBadge, { backgroundColor: theme.okBg }]}>
                <Text style={[styles.pillBadgeText, { color: theme.okInk }]}>
                  {state.account ? "Signed in" : "Locked"}
                </Text>
              </View>
            </View>

            {state.account ? (
              <View
                style={[
                  styles.accountBanner,
                  { backgroundColor: theme.okBg, borderColor: theme.okInk },
                ]}
              >
                <View style={styles.accountInfo}>
                  <Text style={[styles.accountTitle, { color: theme.okInk }]}>
                    {accountHeading}
                  </Text>
                  <Text style={[styles.accountSub, { color: theme.okInk }]}>
                    {state.account.email}
                  </Text>
                </View>
                <View style={styles.accountActions}>
                  <Pressable
                    onPress={onSyncModels}
                    style={[
                      styles.smallPill,
                      {
                        backgroundColor: theme.surface,
                        borderColor: theme.okInk,
                      },
                    ]}
                  >
                    <Text
                      style={[styles.smallPillText, { color: theme.okInk }]}
                    >
                      Sync
                    </Text>
                  </Pressable>
                  <Pressable
                    onPress={onSignOut}
                    style={[
                      styles.smallPill,
                      {
                        backgroundColor: theme.dangerBg,
                        borderColor: theme.dangerBg,
                      },
                    ]}
                  >
                    <Text
                      style={[styles.smallPillText, { color: theme.dangerInk }]}
                    >
                      Sign out
                    </Text>
                  </Pressable>
                </View>
              </View>
            ) : null}

            {memberships.length > 1 ? (
              <View style={styles.fieldGroup}>
                <Text style={[styles.fieldLabel, { color: theme.soft }]}>
                  Organization
                </Text>
                <View style={styles.orgPillsRow}>
                  {memberships.map((m) => {
                    const isCur = m.orgId === state.account?.orgId;
                    return (
                      <Pressable
                        key={m.orgId}
                        onPress={() => onSwitchOrg(m.orgSlug)}
                        style={[
                          styles.smallPill,
                          {
                            backgroundColor: isCur ? theme.okBg : theme.sunk,
                            borderColor: isCur ? theme.okInk : theme.line,
                          },
                        ]}
                      >
                        <Text
                          style={[
                            styles.smallPillText,
                            { color: isCur ? theme.okInk : theme.ink },
                          ]}
                        >
                          {m.orgDisplayName}
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>
              </View>
            ) : null}

            <View style={styles.fieldGroup}>
              <Text style={[styles.fieldLabel, { color: theme.soft }]}>
                API URL
              </Text>
              <TextInput
                value={gatewayInput}
                onChangeText={setGatewayInput}
                placeholder="https://api.eigna.ai"
                placeholderTextColor={theme.muted}
                autoCapitalize="none"
                style={[
                  styles.input,
                  {
                    backgroundColor: theme.surface,
                    borderColor: theme.lineStrong,
                    color: theme.ink,
                  },
                ]}
              />
            </View>

            <View style={styles.fieldGroup}>
              <Text style={[styles.fieldLabel, { color: theme.soft }]}>
                API key
              </Text>
              <TextInput
                value={apiKeyInput}
                onChangeText={setApiKeyInput}
                placeholder="eigna_sk_..."
                placeholderTextColor={theme.muted}
                secureTextEntry
                autoCapitalize="none"
                style={[
                  styles.input,
                  {
                    backgroundColor: theme.surface,
                    borderColor: theme.lineStrong,
                    color: theme.ink,
                  },
                ]}
              />
            </View>

            <View style={styles.rowActions}>
              <Pressable
                onPress={() => onSaveGatewayConfig(gatewayInput, apiKeyInput)}
                style={[
                  styles.secondaryPill,
                  {
                    backgroundColor: theme.surface,
                    borderColor: theme.lineStrong,
                  },
                ]}
              >
                <Text style={[styles.secondaryPillText, { color: theme.ink }]}>
                  Save
                </Text>
              </Pressable>
              <Pressable
                onPress={onSyncModels}
                style={[styles.primaryPill, { backgroundColor: theme.accent }]}
              >
                <Text
                  style={[styles.primaryPillText, { color: theme.accentInk }]}
                >
                  Sync models
                </Text>
              </Pressable>
            </View>
          </View>

          {/* Privacy card (clear Private mode + Auto routing copy) */}
          <View
            style={[
              styles.card,
              { backgroundColor: theme.surface, borderColor: theme.line },
            ]}
          >
            <View style={styles.cardHeader}>
              <Text style={[styles.cardTitle, { color: theme.ink }]}>
                Privacy
              </Text>
              <View
                style={[
                  styles.pillBadge,
                  {
                    backgroundColor: state.eignaOnlyMode
                      ? theme.okBg
                      : theme.sunk,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.pillBadgeText,
                    { color: state.eignaOnlyMode ? theme.okInk : theme.soft },
                  ]}
                >
                  {state.eignaOnlyMode ? "Private" : "Hybrid"}
                </Text>
              </View>
            </View>

            <Text style={[styles.toggleSub, { color: theme.soft }]}>
              Private work stays on Eigna. Public tasks can use external
              harnesses in one unified interface behind the Privacy Firewall.
            </Text>

            <View
              style={[
                styles.toggleCard,
                {
                  backgroundColor: state.eignaOnlyMode
                    ? theme.okBg
                    : theme.sunk,
                  borderColor: state.eignaOnlyMode ? theme.okInk : theme.line,
                },
              ]}
            >
              <View style={styles.toggleCopy}>
                <Text style={[styles.toggleTitle, { color: theme.ink }]}>
                  Private mode
                </Text>
                <Text
                  style={[
                    styles.toggleSub,
                    { color: state.eignaOnlyMode ? theme.okInk : theme.soft },
                  ]}
                >
                  {state.eignaOnlyMode
                    ? "Only your Eigna models run. External harnesses are blocked."
                    : "External harnesses allowed. Sensitive data is masked automatically."}
                </Text>
              </View>
              <Pressable
                onPress={onToggleEignaOnly}
                style={[
                  styles.smallPill,
                  {
                    backgroundColor: state.eignaOnlyMode
                      ? theme.okInk
                      : theme.surface,
                    borderColor: state.eignaOnlyMode
                      ? theme.okInk
                      : theme.lineStrong,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.smallPillText,
                    {
                      color: state.eignaOnlyMode ? theme.accentInk : theme.ink,
                    },
                  ]}
                >
                  {state.eignaOnlyMode ? "ON" : "OFF"}
                </Text>
              </Pressable>
            </View>

            <View
              style={[
                styles.toggleCard,
                { backgroundColor: theme.sunk, borderColor: theme.line },
              ]}
            >
              <View style={styles.toggleCopy}>
                <Text style={[styles.toggleTitle, { color: theme.ink }]}>
                  Auto routing
                </Text>
                <Text style={[styles.toggleSub, { color: theme.soft }]}>
                  Pick the best model and mask secrets automatically.
                </Text>
              </View>
              <Pressable
                onPress={onToggleAutoRouter}
                style={[
                  styles.smallPill,
                  {
                    backgroundColor: state.autoRouterEnabled
                      ? theme.okBg
                      : theme.surface,
                    borderColor: state.autoRouterEnabled
                      ? theme.okInk
                      : theme.lineStrong,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.smallPillText,
                    {
                      color: state.autoRouterEnabled ? theme.okInk : theme.ink,
                    },
                  ]}
                >
                  {state.autoRouterEnabled ? "ON" : "OFF"}
                </Text>
              </Pressable>
            </View>

            <View
              style={[
                styles.learningBox,
                { backgroundColor: theme.sunk, borderColor: theme.line },
              ]}
            >
              <View style={styles.learningHeaderRow}>
                <View style={styles.toggleCopy}>
                  <Text style={[styles.toggleTitle, { color: theme.ink }]}>
                    Learn from external harness replies
                  </Text>
                  <Text style={[styles.toggleSub, { color: theme.soft }]}>
                    Scrubbed answers from external harnesses feed your encrypted
                    Bucket so your next Eigna model version learns them into its
                    own weights.
                  </Text>
                </View>
                <Pressable
                  onPress={onToggleLearnExternal}
                  style={[
                    styles.smallPill,
                    {
                      backgroundColor: state.learnFromExternalHarnesses
                        ? theme.okBg
                        : theme.surface,
                      borderColor: state.learnFromExternalHarnesses
                        ? theme.okInk
                        : theme.lineStrong,
                    },
                  ]}
                >
                  <Text
                    style={[
                      styles.smallPillText,
                      {
                        color: state.learnFromExternalHarnesses
                          ? theme.okInk
                          : theme.ink,
                      },
                    ]}
                  >
                    {state.learnFromExternalHarnesses ? "ON" : "OFF"}
                  </Text>
                </Pressable>
              </View>

              <View
                style={[
                  styles.learningQueueFooter,
                  { borderTopColor: theme.hairlineSubtle },
                ]}
              >
                <Text style={[styles.learningCountText, { color: theme.soft }]}>
                  {acceptedObsCount > 0
                    ? `${queuedObsCount} ${queuedObsCount === 1 ? "observation" : "observations"} queued for next version (${acceptedObsCount} useful)`
                    : `${queuedObsCount} ${queuedObsCount === 1 ? "observation" : "observations"} queued for next version`}
                </Text>
                <View style={styles.learningActions}>
                  <Pressable
                    onPress={onSyncLearningBucket}
                    style={[
                      styles.smallPill,
                      {
                        backgroundColor: theme.accent,
                        borderColor: theme.accent,
                      },
                    ]}
                  >
                    <Text
                      style={[styles.smallPillText, { color: theme.accentInk }]}
                    >
                      {state.syncingLearningBucket
                        ? "Syncing..."
                        : "Sync to Bucket"}
                    </Text>
                  </Pressable>
                  {totalObsCount > 0 ? (
                    <Pressable
                      onPress={onClearLearningQueue}
                      style={[
                        styles.smallPill,
                        {
                          backgroundColor: theme.surface,
                          borderColor: theme.lineStrong,
                        },
                      ]}
                    >
                      <Text
                        style={[styles.smallPillText, { color: theme.ink }]}
                      >
                        Clear queue
                      </Text>
                    </Pressable>
                  ) : null}
                </View>
              </View>
            </View>
          </View>

          {/* Appearance card */}
          <View
            style={[
              styles.card,
              { backgroundColor: theme.surface, borderColor: theme.line },
            ]}
          >
            <View style={styles.cardHeader}>
              <Text style={[styles.cardTitle, { color: theme.ink }]}>
                Appearance
              </Text>
              <View style={styles.appearancePills}>
                {(["light", "dark"] as const).map((m) => {
                  const active = state.themeMode === m;
                  return (
                    <Pressable
                      key={m}
                      onPress={() => onSetTheme(m)}
                      style={[
                        styles.smallPill,
                        {
                          backgroundColor: active ? theme.accent : theme.sunk,
                          borderColor: active ? theme.accent : theme.line,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.smallPillText,
                          { color: active ? theme.accentInk : theme.ink },
                        ]}
                      >
                        {m === "light" ? "Light" : "Dark"}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>
            </View>
          </View>

          {/* Harnesses section with Zed / OpenBot-style rounded bordered brand tiles */}
          <View style={styles.subHeaderRow}>
            <Text style={[styles.subHeaderTitle, { color: theme.ink }]}>
              Harnesses{" "}
              <Text style={{ color: theme.muted, fontFamily: FONTS.regular }}>
                {state.harnesses.length} ready
              </Text>
            </Text>
          </View>

          <View style={styles.list}>
            {state.harnesses.map((h) => {
              const connected = h.status === "connected";
              const discovered = h.discoveredModels ?? [];
              return (
                <View
                  key={h.id}
                  style={[
                    styles.harnessCardWrap,
                    { backgroundColor: theme.surface, borderColor: theme.line },
                  ]}
                >
                  <View style={styles.harnessRow}>
                    <HarnessBrandIcon kind={h.kind} size={34} />
                    <View style={styles.harnessCopy}>
                      <View style={styles.harnessTop}>
                        <Text style={[styles.harnessName, { color: theme.ink }]}>
                          {h.name}
                        </Text>
                        <View
                          style={[
                            styles.pillBadge,
                            {
                              backgroundColor:
                                h.status === "available"
                                  ? theme.sunk
                                  : theme.okBg,
                            },
                          ]}
                        >
                          <Text
                            style={[
                              styles.pillBadgeText,
                              {
                                color:
                                  h.status === "available"
                                    ? theme.muted
                                    : theme.okInk,
                              },
                            ]}
                          >
                            {connected
                              ? "Connected"
                              : h.status === "ready"
                                ? "Ready"
                                : "Available"}
                          </Text>
                        </View>
                        {discovered.length > 0 ? (
                          <View
                            style={[
                              styles.pillBadge,
                              { backgroundColor: theme.infoBg },
                            ]}
                          >
                            <Text
                              style={[
                                styles.pillBadgeText,
                                { color: theme.infoInk },
                              ]}
                            >
                              {discovered.length}{" "}
                              {discovered.length === 1 ? "model" : "models"}
                            </Text>
                          </View>
                        ) : null}
                      </View>
                      <Text
                        numberOfLines={1}
                        style={[styles.harnessDetail, { color: theme.soft }]}
                      >
                        {h.detail}
                      </Text>
                    </View>

                    <View style={styles.harnessActions}>
                      {h.providerId ? (
                        <Pressable
                          onPress={() => onSyncHarnessModels(h.id)}
                          style={[
                            styles.harnessBtn,
                            {
                              backgroundColor: theme.sunk,
                              borderColor: theme.lineStrong,
                            },
                          ]}
                        >
                          <Text
                            style={[
                              styles.harnessBtnText,
                              { color: theme.ink },
                            ]}
                          >
                            Sync
                          </Text>
                        </Pressable>
                      ) : null}
                      <Pressable
                        onPress={() => onToggleHarness(h.id)}
                        style={[
                          styles.harnessBtn,
                          {
                            backgroundColor: connected
                              ? theme.okBg
                              : theme.accent,
                            borderColor: connected ? theme.okInk : theme.accent,
                          },
                        ]}
                      >
                        <Text
                          style={[
                            styles.harnessBtnText,
                            { color: connected ? theme.okInk : theme.accentInk },
                          ]}
                        >
                          {connected ? "Connected" : "Connect"}
                        </Text>
                      </Pressable>
                    </View>
                  </View>

                  {discovered.length > 0 ? (
                    <View style={styles.modelChipsWrap}>
                      {discovered.slice(0, 8).map((modelId) => {
                        const active = h.selectedModel === modelId;
                        return (
                          <Pressable
                            key={`${h.id}:${modelId}`}
                            onPress={() => onSelectHarnessModel(h.id, modelId)}
                            style={[
                              styles.modelChip,
                              {
                                backgroundColor: active
                                  ? theme.okBg
                                  : theme.sunk,
                                borderColor: active ? theme.okInk : theme.line,
                              },
                            ]}
                          >
                            <Text
                              numberOfLines={1}
                              style={[
                                styles.modelChipText,
                                { color: active ? theme.okInk : theme.ink },
                              ]}
                            >
                              {modelId}
                            </Text>
                          </Pressable>
                        );
                      })}
                    </View>
                  ) : null}
                </View>
              );
            })}
          </View>

          {/* 1-step Provider Picker (logo tiles, zero manual model/name fields) */}
          <View
            style={[
              styles.card,
              { backgroundColor: theme.surface, borderColor: theme.line },
            ]}
          >
            <View style={styles.fieldGroup}>
              <Text style={[styles.cardTitle, { color: theme.ink }]}>
                Connect provider
              </Text>
              <Text style={[styles.harnessDetail, { color: theme.soft }]}>
                Pick a provider and paste your API key. Models are discovered
                automatically.
              </Text>
            </View>

            <View style={styles.providerGrid}>
              {CONNECT_PROVIDERS.map((provider) => {
                const active = provider.id === selectedProviderId;
                const alreadyConnected = state.harnesses.some(
                  (h) => h.providerId === provider.id && h.status === "connected"
                );
                return (
                  <Pressable
                    key={provider.id}
                    accessibilityRole="button"
                    onPress={() => handleSelectProvider(provider.id)}
                    style={[
                      styles.providerTile,
                      {
                        backgroundColor: active
                          ? theme.surface3
                          : theme.surface2,
                        borderColor: active ? theme.accent : theme.line,
                      },
                    ]}
                  >
                    <HarnessBrandIcon kind={provider.iconVariant} size={30} />
                    <View style={styles.providerTileCopy}>
                      <Text
                        numberOfLines={1}
                        style={[styles.providerTileName, { color: theme.ink }]}
                      >
                        {provider.shortLabel}
                      </Text>
                      <Text
                        numberOfLines={1}
                        style={[
                          styles.providerTileMeta,
                          {
                            color: alreadyConnected ? theme.okInk : theme.muted,
                          },
                        ]}
                      >
                        {alreadyConnected
                          ? "Connected"
                          : provider.needsBaseUrl
                            ? "Base URL"
                            : "API key"}
                      </Text>
                    </View>
                  </Pressable>
                );
              })}
            </View>

            {selectedProvider.needsBaseUrl ? (
              <View style={styles.fieldGroup}>
                <Text style={[styles.fieldLabel, { color: theme.soft }]}>
                  Base URL
                </Text>
                <TextInput
                  value={providerBaseUrl}
                  onChangeText={setProviderBaseUrl}
                  placeholder={selectedProvider.baseUrlPlaceholder}
                  placeholderTextColor={theme.muted}
                  autoCapitalize="none"
                  style={[
                    styles.input,
                    {
                      backgroundColor: theme.surface,
                      borderColor: theme.lineStrong,
                      color: theme.ink,
                    },
                  ]}
                />
              </View>
            ) : null}

            <View style={styles.fieldGroup}>
              <Text style={[styles.fieldLabel, { color: theme.soft }]}>
                {selectedProvider.requiresApiKey
                  ? "Paste API key"
                  : "API key (optional)"}
              </Text>
              <TextInput
                value={providerApiKey}
                onChangeText={setProviderApiKey}
                placeholder={selectedProvider.apiKeyPlaceholder}
                placeholderTextColor={theme.muted}
                secureTextEntry
                autoCapitalize="none"
                style={[
                  styles.input,
                  {
                    backgroundColor: theme.surface,
                    borderColor: theme.lineStrong,
                    color: theme.ink,
                  },
                ]}
              />
            </View>

            <Pressable
              accessibilityRole="button"
              onPress={handleConnectProvider}
              style={[styles.primaryPill, { backgroundColor: theme.accent }]}
            >
              <Text
                style={[styles.primaryPillText, { color: theme.accentInk }]}
              >
                Connect
              </Text>
            </Pressable>
          </View>

          {/* Cloud & credits card */}
          {(() => {
            const quota = state.cloudQuota;
            const meta = cloudPlanMeta(quota.plan);
            const isFree = quota.plan === "free_local";
            const creditsFormatted = `$${(Math.max(0, quota.creditBalanceCents) / 100).toFixed(2)}`;
            const hoursText =
              meta.includedVmHoursPerMonth === null
                ? "Dedicated pool"
                : meta.includedVmHoursPerMonth === 0
                  ? "0 h"
                  : `${(
                      Math.max(
                        0,
                        meta.includedVmHoursPerMonth * 60 -
                          quota.vmMinutesUsedThisMonth
                      ) / 60
                    ).toFixed(1)} / ${meta.includedVmHoursPerMonth} h`;
            return (
              <View
                style={[
                  styles.card,
                  { backgroundColor: theme.surface, borderColor: theme.line },
                ]}
              >
                <View style={styles.cardHeader}>
                  <Text style={[styles.cardTitle, { color: theme.ink }]}>
                    Cloud & credits
                  </Text>
                  <View
                    style={[
                      styles.pillBadge,
                      {
                        backgroundColor: isFree ? theme.okBg : theme.infoBg,
                      },
                    ]}
                  >
                    <Text
                      style={[
                        styles.pillBadgeText,
                        { color: isFree ? theme.okInk : theme.infoInk },
                      ]}
                    >
                      {meta.displayName} · {meta.priceLabel}
                    </Text>
                  </View>
                </View>

                <View style={styles.specsList}>
                  <SpecRow
                    label="Saved cloud bots"
                    value={
                      meta.maxSavedCloudBots === null
                        ? `${quota.savedCloudBots} / Pool quota`
                        : `${quota.savedCloudBots} / ${meta.maxSavedCloudBots}`
                    }
                  />
                  <SpecRow
                    label="Active VMs"
                    value={`${quota.activeCloudVms} / ${meta.maxActiveCloudVms}`}
                  />
                  <SpecRow label="VM hours left" value={hoursText} />
                  <SpecRow label="Credits" value={creditsFormatted} />
                  <SpecRow
                    label="Auto-pause"
                    value={
                      meta.idleAutoPauseMinutes > 0
                        ? `${meta.idleAutoPauseMinutes} min idle`
                        : "Local only"
                    }
                  />
                </View>

                {isFree ? (
                  <View
                    style={[
                      styles.accountBanner,
                      {
                        backgroundColor: theme.warnBg,
                        borderColor: theme.warnInk,
                      },
                    ]}
                  >
                    <View style={styles.accountInfo}>
                      <Text
                        style={[styles.accountSub, { color: theme.warnInk }]}
                      >
                        Local Bots stay free and unlimited. Upgrade to Pro Cloud
                        ($29/mo) for 15 isolated cloud VMs with 5 min idle
                        auto-pause.
                      </Text>
                    </View>
                  </View>
                ) : null}
              </View>
            );
          })()}

          {/* Security & Vault card */}
          <View
            style={[
              styles.card,
              {
                backgroundColor: theme.surface,
                borderColor: theme.lineStrong,
              },
            ]}
          >
            <View style={styles.cardHeader}>
              <Text style={[styles.cardTitle, { color: theme.ink }]}>
                Security
              </Text>
              <View style={[styles.pillBadge, { backgroundColor: theme.okBg }]}>
                <Text style={[styles.pillBadgeText, { color: theme.okInk }]}>
                  Protected
                </Text>
              </View>
            </View>

            <View style={styles.specsList}>
              <SpecRow label="Protocol" value="eigna:// (v1)" />
              <SpecRow
                label="Wire header"
                value={`${EIGNA_PROTOCOL_HEADER}: ${EIGNA_PROTOCOL_VERSION}`}
              />
              <SpecRow label="Vault URI" value={buildLocalVaultUri()} />
              <SpecRow label="Auth" value="PKCE S256 · HQ Whitelist" />
              <SpecRow
                label="Offline receipt"
                value={
                  state.hqApproved
                    ? "Verified · Device-bound HMAC"
                    : "Locked"
                }
              />
              <SpecRow label="Transport" value="TLS 1.3 · HTTPS" />
            </View>

            <Pressable
              onPress={onExportBackup}
              style={[styles.primaryPill, { backgroundColor: theme.accent }]}
            >
              <Text
                style={[styles.primaryPillText, { color: theme.accentInk }]}
              >
                Export backup
              </Text>
            </Pressable>
          </View>
        </>
      ) : null}

      {state.settingsTab === "plugins" ? (
        <PluginsScreen
          state={state}
          embedded
          onTogglePlugin={onTogglePlugin}
          onSetCategoryFilter={onSetPluginCategoryFilter}
          onLoadMore={onLoadMorePlugins}
          onTestMarketsMcp={onTestMarketsMcp}
        />
      ) : null}

      {state.settingsTab === "shared-vm" ? (
        <SharedVmScreen
          state={state}
          embedded
          onWake={onWakeVm}
          onSleep={onSleepVm}
          onRunCheck={onRunVmCheck}
          onReset={onResetVm}
        />
      ) : null}

      {state.settingsTab === "imports" ? (
        <View
          style={[
            styles.card,
            { backgroundColor: theme.surface, borderColor: theme.line },
          ]}
        >
          <View style={styles.cardHeader}>
            <Text style={[styles.cardTitle, { color: theme.ink }]}>
              Imports
            </Text>
            <View style={[styles.pillBadge, { backgroundColor: theme.sunk }]}>
              <Text style={[styles.pillBadgeText, { color: theme.soft }]}>
                Desktop sync
              </Text>
            </View>
          </View>
          <Text style={[styles.toggleSub, { color: theme.soft }]}>
            Import sessions from your local coding tools on Eigna Bots Desktop
            and access them here through your encrypted vault.
          </Text>
          <View style={styles.specsList}>
            <SpecRow label="Source" value="Local desktop coding tools" />
            <SpecRow label="Transport" value="eigna:// encrypted vault" />
          </View>
        </View>
      ) : null}
    </ScrollView>
  );
};

const SpecRow: React.FC<{ label: string; value: string }> = ({
  label,
  value,
}) => {
  const { theme } = useTheme();
  return (
    <View
      style={[
        styles.specRow,
        { backgroundColor: theme.sunk, borderColor: theme.line },
      ]}
    >
      <Text style={[styles.specLabel, { color: theme.muted }]}>{label}</Text>
      <Text numberOfLines={1} style={[styles.specValue, { color: theme.ink }]}>
        {value}
      </Text>
    </View>
  );
};

const styles = StyleSheet.create({
  screen: {
    flex: 1,
  },
  content: {
    paddingHorizontal: 18,
    paddingTop: 18,
    paddingBottom: 34,
    gap: 14,
    maxWidth: 640,
    width: "100%",
    alignSelf: "center",
  },
  headerBlock: {
    gap: 12,
  },
  title: {
    fontFamily: FONTS.bold,
    fontSize: 22,
  },
  tabRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 7,
  },
  tabPill: {
    paddingHorizontal: 13,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
  },
  tabText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  card: {
    borderRadius: RADII.lg,
    borderWidth: 1,
    padding: 15,
    gap: 12,
  },
  cardHeader: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
  },
  cardTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 15,
  },
  pillBadge: {
    paddingHorizontal: 9,
    paddingVertical: 3,
    borderRadius: 999,
  },
  pillBadgeText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  accountBanner: {
    borderRadius: RADII.md,
    borderWidth: 1,
    padding: 12,
    gap: 10,
  },
  accountInfo: {
    gap: 2,
  },
  accountTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13.5,
  },
  accountSub: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  accountActions: {
    flexDirection: "row",
    gap: 8,
  },
  orgPillsRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 7,
  },
  smallPill: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  smallPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  fieldGroup: {
    gap: 5,
  },
  fieldLabel: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  input: {
    height: 40,
    borderRadius: 10,
    borderWidth: 1,
    paddingHorizontal: 12,
    fontFamily: FONTS.regular,
    fontSize: 13.5,
  },
  rowActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  primaryPill: {
    alignSelf: "flex-start",
    paddingHorizontal: 16,
    paddingVertical: 9,
    borderRadius: 999,
  },
  primaryPillText: {
    fontFamily: FONTS.medium,
    fontSize: 13,
  },
  secondaryPill: {
    paddingHorizontal: 14,
    paddingVertical: 9,
    borderRadius: 999,
    borderWidth: 1,
  },
  secondaryPillText: {
    fontFamily: FONTS.medium,
    fontSize: 13,
  },
  appearancePills: {
    flexDirection: "row",
    gap: 7,
  },
  subHeaderRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
  },
  subHeaderTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 14,
  },
  list: {
    gap: 8,
  },
  harnessCardWrap: {
    gap: 10,
    padding: 14,
    borderRadius: RADII.lg,
    borderWidth: 1,
  },
  harnessRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 11,
  },
  harnessActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    flexShrink: 0,
  },
  modelChipsWrap: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 6,
  },
  modelChip: {
    paddingHorizontal: 9,
    paddingVertical: 4,
    borderRadius: 999,
    borderWidth: 1,
  },
  modelChipText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  providerGrid: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 8,
  },
  providerTile: {
    width: "48%",
    minWidth: 136,
    flexDirection: "row",
    alignItems: "center",
    gap: 9,
    padding: 9,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  providerTileCopy: {
    flex: 1,
    minWidth: 0,
  },
  providerTileName: {
    fontFamily: FONTS.semibold,
    fontSize: 12.5,
  },
  providerTileMeta: {
    fontFamily: FONTS.regular,
    fontSize: 10.5,
  },
  harnessCopy: {
    flex: 1,
    minWidth: 0,
    gap: 4,
  },
  harnessTop: {
    flexDirection: "row",
    alignItems: "center",
    flexWrap: "wrap",
    gap: 8,
  },
  harnessName: {
    fontFamily: FONTS.semibold,
    fontSize: 14,
  },
  harnessDetail: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  harnessBtn: {
    paddingHorizontal: 13,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
    flexShrink: 0,
  },
  harnessBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  specsList: {
    gap: 7,
  },
  specRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    paddingHorizontal: 11,
    paddingVertical: 8,
    borderRadius: 10,
    borderWidth: 1,
  },
  specLabel: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  specValue: {
    fontFamily: FONTS.medium,
    fontSize: 12,
    flexShrink: 1,
  },
  toggleCard: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    paddingHorizontal: 12,
    paddingVertical: 10,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  toggleCopy: {
    flex: 1,
    minWidth: 0,
    gap: 2,
  },
  toggleTitle: {
    fontFamily: FONTS.medium,
    fontSize: 13.5,
  },
  toggleSub: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  learningBox: {
    paddingHorizontal: 12,
    paddingVertical: 10,
    borderRadius: RADII.md,
    borderWidth: 1,
    gap: 10,
  },
  learningHeaderRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
  },
  learningQueueFooter: {
    paddingTop: 8,
    borderTopWidth: 1,
    gap: 8,
  },
  learningCountText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  learningActions: {
    flexDirection: "row",
    flexWrap: "wrap",
    alignItems: "center",
    gap: 8,
  },
});
