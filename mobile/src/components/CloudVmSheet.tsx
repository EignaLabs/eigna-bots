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
  ClearCloudVmFilesResult,
  CLOUD_VM_SCREEN_HEIGHT,
  CLOUD_VM_SCREEN_WIDTH,
  CloudVmFilesResult,
  CloudVmInputPayload,
  CloudVmScreenSnapshot,
  CloudVmTerminalResult,
  CloudVmView,
  OPEN_ZED_VM_COMMAND,
  scaleCloudVmPointerContain,
} from "../lib/cloudVms";
import { ConversationSummary } from "../lib/appState";
import {
  applyRoutineCadencePreset,
  readRoutineSentence,
  ROUTINE_CADENCE_PRESETS,
  RoutineDraft,
  RoutineReading,
  RoutineSummary,
} from "../lib/routines";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";
import { VaultSecretsEditor } from "./VaultSecretsEditor";

export type CloudVmSheetTab =
  | "screen"
  | "terminal"
  | "files"
  | "vault"
  | "routines"
  | "chats";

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
  groupId?: string | null;
  groupName?: string | null;
  showVmTabs?: boolean;
  initialTab?: CloudVmSheetTab;
  isAwake: boolean;
  vmView?: CloudVmView | null;
  busyAction: "waking" | "pausing" | null;
  vaultSecrets?: Record<string, string>;
  botConversations?: readonly ConversationSummary[];
  scopedRoutines?: readonly RoutineSummary[];
  selectedConversationId?: string;
  onClose: () => void;
  onWake: () => Promise<void>;
  onPause: () => Promise<void>;
  onFetchScreen: () => Promise<CloudVmScreenSnapshot>;
  onSendInput: (payload: CloudVmInputPayload) => Promise<CloudVmScreenSnapshot>;
  onRunTerminal: (command: string) => Promise<CloudVmTerminalResult>;
  onOpenZed?: () => Promise<void>;
  onListFiles?: (subpath?: string) => Promise<CloudVmFilesResult>;
  onClearFiles?: () => Promise<ClearCloudVmFilesResult>;
  onSaveVaultSecret?: (key: string, value: string) => Promise<void>;
  onDeleteVaultSecret?: (key: string) => Promise<void>;
  onSyncVaultToVm?: () => Promise<void>;
  onCreateRoutine?: (
    draft: RoutineDraft,
    target: { kind: "bot"; botId: string } | { kind: "group"; groupId: string }
  ) => void;
  onToggleRoutine?: (routineId: string) => void;
  onRunRoutineNow?: (routineId: string) => void;
  onDeleteRoutine?: (routineId: string) => void;
  onSelectConversation?: (conversationId: string) => void;
  onNewChat?: () => void;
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
  groupId = null,
  groupName = null,
  showVmTabs = true,
  initialTab,
  isAwake,
  vmView,
  busyAction,
  vaultSecrets = {},
  botConversations = [],
  scopedRoutines = [],
  selectedConversationId,
  onClose,
  onWake,
  onPause,
  onFetchScreen,
  onSendInput,
  onRunTerminal,
  onOpenZed,
  onListFiles,
  onClearFiles,
  onSaveVaultSecret,
  onDeleteVaultSecret,
  onSyncVaultToVm,
  onCreateRoutine,
  onToggleRoutine,
  onRunRoutineNow,
  onDeleteRoutine,
  onSelectConversation,
  onNewChat,
}) => {
  const { theme } = useTheme();
  const isGroupMode = Boolean(groupId);
  const vmTabsEnabled = showVmTabs && !isGroupMode;
  const targetDisplayName = isGroupMode ? groupName || "Group" : botName;
  const defaultTab: CloudVmSheetTab =
    initialTab && (vmTabsEnabled || initialTab === "routines" || initialTab === "chats")
      ? initialTab
      : vmTabsEnabled
        ? "screen"
        : "routines";
  const [tab, setTab] = useState<CloudVmSheetTab>(defaultTab);
  const [routineSentence, setRoutineSentence] = useState("");
  const [routineFeedback, setRoutineFeedback] = useState<RoutineReading | null>(null);
  const [screen, setScreen] = useState<CloudVmScreenSnapshot | null>(null);
  const [urlInput, setUrlInput] = useState("https://eigna.ai");
  const [typeInput, setTypeInput] = useState("");
  const [screenLoading, setScreenLoading] = useState(false);
  const [openingZed, setOpeningZed] = useState(false);
  const [screenError, setScreenError] = useState<string | null>(null);
  const [screenFullscreen, setScreenFullscreen] = useState(false);
  const [viewportSize, setViewportSize] = useState({ width: 0, height: 0 });
  const [lastTapPct, setLastTapPct] = useState<{ x: number; y: number } | null>(
    null
  );

  const [termCommand, setTermCommand] = useState("");
  const [termRunning, setTermRunning] = useState(false);
  const [termError, setTermError] = useState<string | null>(null);
  const [termCwd, setTermCwd] = useState("/workspace");
  const [termLog, setTermLog] = useState<TerminalHistoryEntry[]>([]);

  const [filesPath, setFilesPath] = useState("");
  const [filesResult, setFilesResult] = useState<CloudVmFilesResult | null>(null);
  const [filesLoading, setFilesLoading] = useState(false);
  const [filesError, setFilesError] = useState<string | null>(null);
  const [confirmClearFiles, setConfirmClearFiles] = useState(false);
  const [clearingFiles, setClearingFiles] = useState(false);

  const [vaultSyncing, setVaultSyncing] = useState(false);
  const [vaultNotice, setVaultNotice] = useState<string | null>(null);

  useEffect(() => {
    setScreen(null);
    setScreenError(null);
    setScreenFullscreen(false);
    setTermLog([]);
    setTermError(null);
    setTermCwd("/workspace");
    setLastTapPct(null);
    setFilesPath("");
    setFilesResult(null);
    setFilesError(null);
    setConfirmClearFiles(false);
    setVaultNotice(null);
    setRoutineSentence("");
    setRoutineFeedback(null);
  }, [botId, groupId]);

  useEffect(() => {
    if (!visible) {
      setScreenFullscreen(false);
      return;
    }
    if (
      initialTab &&
      (vmTabsEnabled || initialTab === "routines" || initialTab === "chats")
    ) {
      setTab(initialTab);
    } else if (!vmTabsEnabled && tab !== "routines" && tab !== "chats") {
      setTab("routines");
    }
  }, [visible, initialTab, vmTabsEnabled]);

  useEffect(() => {
    if (tab !== "screen" && screenFullscreen) {
      setScreenFullscreen(false);
    }
  }, [tab, screenFullscreen]);

  const loadFiles = useCallback(
    async (subpath?: string) => {
      if (!onListFiles) return;
      const targetPath = subpath !== undefined ? subpath : filesPath;
      setFilesLoading(true);
      setFilesError(null);
      try {
        const res = await onListFiles(targetPath || undefined);
        setFilesResult(res);
        setFilesPath(targetPath);
      } catch (err) {
        setFilesError(
          err instanceof Error ? err.message : "Could not list Eigna Cloud files."
        );
      } finally {
        setFilesLoading(false);
      }
    },
    [onListFiles, filesPath]
  );

  useEffect(() => {
    if (visible && tab === "files" && isAwake && !filesResult && !filesLoading && onListFiles) {
      void loadFiles("");
    }
  }, [visible, tab, isAwake, filesResult, filesLoading, onListFiles, loadFiles]);

  const handleOpenZed = async () => {
    if (openingZed || screenLoading) return;
    setOpeningZed(true);
    setScreenError(null);
    try {
      if (onOpenZed) {
        await onOpenZed();
      } else {
        await onRunTerminal(OPEN_ZED_VM_COMMAND);
      }
      await loadScreen();
    } catch (err) {
      setScreenError(
        err instanceof Error ? err.message : "Could not open Zed inside Eigna Cloud."
      );
    } finally {
      setOpeningZed(false);
    }
  };

  const handleClearFilesConfirmed = async () => {
    if (!onClearFiles || clearingFiles) return;
    setClearingFiles(true);
    setFilesError(null);
    try {
      await onClearFiles();
      setConfirmClearFiles(false);
      await loadFiles("");
    } catch (err) {
      setFilesError(
        err instanceof Error ? err.message : "Could not clear Eigna Cloud files."
      );
    } finally {
      setClearingFiles(false);
    }
  };

  const handleSyncVaultNow = async () => {
    if (!onSyncVaultToVm || vaultSyncing) return;
    setVaultSyncing(true);
    setVaultNotice(null);
    try {
      await onSyncVaultToVm();
      setVaultNotice("Vault secrets synced into Eigna Cloud.");
    } catch (err) {
      setVaultNotice(
        err instanceof Error ? err.message : "Could not sync vault secrets."
      );
    } finally {
      setVaultSyncing(false);
    }
  };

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
        err instanceof Error ? err.message : "Could not load Eigna Cloud screen."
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
        err instanceof Error ? err.message : "Eigna Cloud input failed."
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
    const mapped = scaleCloudVmPointerContain(
      lx,
      ly,
      viewportSize.width,
      viewportSize.height,
      targetW,
      targetH
    );
    if (!mapped) return;
    setLastTapPct({
      x: Math.max(0, Math.min(100, (lx / viewportSize.width) * 100)),
      y: Math.max(0, Math.min(100, (ly / viewportSize.height) * 100)),
    });
    void handleSendQuickInput({ action: "click", x: mapped.x, y: mapped.y, button: 1 });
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
        err instanceof Error ? err.message : "Could not wake Eigna Cloud."
      );
    }
  };

  const imageUri = screen?.image_b64
    ? screen.image_b64.startsWith("data:")
      ? screen.image_b64
      : `data:image/jpeg;base64,${screen.image_b64}`
    : null;
  const isScreenFullscreen = screenFullscreen && tab === "screen";

  const screenTabContent = (
    <>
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
          <Text style={[styles.smallBtnText, { color: theme.accentInk }]}>
            Go
          </Text>
        </Pressable>
      </View>

      {/* Screen toolbar: Refresh, Open Zed, and prominent Fullscreen / Exit toggle */}
      <View style={styles.screenToolbarRow}>
        <View style={styles.screenToolbarLeft}>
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
          <Pressable
            accessibilityRole="button"
            disabled={openingZed || screenLoading}
            onPress={() => {
              void handleOpenZed();
            }}
            style={[
              styles.smallGhostBtn,
              {
                backgroundColor: theme.infoBg,
                borderColor: theme.infoInk,
                opacity: openingZed ? 0.65 : 1,
              },
            ]}
          >
            <Text style={[styles.smallBtnText, { color: theme.infoInk }]}>
              {openingZed ? "Opening..." : "Open Zed"}
            </Text>
          </Pressable>
        </View>
        <Pressable
          testID="cloud-vm-screen-fullscreen-btn"
          accessibilityRole="button"
          accessibilityLabel={
            isScreenFullscreen
              ? "Exit fullscreen VM screen"
              : "Expand VM screen to fullscreen"
          }
          onPress={() => setScreenFullscreen((prev) => !prev)}
          style={[
            styles.fullscreenToggleBtn,
            {
              backgroundColor: isScreenFullscreen ? theme.accent : theme.surface2,
              borderColor: isScreenFullscreen ? theme.accent : theme.lineStrong,
            },
          ]}
        >
          <Text
            style={[
              styles.smallBtnText,
              { color: isScreenFullscreen ? theme.accentInk : theme.ink },
            ]}
          >
            {isScreenFullscreen ? "⤡ Exit" : "⤢ Fullscreen"}
          </Text>
        </Pressable>
      </View>

      {/* Live interactive browser screen */}
      <View
        style={[
          isScreenFullscreen ? styles.viewportCardFullscreen : styles.viewportCard,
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
                  Capturing live Eigna Cloud desktop...
                </Text>
              </>
            ) : (
              <>
                <Text style={[styles.emptyTitle, { color: theme.ink }]}>
                  {isAwake
                    ? "Live Eigna Cloud browser ready"
                    : "Eigna Cloud is asleep"}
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
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={
            isScreenFullscreen
              ? "Collapse fullscreen VM screen"
              : "Expand VM screen to fullscreen"
          }
          onPress={() => setScreenFullscreen((prev) => !prev)}
          style={[
            styles.floatingExpandBtn,
            {
              backgroundColor: imageUri ? "rgba(16,20,30,0.88)" : theme.surface2,
              borderColor: imageUri ? "rgba(255,255,255,0.28)" : theme.lineStrong,
            },
          ]}
        >
          <Text
            style={[
              styles.floatingExpandText,
              { color: imageUri ? "#F1F5F9" : theme.ink },
            ]}
          >
            {isScreenFullscreen ? "⤡" : "⤢"}
          </Text>
        </Pressable>
      </View>

      <Text style={[styles.hintText, { color: theme.muted }]}>
        {screen?.title
          ? `${screen.title} · Tap image to click (${screen.width}x${screen.height})`
          : "Tap anywhere on the screenshot to click inside the Eigna Cloud browser."}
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
        <View style={[styles.errorBox, { backgroundColor: theme.dangerBg }]}>
          <Text style={[styles.errorText, { color: theme.dangerInk }]}>
            {screenError}
          </Text>
        </View>
      ) : null}
    </>
  );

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
            isScreenFullscreen && styles.sheetFullscreen,
            { backgroundColor: theme.surface, borderColor: theme.lineStrong },
          ]}
        >
          {/* Header */}
          <View style={[styles.header, { borderBottomColor: theme.line }]}>
            <View style={styles.headerLeft}>
              <Text numberOfLines={1} style={[styles.title, { color: theme.ink }]}>
                {targetDisplayName}
              </Text>
              {vmTabsEnabled ? (
                <>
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
                      {isAwake ? "Eigna Cloud · Awake" : "Eigna Cloud · Asleep"}
                    </Text>
                  </View>
                  {vmView?.region ? (
                    <View style={[styles.regionChip, { backgroundColor: theme.surface2 }]}>
                      <Text style={[styles.regionText, { color: theme.muted }]}>
                        {vmView.region}
                      </Text>
                    </View>
                  ) : null}
                </>
              ) : (
                <View style={[styles.statusChip, { backgroundColor: theme.sunk }]}>
                  <Text style={[styles.statusText, { color: theme.soft }]}>
                    {isGroupMode ? "Group workspace" : "Bot workspace"}
                  </Text>
                </View>
              )}
            </View>
            <View style={styles.headerActions}>
              {vmTabsEnabled ? (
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
              ) : null}
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Close workspace sheet"
                onPress={onClose}
                style={styles.closeBtn}
              >
                <Text style={[styles.closeText, { color: theme.muted }]}>×</Text>
              </Pressable>
            </View>
          </View>

          {/* Tabs: Screen | Terminal | Files | Vault | Routines | Chats (hidden during fullscreen Screen mode) */}
          {!isScreenFullscreen ? (
            <ScrollView
              horizontal
              showsHorizontalScrollIndicator={false}
              style={[styles.tabScroll, { borderBottomColor: theme.line }]}
              contentContainerStyle={styles.tabRow}
            >
              {(vmTabsEnabled
                ? ([
                    { id: "screen" as const, label: "Screen" },
                    { id: "terminal" as const, label: "Terminal" },
                    { id: "files" as const, label: "Files" },
                    { id: "vault" as const, label: "Vault" },
                    { id: "routines" as const, label: "Routines" },
                    { id: "chats" as const, label: "Chats" },
                  ] as const)
                : ([
                    { id: "routines" as const, label: "Routines" },
                    { id: "chats" as const, label: "Chats" },
                  ] as const)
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
            </ScrollView>
          ) : null}

          {tab === "screen" ? (
            isScreenFullscreen ? (
              <View style={styles.fullscreenScreenRoot}>{screenTabContent}</View>
            ) : (
              <ScrollView
                style={styles.bodyScroll}
                contentContainerStyle={styles.bodyContent}
                keyboardShouldPersistTaps="handled"
              >
                {screenTabContent}
              </ScrollView>
            )
          ) : tab === "terminal" ? (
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
          ) : tab === "files" ? (
            <ScrollView
              style={styles.bodyScroll}
              contentContainerStyle={styles.bodyContent}
              keyboardShouldPersistTaps="handled"
            >
              <View style={styles.termTopRow}>
                <View style={[styles.cwdBadge, { backgroundColor: theme.sunk }]}>
                  <Text numberOfLines={1} style={[styles.cwdText, { color: theme.soft }]}>
                    {filesResult?.path || (filesPath ? `/workspace/${filesPath}` : "/workspace")}
                  </Text>
                </View>
                <View style={styles.quickKeysRow}>
                  {filesPath ? (
                    <Pressable
                      accessibilityRole="button"
                      onPress={() => {
                        const parent = filesPath.split("/").slice(0, -1).join("/");
                        void loadFiles(parent);
                      }}
                      style={[
                        styles.keyPill,
                        { backgroundColor: theme.surface2, borderColor: theme.line },
                      ]}
                    >
                      <Text style={[styles.keyPillText, { color: theme.ink }]}>
                        Up
                      </Text>
                    </Pressable>
                  ) : null}
                  <Pressable
                    accessibilityRole="button"
                    disabled={filesLoading}
                    onPress={() => {
                      void loadFiles(filesPath);
                    }}
                    style={[
                      styles.keyPill,
                      { backgroundColor: theme.surface2, borderColor: theme.line },
                    ]}
                  >
                    <Text style={[styles.keyPillText, { color: theme.ink }]}>
                      {filesLoading ? "Loading..." : "Refresh"}
                    </Text>
                  </Pressable>
                  {onClearFiles ? (
                    <Pressable
                      accessibilityRole="button"
                      onPress={() => setConfirmClearFiles(true)}
                      style={[
                        styles.keyPill,
                        { backgroundColor: theme.dangerBg, borderColor: theme.dangerInk },
                      ]}
                    >
                      <Text style={[styles.keyPillText, { color: theme.dangerInk }]}>
                        Clear VM files
                      </Text>
                    </Pressable>
                  ) : null}
                </View>
              </View>

              {confirmClearFiles ? (
                <View
                  style={[
                    styles.confirmBox,
                    { backgroundColor: theme.dangerBg, borderColor: theme.dangerInk },
                  ]}
                >
                  <Text style={[styles.confirmTitle, { color: theme.dangerInk }]}>
                    Clear all files in /workspace?
                  </Text>
                  <Text style={[styles.confirmSub, { color: theme.dangerInk }]}>
                    This permanently deletes all workspace files inside this Cloud VM.
                  </Text>
                  <View style={styles.quickKeysRow}>
                    <Pressable
                      accessibilityRole="button"
                      onPress={() => setConfirmClearFiles(false)}
                      style={[
                        styles.keyPill,
                        { backgroundColor: theme.surface, borderColor: theme.lineStrong },
                      ]}
                    >
                      <Text style={[styles.keyPillText, { color: theme.ink }]}>
                        Cancel
                      </Text>
                    </Pressable>
                    <Pressable
                      accessibilityRole="button"
                      disabled={clearingFiles}
                      onPress={() => {
                        void handleClearFilesConfirmed();
                      }}
                      style={[
                        styles.keyPill,
                        { backgroundColor: theme.dangerInk, borderColor: theme.dangerInk },
                      ]}
                    >
                      <Text style={[styles.keyPillText, { color: theme.canvas }]}>
                        {clearingFiles ? "Clearing..." : "Confirm clear"}
                      </Text>
                    </Pressable>
                  </View>
                </View>
              ) : null}

              {filesError ? (
                <View style={[styles.errorBox, { backgroundColor: theme.dangerBg }]}>
                  <Text style={[styles.errorText, { color: theme.dangerInk }]}>
                    {filesError}
                  </Text>
                </View>
              ) : null}

              {filesLoading && !filesResult ? (
                <View style={styles.termEmptyWrap}>
                  <ActivityIndicator color={theme.ink} size="small" />
                  <Text style={[styles.emptyText, { color: theme.muted }]}>
                    Loading workspace files...
                  </Text>
                </View>
              ) : !filesResult || filesResult.entries.length === 0 ? (
                <View style={styles.termEmptyWrap}>
                  <Text style={[styles.emptyText, { color: theme.muted }]}>
                    Workspace directory is empty.
                  </Text>
                </View>
              ) : (
                <View style={styles.filesList}>
                  {filesResult.entries.map((entry) => (
                    <Pressable
                      key={`${filesPath}/${entry.name}`}
                      disabled={!entry.is_dir}
                      onPress={() => {
                        if (!entry.is_dir) return;
                        const nextPath = filesPath
                          ? `${filesPath}/${entry.name}`
                          : entry.name;
                        void loadFiles(nextPath);
                      }}
                      style={[
                        styles.fileRow,
                        { backgroundColor: theme.canvas, borderColor: theme.line },
                      ]}
                    >
                      <Text
                        numberOfLines={1}
                        style={[styles.fileName, { color: theme.ink }]}
                      >
                        {entry.is_dir ? `📁 ${entry.name}/` : `📄 ${entry.name}`}
                      </Text>
                      <Text style={[styles.fileSize, { color: theme.muted }]}>
                        {entry.is_dir
                          ? "Folder"
                          : entry.size >= 1024
                            ? `${(entry.size / 1024).toFixed(1)} KB`
                            : `${entry.size} B`}
                      </Text>
                    </Pressable>
                  ))}
                </View>
              )}
            </ScrollView>
          ) : tab === "vault" ? (
            <ScrollView
              style={styles.bodyScroll}
              contentContainerStyle={styles.bodyContent}
              keyboardShouldPersistTaps="handled"
            >
              <Text style={[styles.hintText, { color: theme.soft }]}>
                Per-user encrypted Vault secrets are masked by default and synced
                to Eigna Cloud via /run/eigna-vault.env.
              </Text>
              <VaultSecretsEditor
                secrets={vaultSecrets}
                syncing={vaultSyncing}
                syncLabel="Sync to Eigna Cloud"
                onSaveSecret={async (key, val) => {
                  await onSaveVaultSecret?.(key, val);
                }}
                onDeleteSecret={async (key) => {
                  await onDeleteVaultSecret?.(key);
                }}
                onSyncSecrets={onSyncVaultToVm ? handleSyncVaultNow : undefined}
              />
              {vaultNotice ? (
                <View style={[styles.errorBox, { backgroundColor: theme.infoBg }]}>
                  <Text style={[styles.errorText, { color: theme.infoInk }]}>
                    {vaultNotice}
                  </Text>
                </View>
              ) : null}
            </ScrollView>
          ) : tab === "routines" ? (
            <ScrollView
              style={styles.bodyScroll}
              contentContainerStyle={styles.bodyContent}
              keyboardShouldPersistTaps="handled"
            >
              <View style={styles.termTopRow}>
                <Text style={[styles.emptyTitle, { color: theme.ink }]}>
                  Routines for {targetDisplayName}
                </Text>
                <View
                  style={[
                    styles.regionChip,
                    { backgroundColor: theme.surface2, borderColor: theme.line },
                  ]}
                >
                  <Text style={[styles.regionText, { color: theme.soft }]}>
                    {scopedRoutines.length}{" "}
                    {scopedRoutines.length === 1 ? "routine" : "routines"}
                  </Text>
                </View>
              </View>

              <View
                style={[
                  styles.routineCreatorCard,
                  { backgroundColor: theme.surface2, borderColor: theme.line },
                ]}
              >
                <TextInput
                  value={routineSentence}
                  onChangeText={(txt) => {
                    setRoutineSentence(txt);
                    if (routineFeedback) setRoutineFeedback(null);
                  }}
                  placeholder="Every 30 minutes check Gmail and draft replies"
                  placeholderTextColor={theme.muted}
                  returnKeyType="done"
                  style={[
                    styles.urlInput,
                    {
                      backgroundColor: theme.canvas,
                      borderColor: theme.line,
                      color: theme.ink,
                    },
                  ]}
                />
                <View style={styles.quickKeysRow}>
                  {ROUTINE_CADENCE_PRESETS.map((preset) => {
                    const activePreset = routineSentence
                      .trim()
                      .toLowerCase()
                      .startsWith(preset.prefix.toLowerCase());
                    return (
                      <Pressable
                        key={preset.label}
                        accessibilityRole="button"
                        onPress={() => {
                          setRoutineSentence((cur) =>
                            applyRoutineCadencePreset(
                              cur,
                              preset.prefix,
                              preset.defaultSentence
                            )
                          );
                          setRoutineFeedback(null);
                        }}
                        style={[
                          styles.keyPill,
                          {
                            backgroundColor: activePreset
                              ? theme.accent
                              : theme.canvas,
                            borderColor: activePreset
                              ? theme.accent
                              : theme.line,
                          },
                        ]}
                      >
                        <Text
                          style={[
                            styles.keyPillText,
                            {
                              color: activePreset
                                ? theme.accentInk
                                : theme.soft,
                            },
                          ]}
                        >
                          {preset.label}
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>

                {routineFeedback && routineFeedback.kind === "refused" ? (
                  <View
                    style={[styles.errorBox, { backgroundColor: theme.dangerBg }]}
                  >
                    <Text style={[styles.errorText, { color: theme.dangerInk }]}>
                      {routineFeedback.detail} {routineFeedback.fix}
                    </Text>
                  </View>
                ) : routineFeedback && routineFeedback.kind === "needs_more" ? (
                  <View
                    style={[styles.errorBox, { backgroundColor: theme.warnBg }]}
                  >
                    <Text style={[styles.errorText, { color: theme.warnInk }]}>
                      Add a schedule: {routineFeedback.missing}
                    </Text>
                  </View>
                ) : routineFeedback && routineFeedback.kind === "not_routine" ? (
                  <View
                    style={[styles.errorBox, { backgroundColor: theme.sunk }]}
                  >
                    <Text style={[styles.errorText, { color: theme.soft }]}>
                      Include a schedule like "Every 30 minutes" or tap a preset above.
                    </Text>
                  </View>
                ) : null}

                <View style={styles.termTopRow}>
                  <Text style={[styles.hintText, { color: theme.muted }]}>
                    24/7 synced routine
                  </Text>
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => {
                      const reading = readRoutineSentence(routineSentence);
                      if (reading.kind === "ready") {
                        onCreateRoutine?.(
                          reading.draft,
                          isGroupMode && groupId
                            ? { kind: "group", groupId }
                            : { kind: "bot", botId }
                        );
                        setRoutineSentence("");
                        setRoutineFeedback(null);
                      } else {
                        setRoutineFeedback(reading);
                      }
                    }}
                    style={[
                      styles.smallPrimaryBtn,
                      { backgroundColor: theme.accent },
                    ]}
                  >
                    <Text
                      style={[styles.smallBtnText, { color: theme.accentInk }]}
                    >
                      Add routine
                    </Text>
                  </Pressable>
                </View>
              </View>

              {scopedRoutines.length === 0 ? (
                <Text style={[styles.emptyText, { color: theme.muted }]}>
                  No routines for {targetDisplayName} yet. Pick a cadence preset above to create one.
                </Text>
              ) : (
                <View style={styles.filesList}>
                  {scopedRoutines.map((rtn) => (
                    <View
                      key={rtn.id}
                      style={[
                        styles.routineCard,
                        { backgroundColor: theme.canvas, borderColor: theme.line },
                      ]}
                    >
                      <View style={styles.termTopRow}>
                        <Text
                          numberOfLines={2}
                          style={[
                            styles.fileName,
                            { color: theme.ink, flex: 1 },
                          ]}
                        >
                          {rtn.title}
                        </Text>
                        <View
                          style={[
                            styles.regionChip,
                            {
                              backgroundColor: rtn.enabled
                                ? theme.okBg
                                : theme.sunk,
                            },
                          ]}
                        >
                          <Text
                            style={[
                              styles.regionText,
                              {
                                color: rtn.enabled ? theme.okInk : theme.muted,
                              },
                            ]}
                          >
                            {rtn.enabled ? "Active" : "Paused"}
                          </Text>
                        </View>
                      </View>
                      <Text style={[styles.hintText, { color: theme.soft }]}>
                        {rtn.schedule} ·{" "}
                        {rtn.lastRunAt
                          ? `Last run: ${rtn.lastRunAt} (${rtn.lastRunStatus ?? "ran"})`
                          : "Not run yet"}
                      </Text>
                      {rtn.lastSummary ? (
                        <Text style={[styles.hintText, { color: theme.muted }]}>
                          {rtn.lastSummary}
                        </Text>
                      ) : null}
                      <View style={styles.quickKeysRow}>
                        <Pressable
                          accessibilityRole="button"
                          onPress={() => {
                            onRunRoutineNow?.(rtn.id);
                            onClose();
                          }}
                          style={[
                            styles.keyPill,
                            {
                              backgroundColor: theme.accent,
                              borderColor: theme.accent,
                            },
                          ]}
                        >
                          <Text
                            style={[
                              styles.keyPillText,
                              { color: theme.accentInk },
                            ]}
                          >
                            Run now
                          </Text>
                        </Pressable>
                        <Pressable
                          accessibilityRole="button"
                          onPress={() => onToggleRoutine?.(rtn.id)}
                          style={[
                            styles.keyPill,
                            {
                              backgroundColor: theme.surface2,
                              borderColor: theme.line,
                            },
                          ]}
                        >
                          <Text
                            style={[styles.keyPillText, { color: theme.ink }]}
                          >
                            {rtn.enabled ? "Pause" : "Enable"}
                          </Text>
                        </Pressable>
                        <Pressable
                          accessibilityRole="button"
                          onPress={() => onDeleteRoutine?.(rtn.id)}
                          style={[
                            styles.keyPill,
                            {
                              backgroundColor: theme.dangerBg,
                              borderColor: theme.dangerBg,
                            },
                          ]}
                        >
                          <Text
                            style={[
                              styles.keyPillText,
                              { color: theme.dangerInk },
                            ]}
                          >
                            Delete
                          </Text>
                        </Pressable>
                      </View>
                    </View>
                  ))}
                </View>
              )}
            </ScrollView>
          ) : (
            <ScrollView
              style={styles.bodyScroll}
              contentContainerStyle={styles.bodyContent}
            >
              <View style={styles.termTopRow}>
                <Text style={[styles.emptyTitle, { color: theme.ink }]}>
                  {targetDisplayName} chats ({botConversations.length})
                </Text>
                {onNewChat ? (
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => {
                      onNewChat();
                      onClose();
                    }}
                    style={[styles.smallPrimaryBtn, { backgroundColor: theme.accent }]}
                  >
                    <Text style={[styles.smallBtnText, { color: theme.accentInk }]}>
                      + New chat
                    </Text>
                  </Pressable>
                ) : null}
              </View>
              {botConversations.length === 0 ? (
                <Text style={[styles.emptyText, { color: theme.muted }]}>
                  No conversations with this Bot yet.
                </Text>
              ) : (
                <View style={styles.filesList}>
                  {botConversations.map((conv) => {
                    const active = conv.id === selectedConversationId;
                    return (
                      <Pressable
                        key={conv.id}
                        accessibilityRole="button"
                        onPress={() => {
                          onSelectConversation?.(conv.id);
                          onClose();
                        }}
                        style={[
                          styles.chatRow,
                          {
                            backgroundColor: active ? theme.surface2 : theme.canvas,
                            borderColor: active ? theme.accent : theme.line,
                          },
                        ]}
                      >
                        <View style={styles.chatRowCopy}>
                          <Text
                            numberOfLines={1}
                            style={[styles.fileName, { color: theme.ink }]}
                          >
                            {conv.title}
                          </Text>
                          <Text
                            numberOfLines={1}
                            style={[styles.fileSize, { color: theme.muted }]}
                          >
                            {conv.preview}
                          </Text>
                        </View>
                        <Text style={[styles.fileSize, { color: theme.muted }]}>
                          {conv.updatedAt}
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>
              )}
            </ScrollView>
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
  sheetFullscreen: {
    height: "100%",
    maxHeight: "100%",
    maxWidth: "100%",
    borderTopLeftRadius: 0,
    borderTopRightRadius: 0,
    borderWidth: 0,
    paddingTop: 12,
  },
  fullscreenScreenRoot: {
    flex: 1,
    padding: 12,
    gap: 8,
  },
  screenToolbarRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    flexWrap: "wrap",
    gap: 8,
  },
  screenToolbarLeft: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  fullscreenToggleBtn: {
    paddingHorizontal: 12,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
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
  tabScroll: {
    borderBottomWidth: 1,
    flexGrow: 0,
  },
  tabRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    paddingHorizontal: 16,
    paddingVertical: 10,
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
    position: "relative",
  },
  viewportCardFullscreen: {
    width: "100%",
    flex: 1,
    minHeight: 280,
    borderRadius: RADII.md,
    borderWidth: 1,
    overflow: "hidden",
    position: "relative",
  },
  floatingExpandBtn: {
    position: "absolute",
    top: 8,
    right: 8,
    width: 32,
    height: 32,
    borderRadius: 8,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  floatingExpandText: {
    fontFamily: FONTS.semibold,
    fontSize: 15,
    lineHeight: 17,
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
  confirmBox: {
    borderRadius: RADII.md,
    borderWidth: 1,
    padding: 12,
    gap: 8,
  },
  confirmTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  confirmSub: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 17,
  },
  filesList: {
    gap: 7,
  },
  fileRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    paddingHorizontal: 12,
    paddingVertical: 10,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  fileName: {
    flex: 1,
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  fileSize: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  chatRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    paddingHorizontal: 12,
    paddingVertical: 10,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  chatRowCopy: {
    flex: 1,
    minWidth: 0,
    gap: 2,
  },
  routineCreatorCard: {
    borderRadius: RADII.lg,
    borderWidth: 1,
    padding: 12,
    gap: 10,
  },
  routineCard: {
    borderRadius: RADII.md,
    borderWidth: 1,
    padding: 12,
    gap: 8,
  },
});
