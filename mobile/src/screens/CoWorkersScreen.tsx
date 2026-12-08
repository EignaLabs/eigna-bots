import React, { useState } from "react";
import { Pressable, ScrollView, StyleSheet, Text, View } from "react-native";
import { Avatar } from "../components/Avatar";
import { HarnessAvatarBadge } from "../components/HarnessBrandIcon";
import {
  AppState,
  botPlacementDisplayLabel,
  displayVoiceLabelForBot,
  effectiveModelLabelForCoworker,
  isImmutableOrchestratorBot,
  resolvedHarnessKindForCoworker,
  SandboxRuntimeMode,
} from "../lib/appState";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface CoWorkersScreenProps {
  state: AppState;
  onOpenCoworker: (coworkerId: string) => void;
  onOpenForge: () => void;
  onSetRuntimeMode: (coworkerId: string, mode: SandboxRuntimeMode) => void;
  onOpenCloudSubscribe: () => void;
  onOpenDevices: () => void;
  onDismissCloudNotice: () => void;
  onWakeCloudVm?: (coworkerId: string) => void;
  onPauseCloudVm?: (coworkerId: string) => void;
  onOpenCloudVm?: (coworkerId: string) => void;
  onDeleteCoworker?: (coworkerId: string) => void;
  onSyncNow?: () => void;
  busyCloudBotIds?: Record<string, "waking" | "pausing">;
}

