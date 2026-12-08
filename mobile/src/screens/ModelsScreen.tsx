import React from "react";
import { Pressable, ScrollView, StyleSheet, Text, View } from "react-native";
import { PluginBrandIcon } from "../components/PluginBrandIcon";
import { AppState, botsUsingModel } from "../lib/appState";
import { EignaModelTier, ModelItem } from "../lib/gatewayApi";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

const TIER_SECTIONS: ReadonlyArray<{
  tier: EignaModelTier;
  title: string;
  subtitle: string;
}> = [
  { tier: "base", title: "Base", subtitle: "Always ready shared Eigna model" },
  {
    tier: "company",
    title: "Company",
    subtitle: "Models trained for your company workspace",
  },
  {
    tier: "custom",
    title: "Custom",
    subtitle: "Custom domain packs for your team",
  },
];

interface ModelsScreenProps {
  state: AppState;
  onCreateBotWithModel: (modelId: string) => void;
  onOpenBot?: (botId: string) => void;
  onSyncModels: () => void;
  onSwitchOrg: (orgSlug: string) => void;
}

export const ModelsScreen: React.FC<ModelsScreenProps> = ({
  state,
  onCreateBotWithModel,
  onOpenBot,
  onSyncModels,
  onSwitchOrg,
}) => {
  const { theme } = useTheme();
  const orgName = state.account?.orgName ?? "Workspace";
  const memberships = state.account?.memberships ?? [];

  const statusMeta = (status: ModelItem["status"]) => {
    switch (status) {
      case "ready":
        return { label: "Ready", bg: theme.okBg, ink: theme.okInk };
      case "warming":
        return { label: "Warming", bg: theme.warnBg, ink: theme.warnInk };
      case "learning":
        return { label: "Learning", bg: theme.warnBg, ink: theme.warnInk };
      default:
        return { label: "Asleep", bg: theme.sunk, ink: theme.muted };
    }
  };

  return (
    <ScrollView
      style={[styles.screen, { backgroundColor: theme.canvas }]}
      contentContainerStyle={styles.content}
      showsVerticalScrollIndicator={false}
    >
      <View style={styles.headerRow}>
        <View style={styles.headerCopy}>
          <Text style={[styles.title, { color: theme.ink }]}>Models</Text>
          <Text style={[styles.subtitle, { color: theme.soft }]}>
            {orgName} · Base, company, and custom models.
          </Text>
        </View>
        <Pressable
          onPress={onSyncModels}
          style={[styles.syncPill, { backgroundColor: theme.accent }]}
        >
          <Text style={[styles.syncPillText, { color: theme.accentInk }]}>
            Sync
          </Text>
        </Pressable>
      </View>

      {/* Multi-company workspace switcher */}
      {memberships.length > 1 ? (
        <View
          style={[
            styles.companyCard,
            { backgroundColor: theme.surface, borderColor: theme.line },
          ]}
        >
          <Text style={[styles.companyLabel, { color: theme.muted }]}>
            Company:
          </Text>
          <View style={styles.orgChips}>
            {memberships.map((m) => {
              const active = m.orgId === state.account?.orgId;
              return (
                <Pressable
                  key={m.orgId}
                  onPress={() => onSwitchOrg(m.orgSlug)}
                  style={[
                    styles.orgPill,
                    {
                      backgroundColor: active ? theme.accent : theme.sunk,
                      borderColor: active ? theme.accent : theme.lineStrong,
                    },
                  ]}
                >
                  <Text
                    style={[
                      styles.orgPillText,
                      { color: active ? theme.accentInk : theme.ink },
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

      {/* Grouped Base / Company / Custom model cards */}
      {state.models.length === 0 ? (
        <View
          style={[
            styles.emptyCard,
            { backgroundColor: theme.surface, borderColor: theme.line },
          ]}
        >
          <Text style={[styles.emptyTitle, { color: theme.ink }]}>
            No models synced yet
          </Text>
          <Text style={[styles.emptyCopy, { color: theme.soft }]}>
            Tap Sync to load Eigna Base and your company models from api.eigna.ai.
          </Text>
        </View>
      ) : (
        TIER_SECTIONS.map((sec) => {
          const items = state.models.filter((m) => m.tier === sec.tier);
          if (items.length === 0) return null;
          return (
            <View key={sec.tier} style={styles.tierSection}>
              <View style={styles.tierHeader}>
                <View style={styles.tierHeaderLeft}>
                  <Text style={[styles.tierTitle, { color: theme.ink }]}>
                    {sec.title}
                  </Text>
                  <Text style={[styles.tierSub, { color: theme.muted }]}>
                    {sec.subtitle}
                  </Text>
                </View>
                <Text style={[styles.tierCount, { color: theme.muted }]}>
                  {items.length}
                </Text>
              </View>

              <View style={styles.modelList}>
                {items.map((model) => {
                  const selected = state.selectedModelId === model.id;
                  const boundBots = botsUsingModel(state, model.id);
                  const primaryBoundBot = boundBots[0] ?? null;
                  const st = statusMeta(model.status);
                  const pct =
                    model.autoLearningTarget > 0
                      ? Math.min(
                          100,
                          Math.round(
                            (model.autoLearningUnits / model.autoLearningTarget) *
                              100
                          )
                        )
                      : 0;

                  return (
                    <View
                      key={model.id}
                      style={[
                        styles.modelCard,
                        {
                          backgroundColor: theme.surface,
                          borderColor: selected ? theme.accent : theme.line,
                        },
                      ]}
                    >
                      <View style={styles.modelTop}>
                        <PluginBrandIcon slug="eigna" name="Eigna" size={32} />
                        <View style={styles.modelCopy}>
                          <View style={styles.modelTitleRow}>
                            <Text
                              style={[styles.modelName, { color: theme.ink }]}
                            >
                              {model.name}
                            </Text>
                            <View
                              style={[
                                styles.kindTag,
                                { backgroundColor: theme.sunk },
                              ]}
                            >
                              <Text
                                style={[
                                  styles.kindTagText,
                                  { color: theme.soft },
                                ]}
                              >
                                {model.kind}
                              </Text>
                            </View>
                            <Text
                              style={[
                                styles.versionText,
                                { color: theme.muted },
                              ]}
                            >
                              {model.version}
                            </Text>
                          </View>
                          {model.protocolUri ? (
                            <Text
                              numberOfLines={1}
                              style={[styles.uriText, { color: theme.muted }]}
                            >
                              {model.protocolUri}
                            </Text>
                          ) : null}
                        </View>
                      </View>

                      <View style={styles.modelActions}>
                        <View
                          style={[
                            styles.readinessPill,
                            { backgroundColor: st.bg },
                          ]}
                        >
                          <Text
                            style={[styles.readinessText, { color: st.ink }]}
                          >
                            {st.label}
                          </Text>
                        </View>

                        <View style={styles.modelCtaGroup}>
                          {primaryBoundBot && onOpenBot ? (
                            <Pressable
                              accessibilityRole="button"
                              onPress={() => onOpenBot(primaryBoundBot.id)}
                              style={[
                                styles.openBotBtn,
                                {
                                  backgroundColor: theme.surface2,
                                  borderColor: theme.lineStrong,
                                },
                              ]}
                            >
                              <Text
                                style={[
                                  styles.useBtnText,
                                  { color: theme.ink },
                                ]}
                              >
                                {boundBots.length > 1
                                  ? `Open Bot (${boundBots.length})`
                                  : "Open Bot"}
                              </Text>
                            </Pressable>
                          ) : null}
                          <Pressable
                            accessibilityRole="button"
                            onPress={() => onCreateBotWithModel(model.id)}
                            style={[
                              styles.useBtn,
                              { backgroundColor: theme.accent },
                            ]}
                          >
                            <Text
                              style={[
                                styles.useBtnText,
                                { color: theme.accentInk },
                              ]}
                            >
                              Create Bot
                            </Text>
                          </Pressable>
                        </View>
                      </View>

                      {model.autoLearningUnits > 0 ? (
                        <View style={styles.progressWrap}>
                          <View style={styles.progressMeta}>
                            <Text
                              style={[
                                styles.progressLabel,
                                { color: theme.soft },
                              ]}
                            >
                              Auto-learning
                            </Text>
                            <Text
                              style={[
                                styles.progressLabel,
                                { color: theme.soft },
                              ]}
                            >
                              {model.autoLearningUnits} /{" "}
                              {model.autoLearningTarget} ({pct}%)
                            </Text>
                          </View>
                          <View
                            style={[
                              styles.progressTrack,
                              { backgroundColor: theme.sunk },
                            ]}
                          >
                            <View
                              style={[
                                styles.progressFill,
                                {
                                  backgroundColor: theme.accent,
                                  width: `${pct}%`,
                                },
                              ]}
                            />
                          </View>
                        </View>
                      ) : null}
                    </View>
                  );
                })}
              </View>
            </View>
          );
        })
      )}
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
    gap: 16,
    maxWidth: 640,
    width: "100%",
    alignSelf: "center",
  },
  headerRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 12,
  },
  headerCopy: {
    flex: 1,
    minWidth: 0,
    gap: 2,
  },
  title: {
    fontFamily: FONTS.bold,
    fontSize: 22,
  },
  subtitle: {
    fontFamily: FONTS.regular,
    fontSize: 13,
  },
  syncPill: {
    paddingHorizontal: 15,
    paddingVertical: 8,
    borderRadius: 999,
  },
  syncPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  companyCard: {
    flexDirection: "row",
    alignItems: "center",
    flexWrap: "wrap",
    gap: 8,
    padding: 12,
    borderRadius: RADII.lg,
    borderWidth: 1,
  },
  companyLabel: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  orgChips: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 7,
  },
  orgPill: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  orgPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  emptyCard: {
    padding: 18,
    borderRadius: RADII.lg,
    borderWidth: 1,
    gap: 6,
  },
  emptyTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 14.5,
  },
  emptyCopy: {
    fontFamily: FONTS.regular,
    fontSize: 13,
    lineHeight: 19,
  },
  tierSection: {
    gap: 8,
  },
  tierHeader: {
    flexDirection: "row",
    alignItems: "baseline",
    justifyContent: "space-between",
    gap: 10,
  },
  tierHeaderLeft: {
    flexDirection: "row",
    alignItems: "baseline",
    flexWrap: "wrap",
    gap: 7,
    flex: 1,
  },
  tierTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13.5,
  },
  tierSub: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  tierCount: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  modelList: {
    gap: 8,
  },
  modelCard: {
    borderRadius: RADII.lg,
    borderWidth: 1,
    padding: 14,
    gap: 10,
  },
  modelTop: {
    flexDirection: "row",
    alignItems: "center",
    gap: 11,
  },
  modelCopy: {
    flex: 1,
    minWidth: 0,
    gap: 3,
  },
  modelTitleRow: {
    flexDirection: "row",
    alignItems: "center",
    flexWrap: "wrap",
    gap: 7,
  },
  modelName: {
    fontFamily: FONTS.semibold,
    fontSize: 14.5,
  },
  kindTag: {
    paddingHorizontal: 7,
    paddingVertical: 2,
    borderRadius: 6,
  },
  kindTagText: {
    fontFamily: FONTS.regular,
    fontSize: 11,
  },
  versionText: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  uriText: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  modelActions: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    flexWrap: "wrap",
    gap: 8,
  },
  modelCtaGroup: {
    flexDirection: "row",
    alignItems: "center",
    gap: 7,
  },
  openBotBtn: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  readinessPill: {
    paddingHorizontal: 10,
    paddingVertical: 3.5,
    borderRadius: 999,
  },
  readinessText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  useBtn: {
    paddingHorizontal: 14,
    paddingVertical: 6,
    borderRadius: 999,
  },
  useBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  progressWrap: {
    gap: 5,
  },
  progressMeta: {
    flexDirection: "row",
    justifyContent: "space-between",
  },
  progressLabel: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  progressTrack: {
    height: 6,
    borderRadius: 999,
    overflow: "hidden",
  },
  progressFill: {
    height: "100%",
    borderRadius: 999,
  },
});
