import React from "react";
import { Pressable, ScrollView, StyleSheet, Text, View } from "react-native";
import { Avatar } from "../components/Avatar";
import { AppState, isTestVmEnabled } from "../lib/appState";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface SharedVmScreenProps {
  state: AppState;
  embedded?: boolean;
  onWake: () => void;
  onSleep: () => void;
  onRunCheck: () => void;
  onReset: () => void;
  onOpenCloudSubscribe?: () => void;
}

/**
 * Reusable Shared VM (`eigna://vm/shared`) shared across Bots with isolated folders.
 */
export const SharedVmScreen: React.FC<SharedVmScreenProps> = ({
  state,
  embedded = false,
  onWake,
  onSleep,
  onRunCheck,
  onReset,
  onOpenCloudSubscribe,
}) => {
  const { theme } = useTheme();
  const vm = state.sharedVm;
  const isRunning = vm.powerState === "running";
  const testVmEnabled = isTestVmEnabled(state);

  const body = (
    <>
      <View style={styles.headerBlock}>
        <Text
          style={[
            embedded ? styles.embeddedTitle : styles.title,
            { color: theme.ink },
          ]}
        >
          Shared VM
        </Text>
        <Text style={[styles.subtitle, { color: theme.soft }]}>
          One warm Linux container shared across all Bots with isolated
          folders.
        </Text>
        <View style={styles.badgeRow}>
          <View
            style={[
              styles.uriPill,
              { backgroundColor: theme.sunk, borderColor: theme.line },
            ]}
          >
            <Text style={[styles.uriText, { color: theme.soft }]}>
              {vm.uri}
            </Text>
          </View>
          <View
            style={[
              styles.statusPill,
              { backgroundColor: isRunning ? theme.okBg : theme.warnBg },
            ]}
          >
            <Text
              style={[
                styles.statusText,
                { color: isRunning ? theme.okInk : theme.warnInk },
              ]}
            >
              {isRunning ? "Running" : "Stopped"}
            </Text>
          </View>
        </View>
      </View>

      {/* Eigna Cloud Isolated VM upgrade card for Free Local workspaces */}
      {state.cloudQuota.plan === "free_local" && onOpenCloudSubscribe ? (
        <View
          style={[
            styles.card,
            { backgroundColor: theme.surface2, borderColor: theme.line },
          ]}
        >
          <View style={styles.cloudUpgradeRow}>
            <View style={styles.cloudUpgradeCopy}>
              <Text style={[styles.cloudUpgradeTitle, { color: theme.ink }]}>
                Eigna Cloud · Isolated VM
              </Text>
              <Text style={[styles.detailText, { color: theme.soft }]}>
                Run isolated Firecracker microVMs for always-on Bots while your
                computer sleeps. Local Bots stay free.
              </Text>
            </View>
            <Pressable
              onPress={onOpenCloudSubscribe}
              style={[
                styles.actionBtn,
                { backgroundColor: theme.accent, borderColor: theme.accent },
              ]}
            >
              <Text
                style={[styles.actionBtnText, { color: theme.accentInk }]}
              >
                Subscribe
              </Text>
            </Pressable>
          </View>
        </View>
      ) : null}

      {/* Primary Shared VM lifecycle card */}
      <View
        style={[
          styles.card,
          { backgroundColor: theme.surface, borderColor: theme.lineStrong },
        ]}
      >
        <View style={styles.specGrid}>
          <SpecTile label="Backend" value={vm.backend} />
          <SpecTile label="Container" value={vm.containerName} />
          <SpecTile label="Container ID" value={vm.containerId} />
          <SpecTile label="Uptime" value={vm.uptime} />
        </View>

        <Text style={[styles.detailText, { color: theme.soft }]}>
          {vm.detail}
        </Text>

        <View style={styles.actionsRow}>
          <Pressable
            onPress={onWake}
            style={[
              styles.actionBtn,
              {
                backgroundColor: isRunning ? theme.okBg : theme.accent,
                borderColor: isRunning ? theme.okInk : theme.accent,
              },
            ]}
          >
            <Text
              style={[
                styles.actionBtnText,
                { color: isRunning ? theme.okInk : theme.accentInk },
              ]}
            >
              {isRunning ? "Reuse / Sync" : "Wake"}
            </Text>
          </Pressable>

          <Pressable
            onPress={onSleep}
            style={[
              styles.actionBtn,
              { backgroundColor: theme.sunk, borderColor: theme.lineStrong },
            ]}
          >
            <Text style={[styles.actionBtnText, { color: theme.ink }]}>
              Sleep
            </Text>
          </Pressable>

          <Pressable
            disabled={!testVmEnabled}
            onPress={testVmEnabled ? onRunCheck : undefined}
            accessibilityState={{ disabled: !testVmEnabled }}
            style={[
              styles.actionBtn,
              {
                backgroundColor: testVmEnabled ? theme.surface : theme.surface2,
                borderColor: testVmEnabled ? theme.lineStrong : theme.line,
                opacity: testVmEnabled ? 1 : 0.55,
              },
            ]}
          >
            <Text
              style={[
                styles.actionBtnText,
                { color: testVmEnabled ? theme.ink : theme.muted },
              ]}
            >
              {testVmEnabled ? "Test VM" : "🔒 Test VM"}
            </Text>
          </Pressable>

          <Pressable
            onPress={onReset}
            style={[
              styles.actionBtn,
              { backgroundColor: theme.dangerBg, borderColor: theme.dangerBg },
            ]}
          >
            <Text style={[styles.actionBtnText, { color: theme.dangerInk }]}>
              Reset
            </Text>
          </Pressable>
        </View>

        {vm.lastCheckOutput ? (
          <View
            style={[
              styles.checkBox,
              { backgroundColor: theme.sunk, borderColor: theme.line },
            ]}
          >
            <Text style={[styles.checkTitle, { color: theme.ink }]}>
              Last check
            </Text>
            <Text style={[styles.checkText, { color: theme.soft }]}>
              {vm.lastCheckOutput}
            </Text>
          </View>
        ) : null}
      </View>

      {/* Active Bots sharing the VM */}
      <View
        style={[
          styles.card,
          { backgroundColor: theme.surface, borderColor: theme.line },
        ]}
      >
        <Text style={[styles.cardTitle, { color: theme.ink }]}>
          Bots sharing this VM
        </Text>
        <View style={styles.cwList}>
          {state.coworkers.map((cw) => (
            <View
              key={cw.id}
              style={[
                styles.cwRow,
                { backgroundColor: theme.sunk, borderColor: theme.line },
              ]}
            >
              <View style={styles.cwLeft}>
                <Avatar
                  outfitId={cw.outfitId}
                  customAvatarB64={cw.customAvatarB64}
                  size={30}
                />
                <View style={styles.cwCopy}>
                  <Text
                    numberOfLines={1}
                    style={[styles.cwName, { color: theme.ink }]}
                  >
                    {cw.name}
                  </Text>
                  <Text
                    numberOfLines={1}
                    style={[styles.cwRole, { color: theme.muted }]}
                  >
                    {cw.role}
                  </Text>
                </View>
              </View>
              <View
                style={[
                  styles.folderPill,
                  { backgroundColor: theme.surface, borderColor: theme.line },
                ]}
              >
                <Text
                  numberOfLines={1}
                  style={[styles.folderText, { color: theme.soft }]}
                >
                  /workspace/{cw.id}
                </Text>
              </View>
            </View>
          ))}
        </View>
      </View>

      {/* Activity */}
      <View
        style={[
          styles.card,
          { backgroundColor: theme.surface, borderColor: theme.line },
        ]}
      >
        <Text style={[styles.cardTitle, { color: theme.ink }]}>Activity</Text>
        {vm.events.slice(0, 6).map((evt, i) => (
          <View
            key={`${evt}-${i}`}
            style={[
              styles.eventRow,
              i > 0 ? { borderTopWidth: 1, borderTopColor: theme.line } : null,
            ]}
          >
            <View
              style={[
                styles.eventDot,
                {
                  backgroundColor:
                    i === 0 && isRunning ? theme.okInk : theme.muted,
                },
              ]}
            />
            <Text style={[styles.eventText, { color: theme.soft }]}>{evt}</Text>
          </View>
        ))}
      </View>
    </>
  );

  if (embedded) {
    return <View style={styles.embeddedWrap}>{body}</View>;
  }

  return (
    <ScrollView
      style={[styles.screen, { backgroundColor: theme.canvas }]}
      contentContainerStyle={styles.content}
      showsVerticalScrollIndicator={false}
    >
      {body}
    </ScrollView>
  );
};