export const CoWorkersScreen: React.FC<CoWorkersScreenProps> = ({
  state,
  onOpenCoworker,
  onOpenForge,
  onSetRuntimeMode,
  onOpenCloudSubscribe,
  onOpenDevices,
  onDismissCloudNotice,
  onWakeCloudVm,
  onPauseCloudVm,
  onOpenCloudVm,
  onDeleteCoworker,
  onSyncNow,
  busyCloudBotIds,
}) => {
  const { theme } = useTheme();
  const [confirmDeleteBotId, setConfirmDeleteBotId] = useState<string | null>(null);

  return (
    <ScrollView
      style={[styles.screen, { backgroundColor: theme.canvas }]}
      contentContainerStyle={styles.content}
      showsVerticalScrollIndicator={false}
    >
      <View style={styles.headerRow}>
        <Text style={[styles.title, { color: theme.ink }]}>Bots</Text>
        <View style={styles.headerActions}>
          {onSyncNow ? (
            <Pressable
              accessibilityRole="button"
              onPress={onSyncNow}
              style={[
                styles.syncPill,
                { backgroundColor: theme.surface2, borderColor: theme.line },
              ]}
            >
              <Text style={[styles.syncPillText, { color: theme.soft }]}>
                {state.syncingBots ? "Syncing..." : "Sync"}
              </Text>
            </Pressable>
          ) : null}
          <Pressable
            onPress={onOpenForge}
            style={[styles.primaryPill, { backgroundColor: theme.accent }]}
          >
            <Text style={[styles.primaryPillText, { color: theme.accentInk }]}>
              + New Bot
            </Text>
          </Pressable>
        </View>
      </View>

      {state.cloudUpgradeNotice ? (
        <View
          style={[
            styles.noticeBanner,
            { backgroundColor: theme.warnBg, borderColor: theme.warnInk },
          ]}
        >
          <Text style={[styles.noticeText, { color: theme.warnInk }]}>
            {state.cloudUpgradeNotice}
          </Text>
          <View style={styles.noticeActions}>
            <Pressable
              onPress={onOpenCloudSubscribe}
              style={[styles.smallBtn, { backgroundColor: theme.accent }]}
            >
              <Text style={[styles.smallBtnText, { color: theme.accentInk }]}>
                Subscribe
              </Text>
            </Pressable>
            <Pressable
              onPress={onDismissCloudNotice}
              style={[
                styles.smallBtn,
                { backgroundColor: theme.surface, borderColor: theme.line, borderWidth: 1 },
              ]}
            >
              <Text style={[styles.smallBtnText, { color: theme.soft }]}>
                Dismiss
              </Text>
            </Pressable>
          </View>
        </View>
      ) : null}

      <View
        style={[
          styles.listCard,
          { backgroundColor: theme.surface, borderColor: theme.line },
        ]}
      >
        {state.coworkers.map((cw, idx) => {
          const badge = botPlacementDisplayLabel(state, cw.id);
          const chipColors = badge.isCloudVm
            ? badge.cloudState === "awake"
              ? { bg: theme.infoBg, ink: theme.infoInk }
              : badge.cloudState === "upgrade_required"
                ? { bg: theme.warnBg, ink: theme.warnInk }
                : { bg: theme.sunk, ink: theme.muted }
            : badge.online
              ? { bg: theme.okBg, ink: theme.okInk }
              : { bg: theme.sunk, ink: theme.muted };
          const isLocal = cw.runtimeMode === "local_free";
          const isCloud = cw.runtimeMode === "eigna_cloud";
          const canControlCloudVm =
            isCloud && badge.cloudState !== "upgrade_required";
          const busyAction = busyCloudBotIds?.[cw.id] ?? null;

          return (
            <Pressable
              key={cw.id}
              onPress={() => onOpenCoworker(cw.id)}
              style={[
                styles.row,
                idx > 0
                  ? { borderTopWidth: 1, borderTopColor: theme.line }
                  : null,
              ]}
            >
              <View style={styles.avatarWrap}>
                <Avatar
                  outfitId={cw.outfitId}
                  customAvatarB64={cw.customAvatarB64}
                  size={46}
                />
                <HarnessAvatarBadge
                  kind={resolvedHarnessKindForCoworker(state, cw.id)}
                  ringColor={theme.surface}
                />
              </View>
              <View style={styles.rowBody}>
                <View style={styles.nameLine}>
                  <Text
                    numberOfLines={1}
                    style={[styles.name, { color: theme.ink }]}
                  >
                    {cw.name}
                  </Text>
                  <View
                    style={[
                      styles.enginePill,
                      { backgroundColor: theme.sunk, borderColor: theme.line },
                    ]}
                  >
                    <Text
                      numberOfLines={1}
                      style={[styles.enginePillText, { color: theme.soft }]}
                    >
                      {effectiveModelLabelForCoworker(state, cw.id)}
                    </Text>
                  </View>
                  <View
                    style={[
                      styles.enginePill,
                      { backgroundColor: theme.sunk, borderColor: theme.line },
                    ]}
                  >
                    <Text
                      numberOfLines={1}
                      style={[styles.enginePillText, { color: theme.muted }]}
                    >
                      Voice: {displayVoiceLabelForBot(cw.voiceId)}
                    </Text>
                  </View>
                  <Pressable
                    onPress={(ev) => {
                      ev.stopPropagation();
                      if (canControlCloudVm && onOpenCloudVm) {
                        onOpenCloudVm(cw.id);
                      } else {
                        onOpenDevices();
                      }
                    }}
                    style={[
                      styles.statusPill,
                      {
                        backgroundColor: chipColors.bg,
                        flexDirection: "row",
                        alignItems: "center",
                        gap: 5,
                      },
                    ]}
                  >
                    <View
                      style={{
                        width: 6,
                        height: 6,
                        borderRadius: 999,
                        backgroundColor: badge.online
                          ? theme.okInk
                          : theme.muted,
                      }}
                    />
                    <Text
                      numberOfLines={1}
                      style={[styles.enginePillText, { color: chipColors.ink }]}
                    >
                      {badge.label}
                    </Text>
                  </Pressable>
                </View>
                <Text
                  numberOfLines={2}
                  style={[styles.summary, { color: theme.soft }]}
                >
                  {cw.summary}
                </Text>
                <View style={styles.runtimeRow}>
                  <Pressable
                    onPress={(ev) => {
                      ev.stopPropagation();
                      onSetRuntimeMode(cw.id, "local_free");
                    }}
                    style={[
                      styles.runtimePill,
                      {
                        backgroundColor: isLocal ? theme.accent : theme.surface2,
                        borderColor: isLocal ? theme.accent : theme.line,
                      },
                    ]}
                  >
                    <Text
                      style={[
                        styles.runtimePillText,
                        { color: isLocal ? theme.accentInk : theme.soft },
                      ]}
                    >
                      This computer · Free
                    </Text>
                  </Pressable>
                  <Pressable
                    onPress={(ev) => {
                      ev.stopPropagation();
                      onSetRuntimeMode(cw.id, "eigna_cloud");
                    }}
                    style={[
                      styles.runtimePill,
                      {
                        backgroundColor: isCloud ? theme.accent : theme.surface2,
                        borderColor: isCloud ? theme.accent : theme.line,
                      },
                    ]}
                  >
                    <Text
                      style={[
                        styles.runtimePillText,
                        { color: isCloud ? theme.accentInk : theme.soft },
                      ]}
                    >
                      Eigna Cloud · Isolated VM
                    </Text>
                  </Pressable>
                  {canControlCloudVm && (onWakeCloudVm || onPauseCloudVm) ? (
                    <Pressable
                      disabled={busyAction !== null}
                      onPress={(ev) => {
                        ev.stopPropagation();
                        if (badge.cloudState === "awake") {
                          onPauseCloudVm?.(cw.id);
                        } else {
                          onWakeCloudVm?.(cw.id);
                        }
                      }}
                      style={[
                        styles.runtimePill,
                        {
                          backgroundColor: theme.infoBg,
                          borderColor: theme.infoInk,
                          opacity: busyAction ? 0.6 : 1,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.runtimePillText,
                          { color: theme.infoInk },
                        ]}
                      >
                        {busyAction === "waking"
                          ? "Waking..."
                          : busyAction === "pausing"
                            ? "Pausing..."
                            : badge.cloudState === "awake"
                              ? "Pause VM"
                              : "Wake VM"}
                      </Text>
                    </Pressable>
                  ) : null}
                  {canControlCloudVm && onOpenCloudVm ? (
                    <Pressable
                      onPress={(ev) => {
                        ev.stopPropagation();
                        onOpenCloudVm(cw.id);
                      }}
                      style={[
                        styles.runtimePill,
                        {
                          backgroundColor: theme.surface2,
                          borderColor: theme.lineStrong,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.runtimePillText,
                          { color: theme.ink },
                        ]}
                      >
                        Screen & Terminal
                      </Text>
                    </Pressable>
                  ) : null}
                  {isImmutableOrchestratorBot(cw) ? (
                    <Text style={[styles.builtInHint, { color: theme.muted }]}>
                      Built-in Bot · cannot be renamed or deleted
                    </Text>
                  ) : onDeleteCoworker ? (
                    confirmDeleteBotId === cw.id ? (
                      <>
                        <Pressable
                          onPress={(ev) => {
                            ev.stopPropagation();
                            setConfirmDeleteBotId(null);
                          }}
                          style={[
                            styles.runtimePill,
                            { backgroundColor: theme.surface2, borderColor: theme.line },
                          ]}
                        >
                          <Text style={[styles.runtimePillText, { color: theme.ink }]}>
                            Cancel
                          </Text>
                        </Pressable>
                        <Pressable
                          onPress={(ev) => {
                            ev.stopPropagation();
                            setConfirmDeleteBotId(null);
                            onDeleteCoworker(cw.id);
                          }}
                          style={[
                            styles.runtimePill,
                            { backgroundColor: theme.dangerInk, borderColor: theme.dangerInk },
                          ]}
                        >
                          <Text style={[styles.runtimePillText, { color: theme.canvas }]}>
                            Confirm delete
                          </Text>
                        </Pressable>
                      </>
                    ) : (
                      <Pressable
                        onPress={(ev) => {
                          ev.stopPropagation();
                          setConfirmDeleteBotId(cw.id);
                        }}
                        style={[
                          styles.runtimePill,
                          { backgroundColor: theme.dangerBg, borderColor: theme.dangerBg },
                        ]}
                      >
                        <Text style={[styles.runtimePillText, { color: theme.dangerInk }]}>
                          Delete Bot
                        </Text>
                      </Pressable>
                    )
                  ) : null}
                </View>
              </View>
              <Text style={[styles.chevron, { color: theme.muted }]}>›</Text>
            </Pressable>
          );
        })}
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
    paddingBottom: 32,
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
  headerActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  syncPill: {
    paddingHorizontal: 12,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
  },
  syncPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  builtInHint: {
    fontFamily: FONTS.medium,
    fontSize: 11,
    paddingVertical: 4,
  },
  title: {
    fontFamily: FONTS.bold,
    fontSize: 22,
  },
  primaryPill: {
    paddingHorizontal: 14,
    paddingVertical: 8,
    borderRadius: 999,
  },
  primaryPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  listCard: {
    borderRadius: RADII.lg,
    borderWidth: 1,
    overflow: "hidden",
  },
  row: {
    flexDirection: "row",
    alignItems: "center",
    gap: 13,
    paddingHorizontal: 14,
    paddingVertical: 14,
  },
  rowBody: {
    flex: 1,
    minWidth: 0,
    gap: 4,
  },
  nameLine: {
    flexDirection: "row",
    alignItems: "center",
    flexWrap: "wrap",
    gap: 8,
  },
  name: {
    fontFamily: FONTS.semibold,
    fontSize: 14.5,
  },
  enginePill: {
    paddingHorizontal: 9,
    paddingVertical: 2.5,
    borderRadius: 999,
    borderWidth: 1,
  },
  enginePillText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  statusPill: {
    paddingHorizontal: 8,
    paddingVertical: 2.5,
    borderRadius: 999,
  },
  runtimeRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 6,
    marginTop: 4,
  },
  runtimePill: {
    paddingHorizontal: 9,
    paddingVertical: 3.5,
    borderRadius: 999,
    borderWidth: 1,
  },
  runtimePillText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  noticeBanner: {
    borderRadius: RADII.md,
    borderWidth: 1,
    padding: 12,
    gap: 8,
  },
  noticeText: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
  },
  noticeActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  smallBtn: {
    paddingHorizontal: 11,
    paddingVertical: 5,
    borderRadius: 999,
  },
  smallBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  summary: {
    fontFamily: FONTS.regular,
    fontSize: 13,
    lineHeight: 18,
  },
  chevron: {
    fontSize: 18,
    paddingLeft: 4,
  },
  avatarWrap: {
    position: "relative",
    width: 46,
    height: 46,
    flexShrink: 0,
  },
});
