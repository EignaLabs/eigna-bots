import React, { useCallback, useEffect, useState } from "react";
import {
  ActivityIndicator,
  GestureResponderEvent,
  Image,
  LayoutChangeEvent,
  Modal,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import {
  CLOUD_VM_SCREEN_HEIGHT,
  CLOUD_VM_SCREEN_WIDTH,
  CloudVmInputPayload,
  CloudVmScreenSnapshot,
  CloudVmTerminalResult,
  CloudVmView,
} from "../lib/cloudVms";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

export type CloudVmSheetTab = "screen" | "terminal";

interface TerminalHistoryEntry {
  id: string;
  command: string;
  stdout: string;
  stderr: string;
  exitCode: number;
  durationMs: number;
  cwd: string;
}

export interface CloudVmSheetProps {
  visible: boolean;
  botId: string;
  botName: string;
  isAwake: boolean;
  vmView?: CloudVmView | null;
  busyAction: "waking" | "pausing" | null;
  onClose: () => void;
  onWake: () => Promise<void>;
  onPause: () => Promise<void>;
  onFetchScreen: () => Promise<CloudVmScreenSnapshot>;
  onSendInput: (payload: CloudVmInputPayload) => Promise<CloudVmScreenSnapshot>;
  onRunTerminal: (command: string) => Promise<CloudVmTerminalResult>;
}

function normalizeNavigateUrl(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return "";
  if (/^https?:\/\//i.test(trimmed)) return trimmed;
  return `https://${trimmed}`;
}

export const CloudVmSheet: React.FC<CloudVmSheetProps> = ({
  visible,
  botId,
  botName,
  isAwake,
  vmView,
  busyAction,
  onClose,
  onWake,
  onPause,
  onFetchScreen,
  onSendInput,
  onRunTerminal,
}) => {
  const { theme } = useTheme();
  const [tab, setTab] = useState<CloudVmSheetTab>("screen");
  const [screen, setScreen] = useState<CloudVmScreenSnapshot | null>(null);
  const [urlInput, setUrlInput] = useState("https://eigna.ai");
  const [typeInput, setTypeInput] = useState("");
  const [screenLoading, setScreenLoading] = useState(false);
  const [screenError, setScreenError] = useState<string | null>(null);
  const [viewportSize, setViewportSize] = useState({ width: 0, height: 0 });
  const [lastTapPct, setLastTapPct] = useState<{ x: number; y: number } | null>(
    null
  );

  const [termCommand, setTermCommand] = useState("");
  const [termRunning, setTermRunning] = useState(false);
  const [termError, setTermError] = useState<string | null>(null);
  const [termCwd, setTermCwd] = useState("/workspace");
  const [termLog, setTermLog] = useState<TerminalHistoryEntry[]>([]);

  useEffect(() => {
    setScreen(null);
    setScreenError(null);
    setTermLog([]);
    setTermError(null);
    setTermCwd("/workspace");
    setLastTapPct(null);
  }, [botId]);

  const loadScreen = useCallback(async () => {
    setScreenLoading(true);
    setScreenError(null);
    try {
      const snap = await onFetchScreen();
      setScreen(snap);
      if (snap.url) setUrlInput(snap.url);
      if (snap.cwd) setTermCwd(snap.cwd);
    } catch (err) {
      setScreenError(
        err instanceof Error ? err.message : "Could not load Cloud VM screen."
      );
    } finally {
      setScreenLoading(false);
    }
  }, [onFetchScreen]);

  useEffect(() => {
    if (visible && tab === "screen" && isAwake && !screen && !screenLoading) {
      void loadScreen();
    }
  }, [visible, tab, isAwake, screen, screenLoading, loadScreen]);

  const handleNavigate = async () => {
    const url = normalizeNavigateUrl(urlInput);
    if (!url || screenLoading) return;
    setScreenLoading(true);
    setScreenError(null);
    try {
      const snap = await onSendInput({ action: "navigate", url });
      setScreen(snap);
      if (snap.url) setUrlInput(snap.url);
    } catch (err) {
      setScreenError(
        err instanceof Error ? err.message : "Navigation failed."
      );
    } finally {
      setScreenLoading(false);
    }
  };

  const handleSendQuickInput = async (payload: CloudVmInputPayload) => {
    if (screenLoading) return;
    setScreenLoading(true);
    setScreenError(null);
    try {
      const snap = await onSendInput(payload);
      setScreen(snap);
      if (snap.url) setUrlInput(snap.url);
    } catch (err) {
      setScreenError(
        err instanceof Error ? err.message : "Cloud VM input failed."
      );
    } finally {
      setScreenLoading(false);
    }
  };

  const handleScreenLayout = (ev: LayoutChangeEvent) => {
    const { width, height } = ev.nativeEvent.layout;
    if (width > 0 && height > 0) {
      setViewportSize({ width, height });
    }
  };

  const handleScreenTap = (ev: GestureResponderEvent) => {
    if (!screen || screenLoading) return;
    if (viewportSize.width <= 0 || viewportSize.height <= 0) return;
    const lx = ev.nativeEvent.locationX;
    const ly = ev.nativeEvent.locationY;
    if (typeof lx !== "number" || typeof ly !== "number") return;
    const targetW = screen.width || CLOUD_VM_SCREEN_WIDTH;
    const targetH = screen.height || CLOUD_VM_SCREEN_HEIGHT;
    const x = Math.max(
      0,
      Math.min(targetW, Math.round((lx / viewportSize.width) * targetW))
    );
    const y = Math.max(
      0,
      Math.min(targetH, Math.round((ly / viewportSize.height) * targetH))
    );
    setLastTapPct({
      x: Math.max(0, Math.min(100, (lx / viewportSize.width) * 100)),
      y: Math.max(0, Math.min(100, (ly / viewportSize.height) * 100)),
    });
    void handleSendQuickInput({ action: "click", x, y, button: 1 });
  };

  const handleTypeSubmit = async () => {
    const clean = typeInput;
    if (!clean || screenLoading) return;
    setTypeInput("");
    await handleSendQuickInput({ action: "type", text: clean });
  };

  const handleRunTerminal = async (overrideCmd?: string) => {
    const cmd = (overrideCmd ?? termCommand).trim();
    if (!cmd || termRunning) return;
    setTermRunning(true);
    setTermError(null);
    if (!overrideCmd) setTermCommand("");
    try {
      const res = await onRunTerminal(cmd);
      setTermCwd(res.cwd || "/workspace");
      setTermLog((prev) => [
        ...prev,
        {
          id: `term-${Date.now()}-${prev.length + 1}`,
          command: cmd,
          stdout: res.stdout,
          stderr: res.stderr,
          exitCode: res.exit_code,
          durationMs: res.duration_ms,
          cwd: res.cwd || "/workspace",
        },
      ]);
    } catch (err) {
      setTermError(
        err instanceof Error ? err.message : "Could not run terminal command."
      );
    } finally {
      setTermRunning(false);
    }
  };

  const handleWakeAndRefresh = async () => {
    setScreenError(null);
    try {
      await onWake();
      if (tab === "screen") {
        await loadScreen();
      }
    } catch (err) {
      setScreenError(
        err instanceof Error ? err.message : "Could not wake Cloud VM."
      );
    }
  };

  const imageUri = screen?.image_b64
    ? screen.image_b64.startsWith("data:")
      ? screen.image_b64
      : `data:image/jpeg;base64,${screen.image_b64}`
    : null;

  return (
    <Modal
      visible={visible}
      transparent
      animationType="slide"
      onRequestClose={onClose}
    >
      <View style={[styles.backdrop, { backgroundColor: theme.backdrop }]}>
        <View
          style={[
            styles.sheet,
            { backgroundColor: theme.surface, borderColor: theme.lineStrong },
          ]}
        >
          {/* Header */}
          <View style={[styles.header, { borderBottomColor: theme.line }]}>
            <View style={styles.headerLeft}>
              <Text numberOfLines={1} style={[styles.title, { color: theme.ink }]}>
                {botName}
              </Text>
              <View
                style={[
                  styles.statusChip,
                  { backgroundColor: isAwake ? theme.okBg : theme.sunk },
                ]}
              >
                <View
                  style={[
                    styles.statusDot,
                    { backgroundColor: isAwake ? theme.okInk : theme.muted },
                  ]}
                />
                <Text
                  style={[
                    styles.statusText,
                    { color: isAwake ? theme.okInk : theme.muted },
                  ]}
                >
                  {isAwake ? "Cloud VM · Awake" : "Cloud VM · Asleep"}
                </Text>
              </View>
              {vmView?.region ? (
                <View style={[styles.regionChip, { backgroundColor: theme.surface2 }]}>
                  <Text style={[styles.regionText, { color: theme.muted }]}>
                    {vmView.region}
                  </Text>
                </View>
              ) : null}
            </View>
            <View style={styles.headerActions}>
              <Pressable
                accessibilityRole="button"
                disabled={busyAction !== null}
                onPress={() => {
                  if (isAwake) {
                    void onPause();
                  } else {
                    void handleWakeAndRefresh();
                  }
                }}
                style={[
                  styles.powerBtn,
                  {
                    backgroundColor: isAwake ? theme.surface2 : theme.accent,
                    borderColor: isAwake ? theme.lineStrong : theme.accent,
                    opacity: busyAction ? 0.6 : 1,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.powerBtnText,
                    { color: isAwake ? theme.ink : theme.accentInk },
                  ]}
                >
                  {busyAction === "waking"
                    ? "Waking..."
                    : busyAction === "pausing"
                      ? "Pausing..."
                      : isAwake
                        ? "Pause"
                        : "Wake"}
                </Text>
              </Pressable>
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Close Cloud VM sheet"
                onPress={onClose}
                style={styles.closeBtn}
              >
                <Text style={[styles.closeText, { color: theme.muted }]}>×</Text>
              </Pressable>
            </View>
          </View>

          {/* Tabs: Screen | Terminal */}
          <View style={[styles.tabRow, { borderBottomColor: theme.line }]}>
            {(
              [
                { id: "screen" as const, label: "Screen" },
                { id: "terminal" as const, label: "Terminal" },
              ] as const
            ).map((item) => {
              const active = tab === item.id;
              return (
                <Pressable
                  key={item.id}
                  accessibilityRole="tab"
                  accessibilityState={{ selected: active }}
                  onPress={() => setTab(item.id)}
                  style={[
                    styles.tabBtn,
                    active
                      ? {
                          backgroundColor: theme.accent,
                          borderColor: theme.accent,
                        }
                      : {
                          backgroundColor: theme.surface2,
                          borderColor: theme.line,
                        },
                  ]}
                >
                  <Text
                    style={[
                      styles.tabBtnText,
                      { color: active ? theme.accentInk : theme.soft },
                    ]}
                  >
                    {item.label}
                  </Text>
                </Pressable>
              );
            })}
          </View>

          {tab === "screen" ? (
            <ScrollView
              style={styles.bodyScroll}
              contentContainerStyle={styles.bodyContent}
              keyboardShouldPersistTaps="handled"
            >
              {/* URL navigation bar */}
              <View style={styles.urlRow}>
                <TextInput
                  value={urlInput}
                  onChangeText={setUrlInput}
                  placeholder="https://eigna.ai"
                  placeholderTextColor={theme.muted}
                  autoCapitalize="none"
                  autoCorrect={false}
                  keyboardType="url"
                  returnKeyType="go"
                  onSubmitEditing={() => {
                    void handleNavigate();
                  }}
                  style={[
                    styles.urlInput,
                    {
                      backgroundColor: theme.canvas,
                      borderColor: theme.line,
                      color: theme.ink,
                    },
                  ]}
                />
                <Pressable
                  accessibilityRole="button"
                  disabled={screenLoading}
                  onPress={() => {
                    void handleNavigate();
                  }}
                  style={[styles.smallPrimaryBtn, { backgroundColor: theme.accent }]}
                >
                  <Text
                    style={[styles.smallBtnText, { color: theme.accentInk }]}
                  >
                    Go
                  </Text>
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  disabled={screenLoading}
                  onPress={() => {
                    void loadScreen();
                  }}
                  style={[
                    styles.smallGhostBtn,
                    { backgroundColor: theme.surface2, borderColor: theme.line },
                  ]}
                >
                  <Text style={[styles.smallBtnText, { color: theme.ink }]}>
                    Refresh
                  </Text>
                </Pressable>
              </View>

              {/* Live interactive browser screen */}
              <View
                style={[
                  styles.viewportCard,
                  { backgroundColor: theme.canvas, borderColor: theme.lineStrong },
                ]}
              >
                {imageUri ? (
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Tap Cloud VM screen to click"
                    onLayout={handleScreenLayout}
                    onPress={handleScreenTap}
                    style={styles.viewportTouch}
                  >
                    <Image
                      source={{ uri: imageUri }}
                      style={styles.viewportImg}
                      resizeMode="contain"
                    />
                    {lastTapPct ? (
                      <View
                        pointerEvents="none"
                        style={[
                          styles.tapMarker,
                          {
                            left: `${lastTapPct.x}%`,
                            top: `${lastTapPct.y}%`,
                            borderColor: theme.infoInk,
                          },
                        ]}
                      />
                    ) : null}
                    {screenLoading ? (
                      <View style={styles.loadingOverlay}>
                        <ActivityIndicator color="#ffffff" size="small" />
                      </View>
                    ) : null}
                  </Pressable>
                ) : (
                  <View style={styles.emptyViewport}>
                    {screenLoading ? (
                      <>
                        <ActivityIndicator color={theme.ink} size="small" />
                        <Text style={[styles.emptyText, { color: theme.soft }]}>
                          Capturing live Cloud VM desktop...
                        </Text>
                      </>
                    ) : (
                      <>
                        <Text style={[styles.emptyTitle, { color: theme.ink }]}>
                          {isAwake
                            ? "Live Cloud VM browser ready"
                            : "Cloud VM is asleep"}
                        </Text>
                        <Text style={[styles.emptyText, { color: theme.muted }]}>
                          Tap below to load the Chromium screen and interact by tap.
                        </Text>
                        <Pressable
                          accessibilityRole="button"
                          onPress={() => {
                            void (isAwake ? loadScreen() : handleWakeAndRefresh());
                          }}
                          style={[
                            styles.emptyCta,
                            { backgroundColor: theme.accent },
                          ]}
                        >
                          <Text
                            style={[
                              styles.emptyCtaText,
                              { color: theme.accentInk },
                            ]}
                          >
                            {isAwake ? "Load screen" : "Wake & load screen"}
                          </Text>
                        </Pressable>
                      </>
                    )}
                  </View>
                )}
              </View>

              <Text style={[styles.hintText, { color: theme.muted }]}>
                {screen?.title
                  ? `${screen.title} · Tap image to click (${screen.width}x${screen.height})`
                  : "Tap anywhere on the screenshot to click inside the Cloud VM browser."}
              </Text>

              {/* Type & quick keys */}
              <View style={styles.urlRow}>
                <TextInput
                  value={typeInput}
                  onChangeText={setTypeInput}
                  placeholder="Type text into focused field..."
                  placeholderTextColor={theme.muted}
                  returnKeyType="send"
                  onSubmitEditing={() => {
                    void handleTypeSubmit();
                  }}
                  style={[
                    styles.urlInput,
                    {
                      backgroundColor: theme.canvas,
                      borderColor: theme.line,
                      color: theme.ink,
                    },
                  ]}
                />
                <Pressable
                  accessibilityRole="button"
                  disabled={screenLoading || !typeInput}
                  onPress={() => {
                    void handleTypeSubmit();
                  }}
                  style={[
                    styles.smallGhostBtn,
                    { backgroundColor: theme.surface2, borderColor: theme.line },
                  ]}
                >
                  <Text style={[styles.smallBtnText, { color: theme.ink }]}>
                    Type
                  </Text>
                </Pressable>
              </View>

              <View style={styles.quickKeysRow}>
                {(
                  [
                    { label: "Enter", payload: { action: "key", key: "Return" } },
                    { label: "Back", payload: { action: "key", key: "alt+Left" } },
                    { label: "Reload", payload: { action: "key", key: "F5" } },
                    {
                      label: "Scroll ↓",
                      payload: { action: "scroll", x: 640, y: 400, delta_y: 5 },
                    },
                    {
                      label: "Scroll ↑",
                      payload: { action: "scroll", x: 640, y: 400, delta_y: -5 },
                    },
                  ] as Array<{ label: string; payload: CloudVmInputPayload }>
                ).map((item) => (
                  <Pressable
                    key={item.label}
                    accessibilityRole="button"
                    disabled={screenLoading}
                    onPress={() => {
                      void handleSendQuickInput(item.payload);
                    }}
                    style={[
                      styles.keyPill,
                      { backgroundColor: theme.surface2, borderColor: theme.line },
                    ]}
                  >
                    <Text style={[styles.keyPillText, { color: theme.soft }]}>
                      {item.label}
                    </Text>
                  </Pressable>
                ))}
              </View>

              {screenError ? (
                <View
                  style={[styles.errorBox, { backgroundColor: theme.dangerBg }]}
                >
                  <Text style={[styles.errorText, { color: theme.dangerInk }]}>
                    {screenError}
                  </Text>
                </View>
              ) : null}
            </ScrollView>
          ) : (
            <View style={styles.terminalRoot}>
              <View style={styles.termTopRow}>
                <View style={[styles.cwdBadge, { backgroundColor: theme.sunk }]}>
                  <Text numberOfLines={1} style={[styles.cwdText, { color: theme.soft }]}>
                    {termCwd}
                  </Text>
                </View>
                {termLog.length > 0 ? (
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => setTermLog([])}
                    style={[
                      styles.keyPill,
                      { backgroundColor: theme.surface2, borderColor: theme.line },
                    ]}
                  >
                    <Text style={[styles.keyPillText, { color: theme.soft }]}>
                      Clear
                    </Text>
                  </Pressable>
                ) : null}
              </View>

              <ScrollView
                style={[
                  styles.termOutputBox,
                  { backgroundColor: theme.canvas, borderColor: theme.line },
                ]}
                contentContainerStyle={styles.termOutputContent}
                keyboardShouldPersistTaps="handled"
              >
                {termLog.length === 0 ? (
                  <View style={styles.termEmptyWrap}>
                    <Text style={[styles.emptyText, { color: theme.muted }]}>
                      Run shell commands inside this Bot isolated Cloud microVM.
                    </Text>
                    <View style={styles.quickKeysRow}>
                      {["ls -la", "pwd", "uname -a"].map((sample) => (
                        <Pressable
                          key={sample}
                          accessibilityRole="button"
                          onPress={() => {
                            void handleRunTerminal(sample);
                          }}
                          style={[
                            styles.keyPill,
                            {
                              backgroundColor: theme.surface2,
                              borderColor: theme.line,
                            },
                          ]}
                        >
                          <Text style={[styles.monoChipText, { color: theme.ink }]}>
                            {sample}
                          </Text>
                        </Pressable>
                      ))}
                    </View>
                  </View>
                ) : (
                  termLog.map((entry) => (
                    <View
                      key={entry.id}
                      style={[
                        styles.termEntry,
                        { borderBottomColor: theme.hairlineSubtle },
                      ]}
                    >
                      <View style={styles.termEntryHead}>
                        <Text style={[styles.termCmd, { color: theme.ink }]}>
                          $ {entry.command}
                        </Text>
                        <Text
                          style={[
                            styles.termMeta,
                            {
                              color:
                                entry.exitCode === 0
                                  ? theme.okInk
                                  : theme.dangerInk,
                            },
                          ]}
                        >
                          exit {entry.exitCode} · {entry.durationMs}ms
                        </Text>
                      </View>
                      {entry.stdout ? (
                        <Text
                          selectable
                          style={[styles.termStdout, { color: theme.soft }]}
                        >
                          {entry.stdout}
                        </Text>
                      ) : null}
                      {entry.stderr ? (
                        <Text
                          selectable
                          style={[styles.termStdout, { color: theme.dangerInk }]}
                        >
                          {entry.stderr}
                        </Text>
                      ) : null}
                    </View>
                  ))
                )}
              </ScrollView>

              {termError ? (
                <View
                  style={[styles.errorBox, { backgroundColor: theme.dangerBg }]}
                >
                  <Text style={[styles.errorText, { color: theme.dangerInk }]}>
                    {termError}
                  </Text>
                </View>
              ) : null}

              <View style={styles.urlRow}>
                <TextInput
                  value={termCommand}
                  onChangeText={setTermCommand}
                  placeholder="Enter command (e.g. ls -la)"
                  placeholderTextColor={theme.muted}
                  autoCapitalize="none"
                  autoCorrect={false}
                  returnKeyType="send"
                  onSubmitEditing={() => {
                    void handleRunTerminal();
                  }}
                  style={[
                    styles.urlInput,
                    styles.monoInput,
                    {
                      backgroundColor: theme.canvas,
                      borderColor: theme.line,
                      color: theme.ink,
                    },
                  ]}
                />
                <Pressable
                  accessibilityRole="button"
                  disabled={termRunning || !termCommand.trim()}
                  onPress={() => {
                    void handleRunTerminal();
                  }}
                  style={[
                    styles.smallPrimaryBtn,
                    {
                      backgroundColor: theme.accent,
                      opacity: termRunning || !termCommand.trim() ? 0.55 : 1,
                    },
                  ]}
                >
                  <Text
                    style={[styles.smallBtnText, { color: theme.accentInk }]}
                  >
                    {termRunning ? "..." : "Run"}
                  </Text>
                </Pressable>
              </View>
            </View>
          )}
        </View>
      </View>
    </Modal>
  );
};

const styles = StyleSheet.create({
  backdrop: {
    flex: 1,
    justifyContent: "flex-end",
  },
  sheet: {
    width: "100%",
    maxWidth: 680,
    maxHeight: "90%",
    alignSelf: "center",
    borderTopLeftRadius: 20,
    borderTopRightRadius: 20,
    borderWidth: 1,
    borderBottomWidth: 0,
    overflow: "hidden",
  },
  header: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 16,
    paddingVertical: 12,
    borderBottomWidth: 1,
    gap: 10,
  },
  headerLeft: {
    flex: 1,
    flexDirection: "row",
    alignItems: "center",
    flexWrap: "wrap",
    gap: 8,
    minWidth: 0,
  },
  title: {
    fontFamily: FONTS.semibold,
    fontSize: 15,
  },
  statusChip: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderRadius: 999,
  },
  statusDot: {
    width: 6,
    height: 6,
    borderRadius: 999,
  },
  statusText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  regionChip: {
    paddingHorizontal: 7,
    paddingVertical: 2,
    borderRadius: 999,
  },
  regionText: {
    fontFamily: FONTS.medium,
    fontSize: 10.5,
  },
  headerActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  powerBtn: {
    paddingHorizontal: 12,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
  },
  powerBtnText: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
  closeBtn: {
    paddingHorizontal: 6,
    paddingVertical: 2,
  },
  closeText: {
    fontSize: 20,
  },
  tabRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    paddingHorizontal: 16,
    paddingVertical: 10,
    borderBottomWidth: 1,
  },
  tabBtn: {
    paddingHorizontal: 14,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  tabBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  bodyScroll: {
    maxHeight: 560,
  },
  bodyContent: {
    padding: 14,
    gap: 10,
  },
  urlRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  urlInput: {
    flex: 1,
    minWidth: 0,
    borderWidth: 1,
    borderRadius: RADII.md,
    paddingHorizontal: 11,
    paddingVertical: 8,
    fontFamily: FONTS.regular,
    fontSize: 13,
  },
  monoInput: {
    fontFamily: "monospace",
    fontSize: 12.5,
  },
  smallPrimaryBtn: {
    paddingHorizontal: 13,
    paddingVertical: 8,
    borderRadius: RADII.md,
  },
  smallGhostBtn: {
    paddingHorizontal: 11,
    paddingVertical: 8,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  smallBtnText: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
  viewportCard: {
    width: "100%",
    aspectRatio: CLOUD_VM_SCREEN_WIDTH / CLOUD_VM_SCREEN_HEIGHT,
    borderRadius: RADII.md,
    borderWidth: 1,
    overflow: "hidden",
  },
  viewportTouch: {
    flex: 1,
    position: "relative",
  },
  viewportImg: {
    width: "100%",
    height: "100%",
  },
  tapMarker: {
    position: "absolute",
    width: 18,
    height: 18,
    borderRadius: 9,
    borderWidth: 2,
    marginLeft: -9,
    marginTop: -9,
  },
  loadingOverlay: {
    ...StyleSheet.absoluteFillObject,
    backgroundColor: "rgba(13,14,16,0.35)",
    alignItems: "center",
    justifyContent: "center",
  },
  emptyViewport: {
    flex: 1,
    alignItems: "center",
    justifyContent: "center",
    padding: 18,
    gap: 8,
  },
  emptyTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 14,
  },
  emptyText: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    textAlign: "center",
    lineHeight: 18,
  },
  emptyCta: {
    marginTop: 4,
    paddingHorizontal: 14,
    paddingVertical: 8,
    borderRadius: 999,
  },
  emptyCtaText: {
    fontFamily: FONTS.semibold,
    fontSize: 12.5,
  },
  hintText: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  quickKeysRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 6,
  },
  keyPill: {
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
  },
  keyPillText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  monoChipText: {
    fontFamily: "monospace",
    fontSize: 11.5,
  },
  errorBox: {
    paddingHorizontal: 11,
    paddingVertical: 8,
    borderRadius: RADII.sm,
  },
  errorText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  terminalRoot: {
    padding: 14,
    gap: 10,
    minHeight: 360,
    maxHeight: 540,
  },
  termTopRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
  },
  cwdBadge: {
    paddingHorizontal: 9,
    paddingVertical: 4,
    borderRadius: RADII.sm,
    maxWidth: "75%",
  },
  cwdText: {
    fontFamily: "monospace",
    fontSize: 11.5,
  },
  termOutputBox: {
    flex: 1,
    minHeight: 210,
    maxHeight: 340,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  termOutputContent: {
    padding: 10,
    gap: 10,
  },
  termEmptyWrap: {
    paddingVertical: 20,
    alignItems: "center",
    gap: 10,
  },
  termEntry: {
    paddingBottom: 8,
    borderBottomWidth: 1,
    gap: 4,
  },
  termEntryHead: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
  },
  termCmd: {
    fontFamily: "monospace",
    fontSize: 12,
    flex: 1,
  },
  termMeta: {
    fontFamily: FONTS.medium,
    fontSize: 10.5,
  },
  termStdout: {
    fontFamily: "monospace",
    fontSize: 11.5,
    lineHeight: 17,
  },
});
