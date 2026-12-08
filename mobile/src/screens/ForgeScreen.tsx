import React, { useEffect, useState } from "react";
import {
  ActivityIndicator,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import { HarnessBrandIcon } from "../components/HarnessBrandIcon";
import { LookCarousel } from "../components/LookCarousel";
import { PluginBrandIcon } from "../components/PluginBrandIcon";
import { AvatarId, avatarMetaFor } from "../data/avatars";
import {
  AppState,
  CoWorkerModelChoice,
  DEFAULT_BOT_VOICE_ID,
} from "../lib/appState";
import { effectiveDeviceName } from "../lib/devices";
import {
  BotModality,
  buildForgeRecommendation,
  effectiveSpawnDecision,
  spawnDecisionBadgeLabel,
  toggleSpawnProposalOverride,
} from "../lib/botSpawner";
import { DEFAULT_EIGNA_MODEL_ID } from "../lib/gatewayApi";
import { VoicePlaybackPhase } from "../lib/voicePlayback";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface ForgeScreenProps {
  state: AppState;
  presetModelId?: string | null;
  voicePreviewPhaseFor?: (voiceId: string) => VoicePlaybackPhase;
  onPreviewVoice?: (voiceId: string) => void;
  onGenerateAvatar?: (prompt: string) => Promise<string>;
  onCreateCoworker: (input: {
    name: string;
    role: string;
    instructions: string;
    outfitId: AvatarId;
    customAvatarB64?: string | null;
    voiceId?: string | null;
    modelChoice: CoWorkerModelChoice;
    hostDeviceId?: string | null;
    specialistRequest?: {
      suggestedKind: string;
      suggestedName: string;
      modality: BotModality;
    } | null;
  }) => void;
  onOpenHarnesses: () => void;
}

/**
 * Decluttered New Bot studio matching desktop v0.15.0+ 1:1:
 * Horizontal Look carousel with Prompt yours AI avatar generation,
 * Name & Role, persistent Voice selector with 3-state Preview,
 * and collapsed-by-default Advanced accordion (Instructions, Model Routing, Harnesses, Host device).
 */
export const ForgeScreen: React.FC<ForgeScreenProps> = ({
  state,
  presetModelId,
  voicePreviewPhaseFor,
  onPreviewVoice,
  onGenerateAvatar,
  onCreateCoworker,
  onOpenHarnesses,
}) => {
  const { theme } = useTheme();
  const [selectedOutfit, setSelectedOutfit] = useState<AvatarId>("b01");
  const [customAvatarB64, setCustomAvatarB64] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [role, setRole] = useState("");
  const [instructions, setInstructions] = useState("");
  const [selectedVoiceId, setSelectedVoiceId] = useState<string>(
    DEFAULT_BOT_VOICE_ID
  );
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const [modelChoice, setModelChoice] = useState<CoWorkerModelChoice>(() =>
    presetModelId
      ? { kind: "eigna", modelId: presetModelId }
      : { kind: "auto" }
  );
  const [selectedDeviceId, setSelectedDeviceId] = useState<string>(
    state.currentDevice.deviceId
  );
  const [overrideSteps, setOverrideSteps] = useState<number>(0);
  const [specialistRequest, setSpecialistRequest] = useState<{
    suggestedKind: string;
    suggestedName: string;
    modality: BotModality;
  } | null>(null);

  useEffect(() => {
    if (!presetModelId) return;
    setModelChoice({ kind: "eigna", modelId: presetModelId });
    const matched = state.models.find((m) => m.id === presetModelId);
    if (matched && !name.trim()) {
      setName(`${matched.name} Bot`);
    }
    if (matched && !role.trim() && matched.kind) {
      setRole(`${matched.kind} specialist`);
    }
  }, [presetModelId, state.models]);

  const activeLook = avatarMetaFor(selectedOutfit);
  const baseForgeRec = buildForgeRecommendation(
    name,
    role,
    instructions,
    state.models,
    state.harnesses
  );
  const liveForgeRec = (() => {
    if (!baseForgeRec) return null;
    const cycle =
      baseForgeRec.recommended.action === "use_harness_model" ? 3 : 2;
    const steps = overrideSteps % cycle;
    let cur = baseForgeRec;
    for (let i = 0; i < steps; i += 1) {
      cur = toggleSpawnProposalOverride(cur, state.models);
    }
    return cur;
  })();
  const liveDecision = liveForgeRec
    ? effectiveSpawnDecision(liveForgeRec)
    : null;

  const eignaModels =
    state.models.length > 0
      ? state.models
      : [
          {
            id: DEFAULT_EIGNA_MODEL_ID,
            name: "Eigna Base",
            tier: "base" as const,
            status: "ready" as const,
          },
        ];

  const selectedModelSummary = (() => {
    if (modelChoice.kind === "auto") return "Auto";
    if (modelChoice.kind === "eigna") {
      const m = eignaModels.find((item) => item.id === modelChoice.modelId);
      return m ? m.name : modelChoice.modelId;
    }
    if (modelChoice.kind === "harness") {
      return modelChoice.modelId
        ? `${modelChoice.label} · ${modelChoice.modelId}`
        : modelChoice.label;
    }
    return "Edel Markets MCP";
  })();

  const selectedDeviceObj =
    state.workspaceDevices.find((d) => d.deviceId === selectedDeviceId) ??
    state.currentDevice;
  const advancedSummaryPill = `${selectedModelSummary} · ${effectiveDeviceName(selectedDeviceObj)}`;

  const previewPhase: VoicePlaybackPhase = voicePreviewPhaseFor
    ? voicePreviewPhaseFor(selectedVoiceId)
    : "idle";

  const handleCreate = () => {
    onCreateCoworker({
      name: name.trim() || activeLook.name,
      role: role.trim() || activeLook.role,
      instructions: instructions.trim(),
      outfitId: selectedOutfit,
      customAvatarB64,
      voiceId: selectedVoiceId,
      modelChoice,
      hostDeviceId: selectedDeviceId || state.currentDevice.deviceId,
      specialistRequest,
    });
  };

  return (
    <ScrollView
      style={[styles.screen, { backgroundColor: theme.canvas }]}
      contentContainerStyle={styles.content}
      keyboardShouldPersistTaps="handled"
      showsVerticalScrollIndicator={false}
    >
      <View style={styles.headerBlock}>
        <Text style={[styles.title, { color: theme.ink }]}>New Bot</Text>
        <Text style={[styles.subtitle, { color: theme.soft }]}>
          Pick a look, name your Bot, and choose its voice.
        </Text>
      </View>

      {/* Horizontal Look carousel with Prompt yours custom AI portrait */}
      <View
        style={[
          styles.card,
          { backgroundColor: theme.surface, borderColor: theme.line },
        ]}
      >
        <LookCarousel
          selectedOutfit={selectedOutfit}
          customAvatarB64={customAvatarB64}
          onSelectOutfit={setSelectedOutfit}
          onChangeCustomAvatar={setCustomAvatarB64}
          onGenerateAvatar={onGenerateAvatar}
        />
      </View>

      {/* Core Identity + Voice card */}
      <View
        style={[
          styles.card,
          { backgroundColor: theme.surface, borderColor: theme.line },
        ]}
      >
        <View style={styles.fieldGroup}>
          <Text style={[styles.fieldLabel, { color: theme.soft }]}>Name</Text>
          <TextInput
            value={name}
            onChangeText={setName}
            placeholder="Release Engineer"
            placeholderTextColor={theme.muted}
            style={[
              styles.input,
              {
                backgroundColor: theme.canvas,
                borderColor: theme.lineStrong,
                color: theme.ink,
              },
            ]}
          />
        </View>

        <View style={styles.fieldGroup}>
          <Text style={[styles.fieldLabel, { color: theme.soft }]}>Role</Text>
          <TextInput
            value={role}
            onChangeText={setRole}
            placeholder="Code review"
            placeholderTextColor={theme.muted}
            style={[
              styles.input,
              {
                backgroundColor: theme.canvas,
                borderColor: theme.lineStrong,
                color: theme.ink,
              },
            ]}
          />
        </View>

        {/* Persistent Voice selector (Aria, Atlas, + org cloned voices) with 3-state Preview */}
        <View style={styles.fieldGroup}>
          <View style={styles.voiceHeaderRow}>
            <Text style={[styles.fieldLabel, { color: theme.soft }]}>Voice</Text>
            {onPreviewVoice ? (
              <Pressable
                accessibilityRole="button"
                onPress={() => onPreviewVoice(selectedVoiceId)}
                style={[
                  styles.previewPill,
                  {
                    backgroundColor:
                      previewPhase === "playing" ? theme.okBg : theme.surface2,
                    borderColor:
                      previewPhase === "playing"
                        ? theme.okInk
                        : theme.lineStrong,
                  },
                ]}
              >
                {previewPhase === "loading" ? (
                  <View style={styles.loadingRow}>
                    <ActivityIndicator size="small" color={theme.ink} />
                    <Text style={[styles.previewPillText, { color: theme.ink }]}>
                      Loading...
                    </Text>
                  </View>
                ) : (
                  <Text
                    style={[
                      styles.previewPillText,
                      {
                        color:
                          previewPhase === "playing" ? theme.okInk : theme.ink,
                      },
                    ]}
                  >
                    {previewPhase === "playing" ? "Stop" : "Preview"}
                  </Text>
                )}
              </Pressable>
            ) : null}
          </View>
          <View style={styles.chipWrap}>
            {state.botVoices.map((voice) => {
              const active = voice.id === selectedVoiceId;
              return (
                <Pressable
                  key={voice.id}
                  accessibilityRole="button"
                  onPress={() => setSelectedVoiceId(voice.id)}
                  style={[
                    styles.choiceChip,
                    {
                      backgroundColor: active ? theme.accent : theme.surface2,
                      borderColor: active ? theme.accent : theme.lineStrong,
                    },
                  ]}
                >
                  <Text
                    style={[
                      styles.choiceChipText,
                      { color: active ? theme.accentInk : theme.ink },
                    ]}
                  >
                    {voice.origin === "cloned"
                      ? `${voice.name} (Cloned)`
                      : voice.name}
                  </Text>
                </Pressable>
              );
            })}
          </View>
        </View>

        {/* Collapsible Advanced accordion (collapsed by default with concise summary pill) */}
        <View
          style={[
            styles.accordionBox,
            { backgroundColor: theme.surface2, borderColor: theme.line },
          ]}
        >
          <Pressable
            accessibilityRole="button"
            accessibilityState={{ expanded: advancedOpen }}
            onPress={() => setAdvancedOpen((open) => !open)}
            style={styles.accordionHeader}
          >
            <Text style={[styles.accordionTitle, { color: theme.ink }]}>
              {advancedOpen ? "Advanced ▴" : "Advanced ▾"}
            </Text>
            <View
              style={[
                styles.summaryPill,
                { backgroundColor: theme.sunk, borderColor: theme.line },
              ]}
            >
              <Text
                numberOfLines={1}
                style={[styles.summaryPillText, { color: theme.soft }]}
              >
                {advancedSummaryPill}
              </Text>
            </View>
          </Pressable>

          {advancedOpen ? (
            <View
              style={[
                styles.accordionBody,
                { borderTopColor: theme.hairlineSubtle },
              ]}
            >
              <View style={styles.fieldGroup}>
                <Text style={[styles.fieldLabel, { color: theme.soft }]}>
                  Instructions
                </Text>
                <TextInput
                  value={instructions}
                  onChangeText={setInstructions}
                  placeholder="Be concise and direct"
                  placeholderTextColor={theme.muted}
                  multiline
                  style={[
                    styles.inputMultiline,
                    {
                      backgroundColor: theme.canvas,
                      borderColor: theme.lineStrong,
                      color: theme.ink,
                    },
                  ]}
                />
              </View>

              {liveDecision ? (
                <View
                  style={[
                    styles.recBanner,
                    {
                      backgroundColor: theme.surface,
                      borderColor: theme.lineStrong,
                    },
                  ]}
                >
                  <View style={styles.recBadgesRow}>
                    <View
                      style={[
                        styles.recBadge,
                        styles.recBadgeWithIcon,
                        {
                          backgroundColor:
                            liveDecision.action === "reuse_existing_model" ||
                            liveDecision.action === "use_harness_model"
                              ? theme.okBg
                              : theme.infoBg,
                        },
                      ]}
                    >
                      <HarnessBrandIcon
                        kind={
                          liveDecision.action === "use_harness_model"
                            ? liveDecision.harnessKind
                            : "eigna"
                        }
                        size={14}
                      />
                      <Text
                        style={[
                          styles.recBadgeText,
                          {
                            color:
                              liveDecision.action === "reuse_existing_model" ||
                              liveDecision.action === "use_harness_model"
                                ? theme.okInk
                                : theme.infoInk,
                          },
                        ]}
                      >
                        {spawnDecisionBadgeLabel(liveDecision)}
                      </Text>
                    </View>
                  </View>
                  <Text style={[styles.recReason, { color: theme.soft }]}>
                    {liveDecision.reason}
                  </Text>
                  <View style={styles.recActionsRow}>
                    <Pressable
                      accessibilityRole="button"
                      onPress={() => {
                        if (liveDecision.action === "reuse_existing_model") {
                          setSpecialistRequest(null);
                          setModelChoice({
                            kind: "eigna",
                            modelId: liveDecision.modelId,
                          });
                        } else if (
                          liveDecision.action === "use_harness_model"
                        ) {
                          setSpecialistRequest(null);
                          setModelChoice({
                            kind: "harness",
                            harnessId:
                              liveDecision.harnessId ??
                              liveDecision.autoConnectId ??
                              "h-custom-endpoint",
                            label: liveDecision.harnessLabel,
                            modelId: liveDecision.modelId,
                          });
                        } else {
                          setSpecialistRequest({
                            suggestedKind: liveDecision.suggestedKind,
                            suggestedName: liveDecision.suggestedName,
                            modality: liveDecision.modality,
                          });
                          setModelChoice({
                            kind: "eigna",
                            modelId:
                              state.selectedModelId || DEFAULT_EIGNA_MODEL_ID,
                          });
                        }
                      }}
                      style={[
                        styles.recPrimaryBtn,
                        { backgroundColor: theme.accent },
                      ]}
                    >
                      <Text
                        style={[
                          styles.recPrimaryBtnText,
                          { color: theme.accentInk },
                        ]}
                      >
                        {liveDecision.action === "use_harness_model"
                          ? "Use harness"
                          : liveDecision.action === "reuse_existing_model"
                            ? "Apply reuse"
                            : "Train new specialist"}
                      </Text>
                    </Pressable>
                    <Pressable
                      accessibilityRole="button"
                      onPress={() => {
                        const cycle =
                          baseForgeRec?.recommended.action ===
                          "use_harness_model"
                            ? 3
                            : 2;
                        setOverrideSteps((prev) => (prev + 1) % cycle);
                        setSpecialistRequest(null);
                      }}
                      style={[
                        styles.recSecondaryBtn,
                        {
                          backgroundColor: theme.surface2,
                          borderColor: theme.lineStrong,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.recSecondaryBtnText,
                          { color: theme.ink },
                        ]}
                      >
                        Switch choice
                      </Text>
                    </Pressable>
                  </View>
                </View>
              ) : null}

              <View style={styles.modelHeader}>
                <Text style={[styles.label, { color: theme.ink }]}>
                  Model routing
                </Text>
                <Text style={[styles.switchHint, { color: theme.muted }]}>
                  Switch anytime
                </Text>
              </View>

              <View style={styles.routingRow}>
                <Pressable
                  onPress={() => setModelChoice({ kind: "auto" })}
                  style={[
                    styles.routingTile,
                    {
                      backgroundColor:
                        modelChoice.kind === "auto" ? theme.accent : theme.sunk,
                      borderColor:
                        modelChoice.kind === "auto"
                          ? theme.accent
                          : theme.lineStrong,
                    },
                  ]}
                >
                  <Text
                    style={[
                      styles.routingTitle,
                      {
                        color:
                          modelChoice.kind === "auto"
                            ? theme.accentInk
                            : theme.ink,
                      },
                    ]}
                  >
                    Auto
                  </Text>
                  <Text
                    style={[
                      styles.routingSub,
                      {
                        color:
                          modelChoice.kind === "auto"
                            ? theme.accentInk
                            : theme.muted,
                      },
                    ]}
                  >
                    Picks the best model
                  </Text>
                </Pressable>

                <Pressable
                  onPress={() =>
                    setModelChoice({
                      kind: "eigna",
                      modelId: state.selectedModelId || DEFAULT_EIGNA_MODEL_ID,
                    })
                  }
                  style={[
                    styles.routingTile,
                    {
                      backgroundColor:
                        modelChoice.kind === "eigna"
                          ? theme.accent
                          : theme.sunk,
                      borderColor:
                        modelChoice.kind === "eigna"
                          ? theme.accent
                          : theme.lineStrong,
                    },
                  ]}
                >
                  <View style={styles.eignaTileHead}>
                    <PluginBrandIcon slug="eigna" name="Eigna" size={16} />
                    <Text
                      style={[
                        styles.routingTitle,
                        {
                          color:
                            modelChoice.kind === "eigna"
                              ? theme.accentInk
                              : theme.ink,
                        },
                      ]}
                    >
                      Eigna
                    </Text>
                  </View>
                  <Text
                    style={[
                      styles.routingSub,
                      {
                        color:
                          modelChoice.kind === "eigna"
                            ? theme.accentInk
                            : theme.muted,
                      },
                    ]}
                  >
                    Your private model
                  </Text>
                </Pressable>
              </View>

              <Text style={[styles.subGroupLabel, { color: theme.muted }]}>
                Eigna Base · Company · Custom
              </Text>
              <View style={styles.chipWrap}>
                {eignaModels.map((m) => {
                  const active =
                    modelChoice.kind === "eigna" && modelChoice.modelId === m.id;
                  const tierLabel =
                    m.tier === "base"
                      ? "Base"
                      : m.tier === "custom"
                        ? "Custom"
                        : "Company";
                  return (
                    <Pressable
                      key={m.id}
                      onPress={() =>
                        setModelChoice({ kind: "eigna", modelId: m.id })
                      }
                      style={[
                        styles.choiceChip,
                        {
                          backgroundColor: active
                            ? theme.accent
                            : theme.surface,
                          borderColor: active ? theme.accent : theme.lineStrong,
                        },
                      ]}
                    >
                      <PluginBrandIcon slug="eigna" name="Eigna" size={15} />
                      <Text
                        style={[
                          styles.choiceChipText,
                          { color: active ? theme.accentInk : theme.ink },
                        ]}
                      >
                        {m.name} · {tierLabel}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>

              <Text style={[styles.subGroupLabel, { color: theme.muted }]}>
                Harnesses
              </Text>
              <View style={styles.chipWrap}>
                {state.harnesses.map((h) => {
                  const active =
                    modelChoice.kind === "harness" &&
                    modelChoice.harnessId === h.id;
                  return (
                    <Pressable
                      key={h.id}
                      onPress={() =>
                        setModelChoice({
                          kind: "harness",
                          harnessId: h.id,
                          label: h.name,
                        })
                      }
                      style={[
                        styles.choiceChip,
                        {
                          backgroundColor: active
                            ? theme.accent
                            : theme.surface,
                          borderColor: active ? theme.accent : theme.lineStrong,
                        },
                      ]}
                    >
                      <View
                        style={[
                          styles.statusDot,
                          {
                            backgroundColor:
                              h.status === "connected"
                                ? theme.okInk
                                : theme.muted,
                          },
                        ]}
                      />
                      <Text
                        style={[
                          styles.choiceChipText,
                          { color: active ? theme.accentInk : theme.ink },
                        ]}
                      >
                        {h.name}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>

              <Text style={[styles.subGroupLabel, { color: theme.muted }]}>
                Host device
              </Text>
              <View style={styles.chipWrap}>
                {state.workspaceDevices.map((dev) => {
                  const active = selectedDeviceId === dev.deviceId;
                  return (
                    <Pressable
                      key={dev.deviceId}
                      onPress={() => setSelectedDeviceId(dev.deviceId)}
                      style={[
                        styles.choiceChip,
                        {
                          backgroundColor: active
                            ? theme.accent
                            : theme.surface,
                          borderColor: active ? theme.accent : theme.lineStrong,
                        },
                      ]}
                    >
                      <View
                        style={[
                          styles.statusDot,
                          {
                            backgroundColor: active
                              ? theme.accentInk
                              : dev.online || dev.isCurrentDevice
                                ? theme.okInk
                                : theme.muted,
                          },
                        ]}
                      />
                      <Text
                        style={[
                          styles.choiceChipText,
                          { color: active ? theme.accentInk : theme.ink },
                        ]}
                      >
                        {effectiveDeviceName(dev)}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>

              <Pressable
                onPress={onOpenHarnesses}
                style={[
                  styles.secondaryPill,
                  {
                    backgroundColor: theme.surface,
                    borderColor: theme.lineStrong,
                    alignSelf: "flex-start",
                  },
                ]}
              >
                <Text style={[styles.secondaryPillText, { color: theme.ink }]}>
                  Harnesses & API keys in Settings
                </Text>
              </Pressable>
            </View>
          ) : null}
        </View>

        <View style={styles.ctaRow}>
          <Pressable
            accessibilityRole="button"
            onPress={handleCreate}
            style={[styles.primaryPill, { backgroundColor: theme.accent }]}
          >
            <Text style={[styles.primaryPillText, { color: theme.accentInk }]}>
              Create Bot
            </Text>
          </Pressable>
        </View>
      </View>
    </ScrollView>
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
    gap: 3,
  },
  title: {
    fontFamily: FONTS.bold,
    fontSize: 22,
  },
  subtitle: {
    fontFamily: FONTS.regular,
    fontSize: 13,
  },
  card: {
    borderRadius: RADII.lg,
    borderWidth: 1,
    padding: 16,
    gap: 12,
  },
  fieldGroup: {
    gap: 6,
  },
  fieldLabel: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  voiceHeaderRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
  },
  previewPill: {
    paddingHorizontal: 11,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
  },
  previewPillText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  loadingRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
  },
  input: {
    height: 40,
    borderRadius: 10,
    borderWidth: 1,
    paddingHorizontal: 12,
    fontFamily: FONTS.regular,
    fontSize: 13.5,
  },
  inputMultiline: {
    minHeight: 62,
    borderRadius: 10,
    borderWidth: 1,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontFamily: FONTS.regular,
    fontSize: 13.5,
    textAlignVertical: "top",
  },
  accordionBox: {
    borderRadius: RADII.md,
    borderWidth: 1,
    overflow: "hidden",
  },
  accordionHeader: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    paddingHorizontal: 12,
    paddingVertical: 11,
  },
  accordionTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  summaryPill: {
    maxWidth: "62%",
    paddingHorizontal: 9,
    paddingVertical: 3.5,
    borderRadius: 999,
    borderWidth: 1,
  },
  summaryPillText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  accordionBody: {
    borderTopWidth: 1,
    padding: 12,
    gap: 11,
  },
  label: {
    fontFamily: FONTS.semibold,
    fontSize: 13.5,
  },
  modelHeader: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    marginTop: 2,
  },
  switchHint: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  subGroupLabel: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  routingRow: {
    flexDirection: "row",
    gap: 10,
  },
  routingTile: {
    flex: 1,
    paddingHorizontal: 12,
    paddingVertical: 11,
    borderRadius: RADII.md,
    borderWidth: 1,
    gap: 3,
  },
  eignaTileHead: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
  },
  routingTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13.5,
  },
  routingSub: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  chipWrap: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 7,
  },
  choiceChip: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    paddingHorizontal: 11,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
  },
  statusDot: {
    width: 6,
    height: 6,
    borderRadius: 3,
  },
  choiceChipText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  ctaRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    alignItems: "center",
    gap: 8,
    marginTop: 2,
  },
  primaryPill: {
    paddingHorizontal: 18,
    paddingVertical: 10,
    borderRadius: 999,
  },
  primaryPillText: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  secondaryPill: {
    paddingHorizontal: 13,
    paddingVertical: 8,
    borderRadius: 999,
    borderWidth: 1,
  },
  secondaryPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  recBanner: {
    borderRadius: RADII.md,
    borderWidth: 1,
    padding: 11,
    gap: 7,
  },
  recBadgesRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 6,
  },
  recBadge: {
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderRadius: 999,
  },
  recBadgeWithIcon: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
  },
  recBadgeText: {
    fontFamily: FONTS.semibold,
    fontSize: 11,
  },
  recReason: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 17,
  },
  recActionsRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 7,
  },
  recPrimaryBtn: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
  },
  recPrimaryBtnText: {
    fontFamily: FONTS.semibold,
    fontSize: 11.5,
  },
  recSecondaryBtn: {
    paddingHorizontal: 11,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  recSecondaryBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
});