const SpecTile: React.FC<{ label: string; value: string }> = ({
  label,
  value,
}) => {
  const { theme } = useTheme();
  return (
    <View
      style={[
        styles.specTile,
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
  embeddedWrap: {
    gap: 14,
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
    gap: 6,
  },
  title: {
    fontFamily: FONTS.bold,
    fontSize: 22,
  },
  embeddedTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 16,
  },
  subtitle: {
    fontFamily: FONTS.regular,
    fontSize: 13,
    lineHeight: 19,
  },
  badgeRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    marginTop: 2,
  },
  uriPill: {
    paddingHorizontal: 10,
    paddingVertical: 4,
    borderRadius: 999,
    borderWidth: 1,
  },
  uriText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  statusPill: {
    paddingHorizontal: 11,
    paddingVertical: 4,
    borderRadius: 999,
  },
  statusText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  card: {
    borderRadius: RADII.lg,
    borderWidth: 1,
    padding: 15,
    gap: 12,
  },
  cardTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 14.5,
  },
  specGrid: {
    gap: 8,
  },
  specTile: {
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
  detailText: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
  },
  actionsRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 8,
  },
  actionBtn: {
    paddingHorizontal: 14,
    paddingVertical: 8,
    borderRadius: 999,
    borderWidth: 1,
  },
  actionBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  checkBox: {
    padding: 10,
    borderRadius: 10,
    borderWidth: 1,
    gap: 4,
  },
  checkTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
  checkText: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  cwList: {
    gap: 8,
  },
  cwRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
    paddingHorizontal: 10,
    paddingVertical: 8,
    borderRadius: 10,
    borderWidth: 1,
  },
  cwLeft: {
    flexDirection: "row",
    alignItems: "center",
    gap: 9,
    flex: 1,
    minWidth: 0,
  },
  cwCopy: {
    flex: 1,
    minWidth: 0,
  },
  cwName: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  cwRole: {
    fontFamily: FONTS.regular,
    fontSize: 11,
  },
  folderPill: {
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderRadius: 7,
    borderWidth: 1,
    flexShrink: 0,
  },
  folderText: {
    fontFamily: FONTS.medium,
    fontSize: 10.5,
  },
  eventRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 9,
    paddingVertical: 8,
  },
  eventDot: {
    width: 6,
    height: 6,
    borderRadius: 3,
  },
  eventText: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    flex: 1,
  },
  cloudUpgradeRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    flexWrap: "wrap",
    gap: 10,
  },
  cloudUpgradeCopy: {
    flex: 1,
    minWidth: 200,
    gap: 3,
  },
  cloudUpgradeTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13.5,
  },
});
