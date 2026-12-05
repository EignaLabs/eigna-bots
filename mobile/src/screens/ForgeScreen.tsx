import React, { useState } from "react";
import {
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import { Avatar } from "../components/Avatar";
import { HarnessBrandIcon } from "../components/HarnessBrandIcon";
import { AVATAR_CATALOG, AvatarId, avatarMetaFor } from "../data/avatars";
import { AppState, CoWorkerModelChoice } from "../lib/appState";
import { effectiveDeviceName } from "../lib/devices";
import {
  BotModality,
  buildForgeRecommendation,
  effectiveSpawnDecision,
  spawnDecisionBadgeLabel,
  toggleSpawnProposalOverride,
} from "../lib/botSpawner";
import { DEFAULT_EIGNA_MODEL_ID } from "../lib/gatewayApi";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface ForgeScreenProps {
  state: AppState;
  onCreateCoworker: (input: {
    name: string;
    role: string;
    instructions: string;
    outfitId: AvatarId;
    modelChoice: CoWorkerModelChoice;
    hostDeviceId?: string | null;
    specialistRequest?: {
      suggestedKind: string;
      suggestedName: string;
      modality: BotModality;
    } | null;
  }) => void;
  onToggleEignaOnly: () => void;
  onOpenHarnesses: () => void;
}

/**
 * New Bot (Forge) matching desktop forge.png:
 * Roman's 10 3D graphite looks (Figure..Twin), Name/Role/Instructions,
 * Model selector (Auto, Eigna Base / Company / Custom, Harnesses).
 */
export const ForgeScreen: React.FC<ForgeScreenProps> = ({
  state,
  onCreateCoworker,
  onToggleEignaOnly,
  onOpenHarnesses,
}) => {
  const { theme } = useTheme();
  const [selectedOutfit, setSelectedOutfit] = useState<AvatarId>("b01");
  const [name, setName] = useState("");
  const [role, setRole] = useState("");
  const [instructions, setInstructions] = useState("");
  const [modelChoice, setModelChoice] = useState<CoWorkerModelChoice>({
    kind: "auto",
  });
  const [selectedDeviceId, setSelectedDeviceId] = useState<string>(
    state.currentDevice.deviceId
  );
  const [overrideSteps, setOverrideSteps] = useState<number>(0);
  const [specialistRequest, setSpecialistRequest] = useState<{
    suggestedKind: string;
    suggestedName: string;
    modality: BotModality;
  } | null>(null);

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

  const handleCreate = () => {
    onCreateCoworker({
      name: name.trim() || activeLook.name,
      role: role.trim() || activeLook.role,
      instructions: instructions.trim(),
      outfitId: selectedOutfit,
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
          Pick a look, a role, and a model.
        </Text>
      </View>

      {/* Look picker card (Roman's 10 3D graphite avatars) */}
      <View
        style={[
          styles.card,
          { backgroundColor: theme.surface, borderColor: theme.line },
        ]}
      >
        <View style={styles.lookPreviewRow}>
          <View style={styles.previewCol}>
            <Avatar outfitId={selectedOutfit} size={68} rounded="card" />
            <Text style={[styles.previewLabel, { color: theme.soft }]}>
              {activeLook.name}
            </Text>
          </View>
          <View style={styles.lookPickerCol}>
            <Text style={[styles.label, { color: theme.ink }]}>Look</Text>
            <View style={styles.lookPillsWrap}>
              {AVATAR_CATALOG.map((item) => {
                const active = item.id === selectedOutfit;
                return (
                  <Pressable
                    key={item.id}
                    onPress={() => setSelectedOutfit(item.id)}
                    style={[
                      styles.lookPill,
                      {
                        backgroundColor: active ? theme.accent : theme.surface,
                        borderColor: active ? theme.accent : theme.line,
                      },
                    ]}
                  >
                    <Avatar outfitId={item.id} size={22} />
                    <Text
                      style={[
                        styles.lookPillText,
                        { color: active ? theme.accentInk : theme.ink },
                      ]}
                    >
                      {item.name}
                    </Text>
                  </Pressable>
                );
              })}
            </View>
          </View>
        </View>
      </View>

      {/* Identity + Model card */}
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
                backgroundColor: theme.surface,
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
                backgroundColor: theme.surface,
                borderColor: theme.lineStrong,
                color: theme.ink,
              },
            ]}
          />
        </View>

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
                backgroundColor: theme.surface,
                borderColor: theme.lineStrong,
                color: theme.ink,
              },
            ]}
          />
        </View>

        {/* Live Harness / Model Reuse / Own-Weight Specialist Recommendation */}
        {liveDecision ? (
          <View
            style={[
              styles.recBanner,
              {
                backgroundColor: theme.surface2,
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
              <View
                style={[styles.recBadge, { backgroundColor: theme.sunk }]}
              >
                <Text style={[styles.recBadgeText, { color: theme.soft }]}>
                  {liveDecision.action === "use_harness_model"
                    ? liveDecision.autoConnectId
                      ? "Auto-connects local CLI"
                      : "External harness · Ready now"
                    : liveDecision.action === "reuse_existing_model"
                      ? "$0 extra training"
                      : "Own weights · Dedicated specialist"}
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
                  } else if (liveDecision.action === "use_harness_model") {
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
                      modelId: state.selectedModelId || DEFAULT_EIGNA_MODEL_ID,
                    });
                  }
                }}
                style={[styles.recPrimaryBtn, { backgroundColor: theme.accent }]}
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
                    baseForgeRec?.recommended.action === "use_harness_model"
                      ? 3
                      : 2;
                  setOverrideSteps((prev) => (prev + 1) % cycle);
                  setSpecialistRequest(null);
                }}
                style={[
                  styles.recSecondaryBtn,
                  {
                    backgroundColor: theme.surface,
                    borderColor: theme.lineStrong,
                  },
                ]}
              >
                <Text
                  style={[styles.recSecondaryBtnText, { color: theme.ink }]}
                >
                  Switch choice
                </Text>
              </Pressable>
            </View>
          </View>
        ) : null}

        {/* Model selector */}
        <View style={styles.modelHeader}>
          <Text style={[styles.label, { color: theme.ink }]}>Model</Text>
          <Text style={[styles.switchHint, { color: theme.muted }]}>
            Switch anytime
          </Text>
        </View>

        {state.eignaOnlyMode ? (
          <View
            style={[
              styles.eignaOnlyBanner,
              { backgroundColor: theme.warnBg, borderColor: theme.warnInk },
            ]}
          >
            <Text style={[styles.eignaOnlyText, { color: theme.warnInk }]}>
              Private mode is on. External harnesses are blocked.
            </Text>
            <Pressable
              onPress={onToggleEignaOnly}
              style={[styles.bannerBtn, { backgroundColor: theme.accent }]}
            >
              <Text style={[styles.bannerBtnText, { color: theme.accentInk }]}>
                Allow external
              </Text>
            </Pressable>
          </View>
        ) : null}

        <Text style={[styles.subGroupLabel, { color: theme.muted }]}>
          Routing
        </Text>
        <View style={styles.routingRow}>
          <Pressable
            onPress={() => setModelChoice({ kind: "auto" })}
            style={[
              styles.routingTile,
              {
                backgroundColor:
                  modelChoice.kind === "auto" ? theme.accent : theme.sunk,
                borderColor:
                  modelChoice.kind === "auto" ? theme.accent : theme.lineStrong,
              },
            ]}
          >
            <Text
              style={[
                styles.routingTitle,
                {
                  color:
                    modelChoice.kind === "auto" ? theme.accentInk : theme.ink,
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
                    modelChoice.kind === "auto" ? theme.accentInk : theme.muted,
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
                  modelChoice.kind === "eigna" ? theme.accent : theme.sunk,
                borderColor:
                  modelChoice.kind === "eigna" ? theme.accent : theme.lineStrong,
              },
            ]}
          >
            <Text
              style={[
                styles.routingTitle,
                {
                  color:
                    modelChoice.kind === "eigna" ? theme.accentInk : theme.ink,
                },
              ]}
            >
              Eigna
            </Text>
            <Text
              style={[
                styles.routingSub,
                {
                  color:
                    modelChoice.kind === "eigna" ? theme.accentInk : theme.muted,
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
                    backgroundColor: active ? theme.accent : theme.surface,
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
              modelChoice.kind === "harness" && modelChoice.harnessId === h.id;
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
                    backgroundColor: active ? theme.accent : theme.surface,
                    borderColor: active ? theme.accent : theme.lineStrong,
                  },
                ]}
              >
                <View
                  style={[
                    styles.statusDot,
                    {
                      backgroundColor:
                        h.status === "connected" ? theme.okInk : theme.muted,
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
                    backgroundColor: active ? theme.accent : theme.surface,
                    borderColor: active ? theme.accent : theme.lineStrong,
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 6,
                  },
                ]}
              >
                <View
                  style={{
                    width: 6,
                    height: 6,
                    borderRadius: 999,
                    backgroundColor: active
                      ? theme.accentInk
                      : dev.online || dev.isCurrentDevice
                        ? theme.okInk
                        : theme.muted,
                  }}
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
          <Pressable
            onPress={onOpenHarnesses}
            style={[
              styles.secondaryPill,
              { backgroundColor: theme.sunk, borderColor: theme.lineStrong },
            ]}
          >
            <Text style={[styles.secondaryPillText, { color: theme.ink }]}>
              Harnesses in Settings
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
  lookPreviewRow: {
    flexDirection: "row",
    alignItems: "flex-start",
    gap: 14,
  },
  previewCol: {
    alignItems: "center",
    gap: 6,
  },
  previewLabel: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  lookPickerCol: {
    flex: 1,
    minWidth: 0,
    gap: 8,
  },
  label: {
    fontFamily: FONTS.semibold,
    fontSize: 14,
  },
  lookPillsWrap: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 6,
  },
  lookPill: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    paddingHorizontal: 9,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
  },
  lookPillText: {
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
  inputMultiline: {
    minHeight: 54,
    borderRadius: 10,
    borderWidth: 1,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontFamily: FONTS.regular,
    fontSize: 13.5,
    textAlignVertical: "top",
  },
  modelHeader: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    marginTop: 4,
  },
  switchHint: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  eignaOnlyBanner: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 12,
    paddingVertical: 9,
    borderRadius: RADII.md,
    borderWidth: 1,
    gap: 10,
  },
  eignaOnlyText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  bannerBtn: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
  },
  bannerBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  subGroupLabel: {
    fontFamily: FONTS.medium,
    fontSize: 12,
    marginTop: 2,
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
    gap: 2,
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
    marginTop: 6,
  },
  primaryPill: {
    paddingHorizontal: 18,
    paddingVertical: 10,
    borderRadius: 999,
  },
  primaryPillText: {
    fontFamily: FONTS.medium,
    fontSize: 13.5,
  },
  secondaryPill: {
    paddingHorizontal: 14,
    paddingVertical: 9,
    borderRadius: 999,
    borderWidth: 1,
  },
  secondaryPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  recBanner: {
    padding: 12,
    borderRadius: RADII.md,
    borderWidth: 1,
    gap: 8,
  },
  recBadgesRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 6,
  },
  recBadge: {
    paddingHorizontal: 9,
    paddingVertical: 3,
    borderRadius: 999,
  },
  recBadgeWithIcon: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
  },
  recBadgeText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  recReason: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 17,
  },
  recActionsRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    alignItems: "center",
    gap: 8,
  },
  recPrimaryBtn: {
    paddingHorizontal: 13,
    paddingVertical: 6,
    borderRadius: 999,
  },
  recPrimaryBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  recSecondaryBtn: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  recSecondaryBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
});
