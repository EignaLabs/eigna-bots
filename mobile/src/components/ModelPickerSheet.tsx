import React from "react";
import { Modal, Pressable, ScrollView, StyleSheet, Text, View } from "react-native";
import { HarnessBrandIcon } from "./HarnessBrandIcon";
import { PluginBrandIcon } from "./PluginBrandIcon";
import {
  AppState,
  CoWorkerModelChoice,
  effectiveBindingForConversation,
  reasoningEffortForCoworker,
} from "../lib/appState";
import {
  DEFAULT_EIGNA_MODEL_ID,
  REASONING_EFFORT_OPTIONS,
  ReasoningEffort,
} from "../lib/gatewayApi";
import { fallbackModelsForLocalHarness } from "../lib/providerCatalog";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface ModelPickerSheetProps {
  visible: boolean;
  state: AppState;
  coworkerId: string;
  conversationId?: string;
  onClose: () => void;
  onSelectChoice: (choice: CoWorkerModelChoice) => void;
  onSelectReasoningEffort: (effort: ReasoningEffort) => void;
  onOpenHarnesses: () => void;
}

export const ModelPickerSheet: React.FC<ModelPickerSheetProps> = ({
  visible,
  state,
  coworkerId,
  conversationId,
  onClose,
  onSelectChoice,
  onSelectReasoningEffort,
  onOpenHarnesses,
}) => {
  const { theme } = useTheme();
  const cw = state.coworkers.find((c) => c.id === coworkerId);
  const current = conversationId
    ? effectiveBindingForConversation(state, conversationId).choice
    : (cw?.modelChoice ?? {
        kind: "eigna" as const,
        modelId: DEFAULT_EIGNA_MODEL_ID,
      });
  const currentEffort = reasoningEffortForCoworker(state, coworkerId);

  const hasBaseInModels = state.models.some((m) => m.id === DEFAULT_EIGNA_MODEL_ID);
  const eignaModels = hasBaseInModels
    ? state.models
    : [
        {
          id: DEFAULT_EIGNA_MODEL_ID,
          name: "Eigna Base",
          tier: "base" as const,
          status: "ready" as const,
        },
        ...state.models,
      ];

  const externalHarnesses = state.harnesses.filter(
    (h) => h.kind !== "eigna" && h.status !== "available"
  );

  return (
    <Modal
      visible={visible}
      transparent
      animationType="fade"
      onRequestClose={onClose}
    >
      <View style={[styles.backdrop, { backgroundColor: theme.backdrop }]}>
        <Pressable style={StyleSheet.absoluteFill} onPress={onClose} />
        <View
          style={[
            styles.sheet,
            { backgroundColor: theme.raised, borderColor: theme.lineStrong },
          ]}
        >
          <View style={styles.sheetHeader}>
            <Text style={[styles.sheetTitle, { color: theme.ink }]}>
              Model & effort
            </Text>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Close model picker"
              onPress={onClose}
            >
              <Text style={[styles.closeText, { color: theme.muted }]}>×</Text>
            </Pressable>
          </View>

          <ScrollView style={styles.list} contentContainerStyle={styles.listInner}>
            <Text style={[styles.sectionLabel, { color: theme.soft }]}>
              Models
            </Text>

            {/* Eigna Base + synced Company / Custom models */}
            {eignaModels.map((m) => {
              const active =
                (current.kind === "eigna" && current.modelId === m.id) ||
                (current.kind === "auto" &&
                  (state.selectedModelId || DEFAULT_EIGNA_MODEL_ID) === m.id);
              const tierLabel =
                m.tier === "base"
                  ? "Base"
                  : m.tier === "custom"
                    ? "Custom"
                    : "Company";
              return (
                <Pressable
                  key={m.id}
                  accessibilityRole="button"
                  onPress={() => {
                    onSelectChoice({ kind: "eigna", modelId: m.id });
                    onClose();
                  }}
                  style={[
                    styles.row,
                    {
                      backgroundColor: active ? theme.okBg : theme.surface,
                      borderColor: active ? theme.okInk : theme.line,
                    },
                  ]}
                >
                  <PluginBrandIcon slug="eigna" name="Eigna" size={20} />
                  <View style={styles.rowText}>
                    <Text
                      numberOfLines={1}
                      style={[styles.rowTitle, { color: theme.ink }]}
                    >
                      {m.name}
                    </Text>
                  </View>
                  <View style={styles.rowRight}>
                    {m.status !== "ready" ? (
                      <View
                        style={[
                          styles.badge,
                          { backgroundColor: theme.warnBg },
                        ]}
                      >
                        <Text
                          style={[styles.badgeText, { color: theme.warnInk }]}
                        >
                          {m.status}
                        </Text>
                      </View>
                    ) : null}
                    <View
                      style={[styles.badge, { backgroundColor: theme.sunk }]}
                    >
                      <Text style={[styles.badgeText, { color: theme.soft }]}>
                        {tierLabel}
                      </Text>
                    </View>
                    {active ? (
                      <Text style={[styles.checkMark, { color: theme.okInk }]}>
                        ✓
                      </Text>
                    ) : null}
                  </View>
                </Pressable>
              );
            })}

            {/* Configured providers grouped with their brand logo and discovered models */}
            {externalHarnesses.length > 0 ? (
              <View style={[styles.subsection, { borderTopColor: theme.line }]}>
                <Text style={[styles.sectionLabel, { color: theme.soft }]}>
                  Harnesses
                </Text>
                {externalHarnesses.map((h) => {
                  const discovered = h.discoveredModels ?? [];
                  const models =
                    discovered.length > 0
                      ? discovered
                      : fallbackModelsForLocalHarness(h.id, h.name);
                  if (models.length === 0) {
                    const active =
                      (current.kind === "harness" && current.harnessId === h.id) ||
                      (current.kind === "markets_mcp" && h.kind === "mcp");
                    return (
                      <Pressable
                        key={h.id}
                        accessibilityRole="button"
                        onPress={() => {
                          if (h.kind === "mcp") {
                            onSelectChoice({ kind: "markets_mcp" });
                          } else {
                            onSelectChoice({
                              kind: "harness",
                              harnessId: h.id,
                              label: h.name,
                            });
                          }
                          onClose();
                        }}
                        style={[
                          styles.row,
                          {
                            backgroundColor: active ? theme.okBg : theme.surface,
                            borderColor: active ? theme.okInk : theme.line,
                          },
                        ]}
                      >
                        <HarnessBrandIcon kind={h.kind} size={26} />
                        <View style={styles.rowText}>
                          <Text
                            numberOfLines={1}
                            style={[styles.rowTitle, { color: theme.ink }]}
                          >
                            {h.name}
                          </Text>
                          <Text
                            numberOfLines={1}
                            style={[styles.rowSub, { color: theme.muted }]}
                          >
                            {h.detail}
                          </Text>
                        </View>
                        {active ? (
                          <Text style={[styles.checkMark, { color: theme.okInk }]}>
                            ✓
                          </Text>
                        ) : null}
                      </Pressable>
                    );
                  }

                  return (
                    <View key={h.id} style={styles.providerGroup}>
                      <View style={styles.providerHeader}>
                        <HarnessBrandIcon kind={h.kind} size={20} />
                        <Text
                          numberOfLines={1}
                          style={[styles.providerHeaderTitle, { color: theme.soft }]}
                        >
                          {h.name}
                        </Text>
                        <Text style={[styles.providerCount, { color: theme.muted }]}>
                          {models.length}
                        </Text>
                      </View>
                      {models.map((modelId) => {
                        const active =
                          current.kind === "harness" &&
                          current.harnessId === h.id &&
                          (current.modelId === modelId ||
                            (!current.modelId && h.selectedModel === modelId));
                        return (
                          <Pressable
                            key={`${h.id}:${modelId}`}
                            accessibilityRole="button"
                            onPress={() => {
                              onSelectChoice({
                                kind: "harness",
                                harnessId: h.id,
                                label: h.name,
                                modelId,
                              });
                              onClose();
                            }}
                            style={[
                              styles.row,
                              {
                                backgroundColor: active ? theme.okBg : theme.surface,
                                borderColor: active ? theme.okInk : theme.line,
                              },
                            ]}
                          >
                            <HarnessBrandIcon kind={h.kind} size={22} />
                            <View style={styles.rowText}>
                              <Text
                                numberOfLines={1}
                                style={[styles.rowTitle, { color: theme.ink }]}
                              >
                                {modelId}
                              </Text>
                            </View>
                            {active ? (
                              <Text style={[styles.checkMark, { color: theme.okInk }]}>
                                ✓
                              </Text>
                            ) : null}
                          </Pressable>
                        );
                      })}
                    </View>
                  );
                })}
              </View>
            ) : null}

            {/* Reasoning effort row: Off | Low | Medium | High */}
            <View style={[styles.effortSection, { borderTopColor: theme.line }]}>
              <Text style={[styles.sectionLabel, { color: theme.soft }]}>
                Reasoning effort
              </Text>
              <View style={styles.effortRow}>
                {REASONING_EFFORT_OPTIONS.map((opt) => {
                  const active = currentEffort === opt.value;
                  return (
                    <Pressable
                      key={opt.value}
                      accessibilityRole="button"
                      onPress={() => onSelectReasoningEffort(opt.value)}
                      style={[
                        styles.effortPill,
                        {
                          backgroundColor: active ? theme.accent : theme.sunk,
                          borderColor: active ? theme.accent : theme.line,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.effortPillText,
                          { color: active ? theme.accentInk : theme.soft },
                        ]}
                      >
                        {opt.label}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>
            </View>

            {/* Harnesses link */}
            <Pressable
              accessibilityRole="button"
              onPress={() => {
                onClose();
                onOpenHarnesses();
              }}
              style={[styles.manageBtn, { borderTopColor: theme.line }]}
            >
              <Text style={[styles.manageBtnText, { color: theme.soft }]}>
                + Manage harnesses
              </Text>
            </Pressable>
          </ScrollView>
        </View>
      </View>
    </Modal>
  );
};

const styles = StyleSheet.create({
  backdrop: {
    flex: 1,
    justifyContent: "flex-end",
    padding: 12,
  },
  sheet: {
    borderRadius: 20,
    borderWidth: 1,
    padding: 14,
    maxHeight: "78%",
  },
  sheetHeader: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 4,
    marginBottom: 8,
  },
  sheetTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 15,
  },
  closeText: {
    fontSize: 20,
    paddingHorizontal: 6,
  },
  list: {
    flexGrow: 0,
  },
  listInner: {
    gap: 6,
  },
  sectionLabel: {
    fontFamily: FONTS.semibold,
    fontSize: 11.5,
    paddingHorizontal: 4,
    marginBottom: 2,
  },
  subsection: {
    marginTop: 6,
    paddingTop: 10,
    borderTopWidth: 1,
    gap: 6,
  },
  providerGroup: {
    gap: 6,
    marginTop: 4,
  },
  providerHeader: {
    flexDirection: "row",
    alignItems: "center",
    gap: 7,
    paddingHorizontal: 4,
    paddingTop: 2,
  },
  providerHeaderTitle: {
    flex: 1,
    fontFamily: FONTS.semibold,
    fontSize: 11.5,
  },
  providerCount: {
    fontFamily: FONTS.regular,
    fontSize: 11,
  },
  row: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 11,
    paddingVertical: 10,
    borderRadius: RADII.md,
    borderWidth: 1,
    gap: 10,
  },
  rowText: {
    flex: 1,
    minWidth: 0,
  },
  rowTitle: {
    fontFamily: FONTS.medium,
    fontSize: 13.5,
  },
  rowSub: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
    marginTop: 1,
  },
  rowRight: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    flexShrink: 0,
  },
  badge: {
    paddingHorizontal: 7,
    paddingVertical: 2,
    borderRadius: 999,
  },
  badgeText: {
    fontFamily: FONTS.medium,
    fontSize: 10.5,
  },
  checkMark: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  effortSection: {
    marginTop: 6,
    paddingTop: 12,
    borderTopWidth: 1,
    gap: 8,
  },
  effortRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
  },
  effortPill: {
    flex: 1,
    paddingVertical: 8,
    borderRadius: 999,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  effortPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  manageBtn: {
    marginTop: 6,
    paddingTop: 12,
    paddingBottom: 4,
    paddingHorizontal: 4,
    borderTopWidth: 1,
  },
  manageBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
});
