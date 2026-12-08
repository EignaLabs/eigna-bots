import React, { useEffect, useRef, useState } from "react";
import {
  ActivityIndicator,
  Animated,
  Image,
  KeyboardAvoidingView,
  Linking,
  NativeModules,
  Platform,
  Pressable,
  ScrollView,
  Share,
  StyleSheet,
  Text,
  View,
} from "react-native";
import { Avatar } from "../components/Avatar";
import { CloudVmSheet, CloudVmSheetTab } from "../components/CloudVmSheet";
import {
  RoutineDraft,
  routinesForBot,
  routinesForGroup,
} from "../lib/routines";
import { Composer } from "../components/Composer";
import { HarnessBrandIcon } from "../components/HarnessBrandIcon";
import { ModelPickerSheet } from "../components/ModelPickerSheet";
import { avatarMetaFor } from "../data/avatars";
import {
  ActiveMediaGeneration,
  AppState,
  botPlacementDisplayLabel,
  BotHandoffEvent,
  buildReplyQuote,
  compactReceiptLabel,
  CoWorkerModelChoice,
  DEFAULT_BOT_VOICE_ID,
  displayVoiceLabelForBot,
  effectiveBindingForConversation,
  effectiveModelLabelForConversation,
  GeneratedMediaAttachment,
  generatedMediaBadgeLabel,
  inlineVideoDimensions,
  mediaSkeletonDimensions,
  observationForMessage,
  parseProgressPercent,
  pendingApprovalsForConversation,
  pendingSpawnProposalsForConversation,
  ReplyQuote,
  skeletonStatusLabel,
} from "../lib/appState";
import {
  ClearCloudVmFilesResult,
  CloudVmFilesResult,
  CloudVmInputPayload,
  CloudVmScreenSnapshot,
  CloudVmTerminalResult,
} from "../lib/cloudVms";
import { parseMarkdownMessageBlocks } from "../lib/markdownTables";
import { buildSlashCommands, SlashCommandItem } from "../lib/slashCommands";
import { VoicePlaybackPhase } from "../lib/voicePlayback";
import { resolveActiveModelId, resolveEffortEngineKind } from "../lib/effortBar";
import {
  effectiveSpawnDecision,
  spawnDecisionBadgeLabel,
} from "../lib/botSpawner";
import {
  DEFAULT_DUPLEX_MODEL_ID,
  DEFAULT_EIGNA_MODEL_ID,
  ReasoningEffort,
  SpeedTier,
} from "../lib/gatewayApi";
import {
  AUDIO_TRANSCRIPTION_NOTICE,
  capabilitiesForModel,
  effectiveMediaMode,
  isVideoEditMode,
  LIVE_DUPLEX_SELECTED_NOTICE,
  MediaGenMode,
  validateLiveDuplex,
  validateVideoEditSubmission,
  VideoDurationSeconds,
} from "../modelCapabilities";
import { stripBase64DataUriPrefix } from "../videoApi";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

export interface SendMessageOptions {
  mediaMode?: MediaGenMode | null;
  videoSize?: string;
  videoSeconds?: VideoDurationSeconds;
  referenceImageB64?: string | null;
  referenceImageUri?: string | null;
  referenceImageName?: string | null;
  referenceVideoB64?: string | null;
  consentConfirmed?: boolean;
  keepSourceAudio?: boolean;
  replyTo?: ReplyQuote | null;
  duplexVoice?: boolean;
}

interface ChatScreenProps {
  state: AppState;
  pickerOpen: boolean;
  onClosePicker: () => void;
  defaultExpandThinking?: boolean;
  onSendMessage: (text: string, options?: SendMessageOptions) => void;
  onDecideApproval: (approvalId: string, approve: boolean) => void;
  onToggleHelpful: (messageId: string) => void;
  onSelectModelChoice: (conversationId: string, choice: CoWorkerModelChoice) => void;
  onSelectReasoningEffort: (coworkerId: string, effort: ReasoningEffort) => void;
  onSelectSpeedTier?: (coworkerId: string, tier: SpeedTier) => void;
  onOpenHarnesses: () => void;
  onOpenDevices?: () => void;
  onSwitchToBaseModel: () => void;
  onTriggerSpawnFromText: (text: string) => void;
  onCreateBotFromProposal: (proposalId: string) => void;
  onSwitchProposalChoice: (proposalId: string) => void;
  onDismissProposal: (proposalId: string) => void;
  onSetLearningFeedback: (
    obsOrMsgId: string,
    accepted: boolean,
    skipped: boolean
  ) => void;
  onOpenHandoffTarget?: (event: BotHandoffEvent) => void;
  onOpenCreateGroup?: (preselectBotId?: string) => void;
  onEditBot?: (botId: string) => void;
  onOpenForge?: () => void;
  onNewChatForBot?: (botId: string) => void;
  onSelectConversation?: (conversationId: string) => void;
  messageVoicePhaseFor?: (messageId: string) => VoicePlaybackPhase;
  onPlayMessageVoice?: (messageId: string, text: string, voiceId: string) => void;
  cloudVmSheetOpen?: boolean;
  onOpenCloudVmSheet?: () => void;
  onCloseCloudVmSheet?: () => void;
  busyCloudBotIds?: Record<string, "waking" | "pausing">;
  onWakeCloudVm?: (botId: string) => Promise<void>;
  onPauseCloudVm?: (botId: string) => Promise<void>;
  onFetchCloudVmScreen?: (botId: string) => Promise<CloudVmScreenSnapshot>;
  onSendCloudVmInput?: (
    botId: string,
    payload: CloudVmInputPayload
  ) => Promise<CloudVmScreenSnapshot>;
  onRunCloudVmTerminal?: (
    botId: string,
    command: string
  ) => Promise<CloudVmTerminalResult>;
  onOpenZedCloudVm?: (botId: string) => Promise<void>;
  onListCloudVmFiles?: (
    botId: string,
    subpath?: string
  ) => Promise<CloudVmFilesResult>;
  onClearCloudVmFiles?: (botId: string) => Promise<ClearCloudVmFilesResult>;
  onSaveVaultSecret?: (key: string, value: string) => Promise<void>;
  onDeleteVaultSecret?: (key: string) => Promise<void>;
  onSyncVaultToCloudVm?: (botId: string) => Promise<void>;
  onCreateRoutine?: (
    draft: RoutineDraft,
    target: { kind: "bot"; botId: string } | { kind: "group"; groupId: string }
  ) => void;
  onToggleRoutine?: (routineId: string) => void;
  onRunRoutineNow?: (routineId: string) => void;
  onDeleteRoutine?: (routineId: string) => void;
}

export const ChatScreen: React.FC<ChatScreenProps> = ({
  state,
  pickerOpen,
  onClosePicker,
  defaultExpandThinking = false,
  onSendMessage,
  onDecideApproval,
  onToggleHelpful,
  onSelectModelChoice,
  onSelectReasoningEffort,
  onSelectSpeedTier,
  onOpenHarnesses,
  onOpenDevices,
  onSwitchToBaseModel,
  onTriggerSpawnFromText,
  onCreateBotFromProposal,
  onSwitchProposalChoice,
  onDismissProposal,
  onSetLearningFeedback,
  onOpenHandoffTarget,
  onOpenCreateGroup,
  onEditBot,
  onOpenForge,
  onNewChatForBot,
  onSelectConversation,
  messageVoicePhaseFor,
  onPlayMessageVoice,
  cloudVmSheetOpen,
  onOpenCloudVmSheet,
  onCloseCloudVmSheet,
  busyCloudBotIds,
  onWakeCloudVm,
  onPauseCloudVm,
  onFetchCloudVmScreen,
  onSendCloudVmInput,
  onRunCloudVmTerminal,
  onOpenZedCloudVm,
  onListCloudVmFiles,
  onClearCloudVmFiles,
  onSaveVaultSecret,
  onDeleteVaultSecret,
  onSyncVaultToCloudVm,
  onCreateRoutine,
  onToggleRoutine,
  onRunRoutineNow,
  onDeleteRoutine,
}) => {
  const { theme } = useTheme();
  const [draft, setDraft] = useState("");
  const [mediaMode, setMediaMode] = useState<MediaGenMode>("video");
  const [videoSize, setVideoSize] = useState("480x832");
  const [videoSeconds, setVideoSeconds] = useState<VideoDurationSeconds>(3);
  const [refImageName, setRefImageName] = useState<string | null>(null);
  const [refImageUri, setRefImageUri] = useState<string | null>(null);
  const [refImageB64, setRefImageB64] = useState<string | null>(null);
  const [refVideoName, setRefVideoName] = useState<string | null>(null);
  const [refVideoB64, setRefVideoB64] = useState<string | null>(null);
  const [performerConsentConfirmed, setPerformerConsentConfirmed] = useState(false);
  const [keepSourceAudio, setKeepSourceAudio] = useState(true);
  const [liveDuplexActive, setLiveDuplexActive] = useState(false);
  const [voiceDictationActive, setVoiceDictationActive] = useState(false);
  const [composerNotice, setComposerNotice] = useState<string | null>(null);
  const [pendingReply, setPendingReply] = useState<ReplyQuote | null>(null);
  const [copiedMsgId, setCopiedMsgId] = useState<string | null>(null);
  const copiedTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [expandedThinking, setExpandedThinking] = useState<
    Record<string, boolean>
  >({});
  const shimmerPulse = useRef(new Animated.Value(0.45)).current;

  useEffect(() => {
    if (!state.thinking) {
      shimmerPulse.setValue(0.45);
      return;
    }
    const loop = Animated.loop(
      Animated.sequence([
        Animated.timing(shimmerPulse, {
          toValue: 1,
          duration: 750,
          useNativeDriver: true,
        }),
        Animated.timing(shimmerPulse, {
          toValue: 0.45,
          duration: 750,
          useNativeDriver: true,
        }),
      ])
    );
    loop.start();
    return () => loop.stop();
  }, [state.thinking, shimmerPulse]);

  const toggleThinking = (msgId: string) => {
    setExpandedThinking((prev) => ({
      ...prev,
      [msgId]: !(prev[msgId] ?? defaultExpandThinking),
    }));
  };

  const activeConv =
    state.conversations.find((c) => c.id === state.selectedConversationId) ??
    state.conversations[0];
  const activeGroupId = state.activeGroupId ?? activeConv?.groupId ?? null;
  const activeGroup = activeGroupId
    ? state.groups.find((g) => g.id === activeGroupId) ?? null
    : null;
  const activeGroupMembers = activeGroup
    ? activeGroup.memberBotIds
        .map((id) => state.coworkers.find((c) => c.id === id))
        .filter((c): c is NonNullable<typeof c> => Boolean(c))
    : [];
  const activeCw =
    state.coworkers.find(
      (c) => c.id === (activeConv?.coworkerId ?? state.selectedCoworkerId)
    ) ?? state.coworkers[0];
  const isOrchestrator = Boolean(activeCw.isOrchestrator);

  const messages = activeConv
    ? state.messagesByConversation[activeConv.id] ?? []
    : [];
  const pendingApprovals = activeConv
    ? pendingApprovalsForConversation(state, activeConv.id)
    : [];
  const pendingSpawns = activeConv
    ? pendingSpawnProposalsForConversation(state, activeConv.id)
    : [];

  const meta = avatarMetaFor(activeCw.outfitId);
  const activeConvId = activeConv?.id ?? state.selectedConversationId;
  const modelLabel = effectiveModelLabelForConversation(state, activeConvId);
  const activeChoice = effectiveBindingForConversation(state, activeConvId).choice;
  const activeEngineKind = resolveEffortEngineKind(activeChoice, state.harnesses);
  const activeModelId = resolveActiveModelId(activeChoice, state.harnesses);
  const matchedEignaModel =
    activeEngineKind === "eigna"
      ? state.models.find((m) => m.id === activeModelId)
      : undefined;
  const activeCapabilities =
    matchedEignaModel?.capabilities ??
    capabilitiesForModel(activeEngineKind, activeModelId, {
      eignaBusiness: matchedEignaModel?.business ?? matchedEignaModel?.kind ?? null,
    });
  const [localVmSheetOpen, setLocalVmSheetOpen] = useState(false);
  const [sheetInitialTab, setSheetInitialTab] = useState<CloudVmSheetTab | undefined>(
    undefined
  );
  const effectiveVmSheetOpen =
    cloudVmSheetOpen !== undefined ? cloudVmSheetOpen : localVmSheetOpen;
  const openVmSheet = (tab?: CloudVmSheetTab) => {
    setSheetInitialTab(tab);
    if (onOpenCloudVmSheet) {
      onOpenCloudVmSheet();
    } else {
      setLocalVmSheetOpen(true);
    }
  };
  const closeVmSheet = () => {
    if (onCloseCloudVmSheet) {
      onCloseCloudVmSheet();
    } else {
      setLocalVmSheetOpen(false);
    }
  };

  const scopedRoutines = activeGroup
    ? routinesForGroup(state.routines, activeGroup.id)
    : routinesForBot(state.routines, activeCw.id);
  const scopedConversations = activeGroup
    ? state.conversations.filter((c) => c.groupId === activeGroup.id)
    : state.conversations.filter(
        (c) => c.coworkerId === activeCw.id && !c.groupId
      );

  const activePlacementBadge = botPlacementDisplayLabel(state, activeCw.id);
  const canOpenCloudVm =
    activePlacementBadge.isCloudVm &&
    activePlacementBadge.cloudState !== "upgrade_required" &&
    Boolean(onFetchCloudVmScreen && onSendCloudVmInput && onRunCloudVmTerminal);
  const activeCloudBusy = busyCloudBotIds?.[activeCw.id] ?? null;
  const activeCloudVmView = state.cloudVmsByBotId[activeCw.id] ?? null;

  const activeMediaMode = effectiveMediaMode(activeCapabilities, mediaMode);

  const stageReferenceImageDataUrl = (dataUrl: string, filename: string) => {
    const cleanB64 = stripBase64DataUriPrefix(dataUrl);
    if (!cleanB64) return;
    setRefImageName(filename || "pasted.png");
    setRefImageUri(dataUrl);
    setRefImageB64(cleanB64);
    setComposerNotice(null);
  };

  const clearReferenceImage = () => {
    setRefImageName(null);
    setRefImageUri(null);
    setRefImageB64(null);
  };

  useEffect(() => {
    setPendingReply(null);
  }, [activeConvId]);

  useEffect(() => {
    return () => {
      if (copiedTimerRef.current) {
        clearTimeout(copiedTimerRef.current);
      }
    };
  }, []);

  const handleCopyMessageText = (msgId: string, text: string) => {
    const clean = text.trim();
    if (!clean) return;
    const markCopied = () => {
      setCopiedMsgId(msgId);
      if (copiedTimerRef.current) clearTimeout(copiedTimerRef.current);
      copiedTimerRef.current = setTimeout(() => setCopiedMsgId(null), 1800);
    };
    if (
      typeof navigator !== "undefined" &&
      navigator.clipboard &&
      typeof navigator.clipboard.writeText === "function"
    ) {
      void navigator.clipboard.writeText(text).then(markCopied, markCopied);
      return;
    }
    if (
      typeof document !== "undefined" &&
      typeof document.execCommand === "function"
    ) {
      const el = document.createElement("textarea");
      el.value = text;
      el.style.position = "fixed";
      el.style.opacity = "0";
      document.body.appendChild(el);
      el.select();
      try {
        document.execCommand("copy");
      } catch {
        // ignore fallback copy errors
      }
      document.body.removeChild(el);
      markCopied();
      return;
    }
    if (
      NativeModules?.Clipboard &&
      typeof NativeModules.Clipboard.setString === "function"
    ) {
      NativeModules.Clipboard.setString(text);
      markCopied();
      return;
    }
    void Share.share({ message: text }).then(markCopied, () => {});
  };

  useEffect(() => {
    if (typeof window === "undefined" || typeof FileReader === "undefined") {
      return;
    }
    const stageImageFile = (file: File) => {
      const reader = new FileReader();
      reader.onload = () => {
        if (typeof reader.result === "string") {
          stageReferenceImageDataUrl(
            reader.result,
            file.name || `pasted-${Date.now()}.png`
          );
        }
      };
      reader.readAsDataURL(file);
    };
    const onPaste = (event: Event) => {
      const clipEvent = event as ClipboardEvent;
      const items = clipEvent.clipboardData?.items;
      if (!items) return;
      for (let i = 0; i < items.length; i += 1) {
        const item = items[i];
        if (item.type.startsWith("image/")) {
          const file = item.getAsFile();
          if (!file) continue;
          stageImageFile(file);
          clipEvent.preventDefault();
          break;
        }
      }
    };
    const onDragOver = (event: Event) => {
      const dragEvent = event as DragEvent;
      if (dragEvent.dataTransfer?.types?.includes("Files")) {
        dragEvent.preventDefault();
      }
    };
    const onDrop = (event: Event) => {
      const dragEvent = event as DragEvent;
      const files = dragEvent.dataTransfer?.files;
      if (!files || files.length === 0) return;
      for (let i = 0; i < files.length; i += 1) {
        const file = files[i];
        if (file.type.startsWith("image/")) {
          stageImageFile(file);
          dragEvent.preventDefault();
          break;
        }
      }
    };
    window.addEventListener("paste", onPaste);
    window.addEventListener("dragover", onDragOver);
    window.addEventListener("drop", onDrop);
    return () => {
      window.removeEventListener("paste", onPaste);
      window.removeEventListener("dragover", onDragOver);
      window.removeEventListener("drop", onDrop);
    };
  }, []);

  const handlePickReferenceImage = () => {
    if (typeof document === "undefined" || typeof FileReader === "undefined") {
      setComposerNotice("Attach a photo from your device library to use as a reference image.");
      return;
    }
    const input = document.createElement("input");
    input.type = "file";
    input.accept = "image/*";
    input.onchange = () => {
      const file = input.files?.[0];
      if (!file) return;
      const reader = new FileReader();
      reader.onload = () => {
        if (typeof reader.result === "string") {
          stageReferenceImageDataUrl(reader.result, file.name);
        }
      };
      reader.readAsDataURL(file);
    };
    input.click();
  };

  const handleSend = () => {
    const clean = draft.trim();
    if (state.thinking) return;
    const sendOptions: SendMessageOptions = {
      mediaMode: activeMediaMode,
      videoSize,
      videoSeconds,
      referenceImageB64: refImageB64,
      referenceImageUri: refImageUri,
      referenceImageName: refImageName,
      referenceVideoB64: refVideoB64,
      consentConfirmed: performerConsentConfirmed,
      keepSourceAudio,
      replyTo: pendingReply,
      duplexVoice: liveDuplexActive,
    };
    if (activeMediaMode && isVideoEditMode(activeMediaMode)) {
      const check = validateVideoEditSubmission({
        mode: activeMediaMode,
        referenceVideoB64: refVideoB64,
        consentConfirmed: performerConsentConfirmed,
      });
      if (!check.ok) {
        setComposerNotice(check.error);
        return;
      }
      setComposerNotice(null);
      setDraft("");
      setPendingReply(null);
      clearReferenceImage();
      setRefVideoName(null);
      setRefVideoB64(null);
      setPerformerConsentConfirmed(false);
      onSendMessage(
        clean ||
          `${activeMediaMode === "motion" ? "Motion transfer" : "Character swap"} · [Ref video: ${refVideoName ?? "clip.mp4"}]`,
        sendOptions
      );
      return;
    }
    if (!clean && !refImageB64) return;
    setComposerNotice(null);
    setDraft("");
    setPendingReply(null);
    clearReferenceImage();
    onSendMessage(clean || "Reference image", sendOptions);
  };

  const activeBotVoiceId = activeCw.voiceId?.trim() || DEFAULT_BOT_VOICE_ID;
  const activeBotVoiceLabel =
    state.botVoices.find((v) => v.id === activeBotVoiceId)?.name ??
    displayVoiceLabelForBot(activeBotVoiceId);
  const botConversations = state.conversations.filter(
    (c) => c.coworkerId === activeCw.id && !c.groupId
  );
  const slashCommands = buildSlashCommands({
    botName: activeCw.name,
    inheritHostSkills: activeCw.inheritHostSkills ?? true,
    hasCloudVm: canOpenCloudVm,
  });

  const handleSelectSlashCommand = (cmd: SlashCommandItem) => {
    switch (cmd.action) {
      case "toggle_voice":
        setDraft("");
        setLiveDuplexActive((prev) => !prev);
        break;
      case "open_vm":
        setDraft("");
        if (canOpenCloudVm) openVmSheet();
        break;
      case "edit_bot":
        setDraft("");
        onEditBot?.(activeCw.id);
        break;
      case "new_chat":
        setDraft("");
        onNewChatForBot?.(activeCw.id);
        break;
      case "new_bot":
        setDraft("");
        onOpenForge?.();
        break;
      case "insert_prompt":
        setDraft(cmd.promptTemplate ?? "");
        break;
    }
  };

  const renderMarkdownContent = (content: string) => {
    const blocks = parseMarkdownMessageBlocks(content);
    if (blocks.length === 0) return null;
    return (
      <View style={styles.markdownBlocksWrap}>
        {blocks.map((block, bIdx) => {
          if (block.type === "text") {
            return (
              <Text
                key={`md-txt-${bIdx}`}
                selectable
                style={[styles.assistantText, { color: theme.ink }]}
              >
                {block.text}
              </Text>
            );
          }
          return (
            <ScrollView
              key={`md-tbl-${bIdx}`}
              horizontal
              showsHorizontalScrollIndicator={false}
              style={[
                styles.tableCard,
                { backgroundColor: theme.surface1, borderColor: theme.lineStrong },
              ]}
            >
              <View>
                <View
                  style={[
                    styles.tableRow,
                    styles.tableHeaderRow,
                    {
                      backgroundColor: theme.surface2,
                      borderBottomColor: theme.lineStrong,
                    },
                  ]}
                >
                  {block.headers.map((header, hIdx) => (
                    <Text
                      key={`th-${hIdx}`}
                      style={[
                        styles.tableCell,
                        styles.tableHeaderCell,
                        {
                          color: theme.ink,
                          textAlign: block.alignments[hIdx] ?? "left",
                        },
                      ]}
                    >
                      {header}
                    </Text>
                  ))}
                </View>
                {block.rows.map((row, rIdx) => (
                  <View
                    key={`tr-${rIdx}`}
                    style={[
                      styles.tableRow,
                      rIdx % 2 === 1 ? { backgroundColor: theme.surface } : null,
                      rIdx < block.rows.length - 1
                        ? {
                            borderBottomWidth: 1,
                            borderBottomColor: theme.hairlineSubtle,
                          }
                        : null,
                    ]}
                  >
                    {row.map((cell, cIdx) => (
                      <Text
                        key={`td-${rIdx}-${cIdx}`}
                        selectable
                        style={[
                          styles.tableCell,
                          {
                            color: theme.soft,
                            textAlign: block.alignments[cIdx] ?? "left",
                          },
                        ]}
                      >
                        {cell}
                      </Text>
                    ))}
                  </View>
                ))}
              </View>
            </ScrollView>
          );
        })}
      </View>
    );
  };

  const renderHandoffs = (handoffs?: BotHandoffEvent[]) => {
    if (!handoffs || handoffs.length === 0) return null;
    return (
      <View style={styles.handoffList}>
        {handoffs.map((ev) => {
          const fromBot = state.coworkers.find((c) => c.id === ev.fromBotId);
          const toBot = ev.toBotId
            ? state.coworkers.find((c) => c.id === ev.toBotId)
            : undefined;
          const isRefused = ev.kind === "policyRefused" || ev.status === "refused";
          const isGroup = ev.kind === "groupCreated";
          const statusLabel =
            ev.status === "running"
              ? "Running"
              : isRefused
                ? "Blocked"
                : ev.kind === "botSpawned" || ev.kind === "groupCreated"
                  ? "Created"
                  : "Replied";
          const statusBg =
            ev.status === "running"
              ? theme.infoBg
              : isRefused
                ? theme.dangerBg
                : theme.okBg;
          const statusInk =
            ev.status === "running"
              ? theme.infoInk
              : isRefused
                ? theme.dangerInk
                : theme.okInk;
          const arrowColor = isRefused
            ? theme.dangerInk
            : isGroup
              ? theme.okInk
              : theme.infoInk;
          const canOpen = Boolean(
            onOpenHandoffTarget &&
              (ev.targetGroupId || ev.targetConversationId || ev.toBotId)
          );

          return (
            <View
              key={ev.id}
              style={[
                styles.handoffCard,
                {
                  backgroundColor: isRefused ? theme.dangerBg : theme.surface2,
                  borderColor: isRefused ? theme.dangerInk : theme.line,
                },
              ]}
            >
              <View style={styles.handoffTopRow}>
                <View style={styles.handoffFlow}>
                  <View
                    style={[
                      styles.handoffNode,
                      { backgroundColor: theme.canvas, borderColor: theme.line },
                    ]}
                  >
                    <Avatar
                      outfitId={fromBot?.outfitId ?? "b01"}
                      customAvatarB64={fromBot?.customAvatarB64}
                      size={18}
                    />
                    <Text
                      numberOfLines={1}
                      style={[styles.handoffNodeText, { color: theme.ink }]}
                    >
                      {ev.fromBotName}
                    </Text>
                  </View>

                  <View style={styles.handoffArrowWrap}>
                    <View
                      style={[styles.handoffArrowLine, { backgroundColor: arrowColor }]}
                    />
                    <Text style={[styles.handoffArrowHead, { color: arrowColor }]}>
                      ▶
                    </Text>
                  </View>

                  <View
                    style={[
                      styles.handoffNode,
                      { backgroundColor: theme.canvas, borderColor: theme.line },
                    ]}
                  >
                    {toBot ? (
                      <Avatar
                        outfitId={toBot.outfitId}
                        customAvatarB64={toBot.customAvatarB64}
                        size={18}
                      />
                    ) : null}
                    <Text
                      numberOfLines={1}
                      style={[styles.handoffNodeText, { color: theme.ink }]}
                    >
                      {ev.toName}
                    </Text>
                  </View>
                </View>

                <View
                  style={[styles.handoffStatusPill, { backgroundColor: statusBg }]}
                >
                  <Text style={[styles.handoffStatusText, { color: statusInk }]}>
                    {statusLabel}
                  </Text>
                </View>
              </View>

              <View style={styles.handoffFooterRow}>
                <Text
                  style={[
                    styles.handoffSummary,
                    { color: isRefused ? theme.dangerInk : theme.soft },
                  ]}
                >
                  {ev.summary}
                </Text>
                {canOpen ? (
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => onOpenHandoffTarget?.(ev)}
                    style={[
                      styles.handoffOpenBtn,
                      { backgroundColor: theme.canvas, borderColor: theme.lineStrong },
                    ]}
                  >
                    <Text style={[styles.handoffOpenText, { color: theme.ink }]}>
                      Open →
                    </Text>
                  </Pressable>
                ) : null}
              </View>
            </View>
          );
        })}
      </View>
    );
  };

  const renderGeneratedMedia = (asset?: GeneratedMediaAttachment | null) => {
    if (!asset) return null;
    const badge = generatedMediaBadgeLabel(asset);
    if (asset.kind === "image") {
      return (
        <View style={styles.inlineMediaWrap}>
          <Pressable
            accessibilityRole="button"
            onPress={() => {
              void Linking.openURL(asset.uri).catch(() => {});
            }}
            style={[
              styles.inlineImageCard,
              { backgroundColor: theme.sunk, borderColor: theme.line },
            ]}
          >
            <Image
              source={{ uri: asset.uri }}
              style={styles.inlineImageEl}
              resizeMode="contain"
            />
            <View style={styles.mediaOverlayTopRow}>
              <View style={styles.mediaOverlayBadge}>
                <Text style={styles.mediaOverlayBadgeText}>{badge}</Text>
              </View>
              <View style={styles.mediaOverlayBadge}>
                <Text style={styles.mediaOverlayModelText}>{asset.modelId}</Text>
              </View>
            </View>
          </Pressable>
          <View style={styles.inlineMediaActions}>
            <Pressable
              accessibilityRole="button"
              onPress={() => {
                void Linking.openURL(asset.uri).catch(() => {});
              }}
              style={[
                styles.inlineMediaActionBtn,
                { backgroundColor: theme.surface2, borderColor: theme.line },
              ]}
            >
              <Text style={[styles.inlineMediaActionText, { color: theme.ink }]}>
                Open
              </Text>
            </Pressable>
          </View>
        </View>
      );
    }

    const dims = inlineVideoDimensions(asset.size);
    return (
      <View style={styles.inlineMediaWrap}>
        <Pressable
          accessibilityRole="button"
          onPress={() => {
            void Linking.openURL(asset.uri).catch(() => {});
          }}
          style={[
            styles.inlineVideoCard,
            {
              width: dims.width,
              height: dims.height,
              borderColor: theme.line,
            },
          ]}
        >
          {asset.posterUri ? (
            <Image
              source={{ uri: asset.posterUri }}
              style={styles.inlineVideoPoster}
              resizeMode="cover"
            />
          ) : null}
          <View style={styles.mediaOverlayTopRow}>
            <View style={styles.mediaOverlayBadge}>
              <Text style={styles.mediaOverlayBadgeText}>{badge}</Text>
            </View>
            <View style={styles.mediaOverlayBadge}>
              <Text style={styles.mediaOverlayModelText}>{asset.modelId}</Text>
            </View>
          </View>
          <View style={styles.inlineVideoPlayCenter}>
            <View style={styles.inlineVideoPlayCircle}>
              <Text style={styles.inlineVideoPlayTriangle}>▶</Text>
            </View>
          </View>
        </Pressable>
        <View style={styles.inlineMediaActions}>
          <Pressable
            accessibilityRole="button"
            onPress={() => {
              void Linking.openURL(asset.uri).catch(() => {});
            }}
            style={[
              styles.inlineMediaActionBtn,
              { backgroundColor: theme.accent, borderColor: theme.accent },
            ]}
          >
            <Text style={[styles.inlineMediaActionText, { color: theme.accentInk }]}>
              Play with Audio
            </Text>
          </Pressable>
        </View>
      </View>
    );
  };

  const renderAssetSkeleton = (active: ActiveMediaGeneration) => {
    const label = skeletonStatusLabel(active);
    const pct = parseProgressPercent(state.mediaGenProgress);
    const modelTag = active.modelId || active.modelLabel;

    if (active.skeletonKind === "audio") {
      const bars = [14, 24, 18, 28, 12, 26, 20, 30, 16, 24, 14, 22];
      return (
        <View
          style={[
            styles.audioSkeletonCard,
            { backgroundColor: theme.surface2, borderColor: theme.line },
          ]}
        >
          <View style={styles.skeletonTopRow}>
            <Text style={[styles.skeletonStatusText, { color: theme.ink }]}>
              {label}
            </Text>
            <View style={[styles.skeletonModelPill, { backgroundColor: theme.sunk }]}>
              <Text style={[styles.skeletonModelText, { color: theme.soft }]}>
                {modelTag}
              </Text>
            </View>
          </View>
          <Animated.View
            style={[
              styles.audioWaveRow,
              { backgroundColor: theme.sunk, opacity: shimmerPulse },
            ]}
          >
            {bars.map((height, idx) => (
              <View
                key={`wave-${idx}`}
                style={[
                  styles.audioWaveBar,
                  { height, backgroundColor: theme.infoInk },
                ]}
              />
            ))}
          </Animated.View>
        </View>
      );
    }

    const dims = mediaSkeletonDimensions(active.skeletonKind, active.size);
    const badge =
      active.skeletonKind === "image"
        ? `IMAGE · ${active.size}`
        : active.mode === "motion"
          ? `MOTION · ${active.size}`
          : active.mode === "swap"
            ? `SWAP · ${active.size}`
            : `VIDEO · ${active.seconds ?? 3}s`;

    return (
      <View
        style={[
          styles.mediaSkeletonCard,
          {
            width: dims.width,
            height: dims.height,
            backgroundColor: theme.surface2,
            borderColor: theme.line,
          },
        ]}
      >
        <View style={styles.skeletonTopRow}>
          <View style={[styles.skeletonKindPill, { backgroundColor: theme.infoBg }]}>
            <Text style={[styles.skeletonKindText, { color: theme.infoInk }]}>
              {badge}
            </Text>
          </View>
          <View style={[styles.skeletonModelPill, { backgroundColor: theme.sunk }]}>
            <Text style={[styles.skeletonModelText, { color: theme.soft }]}>
              {modelTag}
            </Text>
          </View>
        </View>

        <Animated.View
          style={[
            styles.skeletonEmblemCircle,
            {
              backgroundColor: theme.surface3,
              borderColor: theme.lineStrong,
              opacity: shimmerPulse,
            },
          ]}
        >
          <Text style={[styles.skeletonEmblemGlyph, { color: theme.ink }]}>
            {active.skeletonKind === "video" ? "▶" : "◻"}
          </Text>
        </Animated.View>

        <View
          style={[
            styles.skeletonBottomBox,
            { backgroundColor: theme.surface1, borderColor: theme.hairlineSubtle },
          ]}
        >
          <View style={styles.skeletonStatusRow}>
            <Text
              numberOfLines={1}
              style={[styles.skeletonStatusText, { color: theme.ink, flex: 1 }]}
            >
              {label}
            </Text>
            {pct !== null ? (
              <Text style={[styles.skeletonPercentText, { color: theme.infoInk }]}>
                {pct}%
              </Text>
            ) : null}
          </View>
          <View style={[styles.skeletonTrack, { backgroundColor: theme.sunk }]}>
            <Animated.View
              style={[
                styles.skeletonFill,
                {
                  backgroundColor: theme.infoInk,
                  width: pct !== null ? `${Math.max(8, pct)}%` : "42%",
                  opacity: pct !== null ? 1 : shimmerPulse,
                },
              ]}
            />
          </View>
        </View>
      </View>
    );
  };

  return (
    <KeyboardAvoidingView
      style={[styles.screen, { backgroundColor: theme.canvas }]}
      behavior={Platform.OS === "ios" ? "padding" : undefined}
    >
      <ScrollView
        style={styles.threadScroll}
        contentContainerStyle={styles.threadContent}
        keyboardShouldPersistTaps="handled"
        showsVerticalScrollIndicator={false}
      >
        {/* Minimal Bot or Group intro */}
        {activeGroup ? (
          <View style={styles.introRow}>
            <View style={styles.groupAvatarStack}>
              {activeGroupMembers.slice(0, 3).map((member) => (
                <Avatar
                  key={member.id}
                  outfitId={member.outfitId}
                  customAvatarB64={member.customAvatarB64}
                  size={36}
                />
              ))}
            </View>
            <View style={styles.introText}>
              <View style={styles.introNameRow}>
                <Text style={[styles.introName, { color: theme.ink }]}>
                  {activeGroup.name}
                </Text>
                <View
                  style={[
                    styles.routingPill,
                    { backgroundColor: theme.sunk, borderColor: theme.line },
                  ]}
                >
                  <Text style={[styles.routingPillText, { color: theme.soft }]}>
                    {activeGroup.memberBotIds.length} bots
                  </Text>
                </View>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={`Routines for ${activeGroup.name}`}
                  onPress={() => openVmSheet("routines")}
                  style={[
                    styles.routingPill,
                    {
                      backgroundColor: theme.surface2,
                      borderColor: theme.lineStrong,
                    },
                  ]}
                >
                  <Text style={[styles.routingPillText, { color: theme.ink }]}>
                    {scopedRoutines.length > 0
                      ? `Routines (${scopedRoutines.length})`
                      : "Routines"}
                  </Text>
                </Pressable>
              </View>
              <View style={styles.groupMentionRow}>
                {activeGroupMembers.map((member) => (
                  <Pressable
                    key={member.id}
                    accessibilityRole="button"
                    onPress={() => {
                      const tag = `@${member.name} `;
                      setDraft((prev) =>
                        prev.includes(tag.trim()) ? prev : `${tag}${prev}`
                      );
                    }}
                    style={[
                      styles.routingPill,
                      { backgroundColor: theme.surface2, borderColor: theme.line },
                    ]}
                  >
                    <Text style={[styles.routingPillText, { color: theme.soft }]}>
                      @{member.name}
                    </Text>
                  </Pressable>
                ))}
              </View>
            </View>
          </View>
        ) : (
          <View style={styles.introRow}>
            <Avatar
              outfitId={activeCw.outfitId}
              customAvatarB64={activeCw.customAvatarB64}
              size={54}
              ringColor={meta.accentHex}
            />
            <View style={styles.introText}>
              <View style={styles.introNameRow}>
                <Text style={[styles.introName, { color: theme.ink }]}>
                  {activeCw.name}
                </Text>
                {onEditBot ? (
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel={`Edit ${activeCw.name}`}
                    onPress={() => onEditBot(activeCw.id)}
                    style={[
                      styles.routingPill,
                      {
                        backgroundColor: theme.surface2,
                        borderColor: theme.lineStrong,
                      },
                    ]}
                  >
                    <Text
                      style={[styles.routingPillText, { color: theme.ink }]}
                    >
                      Edit
                    </Text>
                  </Pressable>
                ) : null}
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={`Routines for ${activeCw.name}`}
                  onPress={() => openVmSheet("routines")}
                  style={[
                    styles.routingPill,
                    {
                      backgroundColor: theme.surface2,
                      borderColor: theme.lineStrong,
                    },
                  ]}
                >
                  <Text style={[styles.routingPillText, { color: theme.ink }]}>
                    {scopedRoutines.length > 0
                      ? `Routines (${scopedRoutines.length})`
                      : "Routines"}
                  </Text>
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel="Toggle Duplex Voice mode"
                  onPress={() => {
                    setLiveDuplexActive((prev) => !prev);
                    setVoiceDictationActive(false);
                  }}
                  style={[
                    styles.routingPill,
                    {
                      backgroundColor: liveDuplexActive
                        ? theme.okBg
                        : theme.surface2,
                      borderColor: liveDuplexActive
                        ? theme.okInk
                        : theme.lineStrong,
                    },
                  ]}
                >
                  <Text
                    style={[
                      styles.routingPillText,
                      {
                        color: liveDuplexActive ? theme.okInk : theme.soft,
                      },
                    ]}
                  >
                    {liveDuplexActive
                      ? `Duplex On · ${activeBotVoiceLabel}`
                      : `Voice · ${activeBotVoiceLabel}`}
                  </Text>
                </Pressable>
                {isOrchestrator &&
                !activeCw.name.toLowerCase().includes("orchestrator") ? (
                  <View
                    style={[
                      styles.routingPill,
                      { backgroundColor: theme.infoBg, borderColor: theme.infoBg },
                    ]}
                  >
                    <Text style={[styles.routingPillText, { color: theme.infoInk }]}>
                      Orchestrator
                    </Text>
                  </View>
                ) : null}
                <Pressable
                  onPress={() => {
                    if (canOpenCloudVm) {
                      openVmSheet();
                    } else {
                      onOpenDevices?.();
                    }
                  }}
                  style={[
                    styles.routingPill,
                    {
                      backgroundColor: activePlacementBadge.isCloudVm
                        ? activePlacementBadge.online
                          ? theme.infoBg
                          : theme.sunk
                        : theme.sunk,
                      borderColor: theme.line,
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
                      backgroundColor: activePlacementBadge.online
                        ? theme.okInk
                        : theme.muted,
                    }}
                  />
                  <Text
                    style={[
                      styles.routingPillText,
                      {
                        color:
                          activePlacementBadge.isCloudVm &&
                          activePlacementBadge.online
                            ? theme.infoInk
                            : theme.soft,
                      },
                    ]}
                  >
                    {activePlacementBadge.label}
                  </Text>
                </Pressable>
                {canOpenCloudVm ? (
                  <>
                    <Pressable
                      accessibilityRole="button"
                      disabled={activeCloudBusy !== null}
                      onPress={() => {
                        if (activePlacementBadge.cloudState === "awake") {
                          void onPauseCloudVm?.(activeCw.id);
                        } else {
                          void onWakeCloudVm?.(activeCw.id);
                        }
                      }}
                      style={[
                        styles.routingPill,
                        {
                          backgroundColor: theme.surface2,
                          borderColor: theme.lineStrong,
                          opacity: activeCloudBusy ? 0.6 : 1,
                        },
                      ]}
                    >
                      <Text
                        style={[styles.routingPillText, { color: theme.ink }]}
                      >
                        {activeCloudBusy === "waking"
                          ? "Waking..."
                          : activeCloudBusy === "pausing"
                            ? "Pausing..."
                            : activePlacementBadge.cloudState === "awake"
                              ? "Pause"
                              : "Wake"}
                      </Text>
                    </Pressable>
                    <Pressable
                      accessibilityRole="button"
                      onPress={() => openVmSheet("screen")}
                      style={[
                        styles.routingPill,
                        {
                          backgroundColor: theme.accent,
                          borderColor: theme.accent,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.routingPillText,
                          { color: theme.accentInk },
                        ]}
                      >
                        VM
                      </Text>
                    </Pressable>
                  </>
                ) : null}
              </View>
              <Text style={[styles.introSummary, { color: theme.soft }]}>
                {activeCw.summary}
              </Text>
            </View>
          </View>
        )}

        {/* Messages */}
        <View style={styles.messagesWrap}>
          {messages.map((msg) => {
            const renderReplyQuote = (quote?: ReplyQuote) => {
              if (!quote) return null;
              return (
                <View
                  style={[
                    styles.replyQuoteBox,
                    {
                      backgroundColor: theme.surface1,
                      borderColor: theme.hairlineSubtle,
                    },
                  ]}
                >
                  <View
                    style={[
                      styles.replyQuoteStripe,
                      { backgroundColor: theme.accent },
                    ]}
                  />
                  <View style={styles.replyQuoteBody}>
                    <Text
                      numberOfLines={1}
                      style={[styles.replyQuoteSender, { color: theme.soft }]}
                    >
                      {quote.senderLabel}
                    </Text>
                    <Text
                      numberOfLines={1}
                      style={[styles.replyQuotePreview, { color: theme.muted }]}
                    >
                      {quote.preview}
                    </Text>
                  </View>
                </View>
              );
            };

            if (msg.role === "user") {
              const userHasText = msg.content.trim().length > 0;
              const isUserCopied = copiedMsgId === msg.id;
              return (
                <View key={msg.id} style={styles.userBlock}>
                  <View style={styles.userRow}>
                    <View
                      style={[
                        styles.userBubble,
                        { backgroundColor: theme.sunk },
                      ]}
                    >
                      {renderReplyQuote(msg.replyTo)}
                      {msg.attachedImageUris && msg.attachedImageUris.length > 0 ? (
                        <View style={styles.userAttachedImagesRow}>
                          {msg.attachedImageUris.map((uri, imgIdx) => (
                            <Image
                              key={`${msg.id}-img-${imgIdx}`}
                              source={{ uri }}
                              style={[
                                styles.userAttachedImage,
                                { borderColor: theme.lineStrong },
                              ]}
                              resizeMode="cover"
                            />
                          ))}
                        </View>
                      ) : null}
                      {userHasText ? (
                        <Text style={[styles.messageText, { color: theme.ink }]}>
                          {msg.content}
                        </Text>
                      ) : null}
                    </View>
                  </View>
                  <View style={styles.userActionsRow}>
                    <Pressable
                      accessibilityRole="button"
                      onPress={() =>
                        setPendingReply(buildReplyQuote(msg, activeCw.name))
                      }
                      style={styles.msgActionBtn}
                    >
                      <Text
                        style={[styles.msgActionText, { color: theme.muted }]}
                      >
                        Reply
                      </Text>
                    </Pressable>
                    {userHasText ? (
                      <Pressable
                        accessibilityRole="button"
                        onPress={() => handleCopyMessageText(msg.id, msg.content)}
                        style={[
                          styles.msgActionBtn,
                          isUserCopied ? { backgroundColor: theme.okBg } : null,
                        ]}
                      >
                        <Text
                          style={[
                            styles.msgActionText,
                            { color: isUserCopied ? theme.okInk : theme.muted },
                          ]}
                        >
                          {isUserCopied ? "✓ Copied" : "Copy"}
                        </Text>
                      </Pressable>
                    ) : null}
                  </View>
                  {renderHandoffs(msg.handoffs)}
                </View>
              );
            }

            const isHelpful = state.helpfulMessageIds.includes(msg.id);
            const senderBot =
              activeGroup || msg.senderBotId
                ? state.coworkers.find(
                    (c) => c.id === (msg.senderBotId ?? activeCw.id)
                  )
                : undefined;
            const receipt = msg.routingReceipt
              ? compactReceiptLabel(msg.routingReceipt)
              : (msg.engineLabel ?? null);
            const isRedacted = Boolean(receipt && receipt.includes("Redacted"));
            const reasoning = msg.reasoningContent?.trim() || "";
            const isThinkingOpen =
              expandedThinking[msg.id] ?? defaultExpandThinking;
            const learningObs = activeConv
              ? observationForMessage(state, activeConv.id, msg.id)
              : undefined;
            const obsChip = learningObs
              ? learningObs.skipped
                ? { label: "Skipped", bg: theme.sunk, ink: theme.muted }
                : learningObs.accepted
                  ? { label: "Useful · v(n+1)", bg: theme.okBg, ink: theme.okInk }
                  : learningObs.synced
                    ? { label: "Synced · v(n+1)", bg: theme.infoBg, ink: theme.infoInk }
                    : { label: "Queued for v(n+1)", bg: theme.infoBg, ink: theme.infoInk }
              : null;

            return (
              <View key={msg.id} style={styles.assistantBlock}>
                <View style={styles.metaRow}>
                  {senderBot ? (
                    <View style={styles.senderBotChip}>
                      <Avatar
                        outfitId={senderBot.outfitId}
                        customAvatarB64={senderBot.customAvatarB64}
                        size={18}
                      />
                      <Text style={[styles.senderBotName, { color: theme.ink }]}>
                        {senderBot.name}
                      </Text>
                    </View>
                  ) : null}
                  {receipt ? (
                    <View
                      style={[
                        styles.receiptPill,
                        {
                          backgroundColor: isRedacted ? theme.warnBg : theme.okBg,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.receiptText,
                          { color: isRedacted ? theme.warnInk : theme.okInk },
                        ]}
                      >
                        {receipt}
                      </Text>
                    </View>
                  ) : null}
                  {obsChip ? (
                    <View
                      style={[
                        styles.receiptPill,
                        { backgroundColor: obsChip.bg },
                      ]}
                    >
                      <Text
                        style={[styles.receiptText, { color: obsChip.ink }]}
                      >
                        {obsChip.label}
                      </Text>
                    </View>
                  ) : null}
                  <Text style={[styles.timestamp, { color: theme.muted }]}>
                    {msg.timestamp}
                  </Text>
                </View>

                {reasoning.length > 0 ? (
                  <View style={styles.thinkingWrap}>
                    <Pressable
                      accessibilityRole="button"
                      onPress={() => toggleThinking(msg.id)}
                      style={[
                        styles.thinkingToggle,
                        {
                          backgroundColor: theme.sunk,
                          borderColor: theme.line,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.thinkingToggleText,
                          { color: theme.soft },
                        ]}
                      >
                        {isThinkingOpen ? "▾ Thinking" : "▸ Thinking"}
                      </Text>
                    </Pressable>
                    {isThinkingOpen ? (
                      <View
                        style={[
                          styles.thinkingTraceBox,
                          {
                            backgroundColor: theme.sunk,
                            borderLeftColor: theme.lineStrong,
                          },
                        ]}
                      >
                        <Text
                          style={[
                            styles.thinkingTraceText,
                            { color: theme.soft },
                          ]}
                        >
                          {reasoning}
                        </Text>
                      </View>
                    ) : null}
                  </View>
                ) : null}

                {renderReplyQuote(msg.replyTo)}
                {renderHandoffs(msg.handoffs)}

                {!msg.generatedMedia ||
                (msg.content.trim().length > 0 &&
                  !msg.content.includes("/Users/") &&
                  !msg.content.includes(".config/eigna"))
                  ? renderMarkdownContent(msg.content)
                  : null}

                {renderGeneratedMedia(msg.generatedMedia)}

                <View style={styles.msgActions}>
                  {onPlayMessageVoice &&
                  msg.content.trim().length > 0 &&
                  (!msg.generatedMedia ||
                    (!msg.content.includes("/Users/") &&
                      !msg.content.includes(".config/eigna"))) ? (() => {
                    const playPhase: VoicePlaybackPhase = messageVoicePhaseFor
                      ? messageVoicePhaseFor(msg.id)
                      : "idle";
                    const voiceForMsg =
                      senderBot?.voiceId?.trim() || activeBotVoiceId;
                    return (
                      <Pressable
                        accessibilityRole="button"
                        onPress={() =>
                          onPlayMessageVoice(msg.id, msg.content, voiceForMsg)
                        }
                        style={[
                          styles.msgActionBtn,
                          playPhase === "playing"
                            ? { backgroundColor: theme.okBg }
                            : playPhase === "loading"
                              ? { backgroundColor: theme.surface2 }
                              : null,
                        ]}
                      >
                        {playPhase === "loading" ? (
                          <View style={styles.voiceLoadingInline}>
                            <ActivityIndicator size="small" color={theme.ink} />
                            <Text
                              style={[
                                styles.msgActionText,
                                { color: theme.ink },
                              ]}
                            >
                              Loading...
                            </Text>
                          </View>
                        ) : (
                          <Text
                            style={[
                              styles.msgActionText,
                              {
                                color:
                                  playPhase === "playing"
                                    ? theme.okInk
                                    : theme.muted,
                              },
                            ]}
                          >
                            {playPhase === "playing" ? "Stop" : "Play voice"}
                          </Text>
                        )}
                      </Pressable>
                    );
                  })() : null}
                  <Pressable
                    accessibilityRole="button"
                    onPress={() =>
                      setPendingReply(
                        buildReplyQuote(msg, senderBot?.name ?? activeCw.name)
                      )
                    }
                    style={styles.msgActionBtn}
                  >
                    <Text
                      style={[styles.msgActionText, { color: theme.muted }]}
                    >
                      Reply
                    </Text>
                  </Pressable>
                  {msg.content.trim().length > 0 &&
                  (!msg.generatedMedia ||
                    (!msg.content.includes("/Users/") &&
                      !msg.content.includes(".config/eigna"))) ? (
                    <Pressable
                      accessibilityRole="button"
                      onPress={() => handleCopyMessageText(msg.id, msg.content)}
                      style={[
                        styles.msgActionBtn,
                        copiedMsgId === msg.id
                          ? { backgroundColor: theme.okBg }
                          : null,
                      ]}
                    >
                      <Text
                        style={[
                          styles.msgActionText,
                          {
                            color:
                              copiedMsgId === msg.id
                                ? theme.okInk
                                : theme.muted,
                          },
                        ]}
                      >
                        {copiedMsgId === msg.id ? "✓ Copied" : "Copy"}
                      </Text>
                    </Pressable>
                  ) : null}
                  <Pressable
                    onPress={() => onToggleHelpful(msg.id)}
                    style={[
                      styles.msgActionBtn,
                      isHelpful ? { backgroundColor: theme.okBg } : null,
                    ]}
                  >
                    <Text
                      style={[
                        styles.msgActionText,
                        { color: isHelpful ? theme.okInk : theme.muted },
                      ]}
                    >
                      {isHelpful ? "✓ Helpful" : "Helpful"}
                    </Text>
                  </Pressable>
                  {learningObs ? (
                    <>
                      <Pressable
                        onPress={() =>
                          onSetLearningFeedback(
                            learningObs.id,
                            !(learningObs.accepted && !learningObs.skipped),
                            false
                          )
                        }
                        style={[
                          styles.msgActionBtn,
                          {
                            backgroundColor:
                              learningObs.accepted && !learningObs.skipped
                                ? theme.okBg
                                : theme.sunk,
                          },
                        ]}
                      >
                        <Text
                          style={[
                            styles.msgActionText,
                            {
                              color:
                                learningObs.accepted && !learningObs.skipped
                                  ? theme.okInk
                                  : theme.soft,
                            },
                          ]}
                        >
                          {learningObs.accepted && !learningObs.skipped
                            ? "✓ Useful for v(n+1)"
                            : "Useful for v(n+1)"}
                        </Text>
                      </Pressable>
                      <Pressable
                        onPress={() =>
                          onSetLearningFeedback(
                            learningObs.id,
                            false,
                            !learningObs.skipped
                          )
                        }
                        style={[
                          styles.msgActionBtn,
                          learningObs.skipped
                            ? { backgroundColor: theme.sunk }
                            : null,
                        ]}
                      >
                        <Text
                          style={[
                            styles.msgActionText,
                            {
                              color: learningObs.skipped
                                ? theme.ink
                                : theme.muted,
                            },
                          ]}
                        >
                          {learningObs.skipped ? "Skipped" : "Skip learning"}
                        </Text>
                      </Pressable>
                    </>
                  ) : null}
                </View>
              </View>
            );
          })}

          {state.thinking ? (
            state.activeMediaGen &&
            state.activeMediaGen.conversationId === activeConvId ? (
              renderAssetSkeleton(state.activeMediaGen)
            ) : liveDuplexActive ? (
              renderAssetSkeleton({
                conversationId: activeConvId,
                skeletonKind: "audio",
                mode: null,
                size: "audio",
                modelId: activeModelId,
                modelLabel,
              })
            ) : (
              <View
                style={[
                  styles.thinkingCard,
                  { backgroundColor: theme.sunk, borderColor: theme.line },
                ]}
              >
                <Text style={[styles.thinkingLabel, { color: theme.soft }]}>
                  Thinking...
                </Text>
                <Text style={[styles.thinkingEngine, { color: theme.muted }]}>
                  {modelLabel}
                </Text>
              </View>
            )
          ) : null}

          {/* Inline Bot-Spawns-Bot proposals directly inside the conversation */}
          {pendingSpawns.map((proposal) => {
            const decision = effectiveSpawnDecision(proposal);
            const isReuse = decision.action === "reuse_existing_model";
            const isHarness = decision.action === "use_harness_model";
            const badgeKind = isHarness ? decision.harnessKind : "eigna";
            const subChipLabel = isHarness
              ? decision.autoConnectId
                ? "Auto-connects local CLI"
                : "External harness · Ready now"
              : isReuse
                ? "$0 extra training"
                : "Own weights · Dedicated specialist";
            return (
              <View
                key={proposal.id}
                style={[
                  styles.spawnCard,
                  {
                    backgroundColor: theme.surface1,
                    borderColor: theme.lineStrong,
                  },
                ]}
              >
                <View style={styles.spawnHeader}>
                  <View style={styles.spawnIdentity}>
                    <Avatar outfitId={proposal.outfitId} size={34} />
                    <View style={styles.spawnIdentityText}>
                      <Text style={[styles.spawnName, { color: theme.ink }]}>
                        {proposal.proposedName}
                      </Text>
                      <Text style={[styles.spawnRole, { color: theme.muted }]}>
                        {proposal.proposedRole}
                      </Text>
                    </View>
                  </View>
                  <Pressable
                    onPress={() => onDismissProposal(proposal.id)}
                    style={styles.dismissBtn}
                  >
                    <Text style={[styles.dismissText, { color: theme.muted }]}>
                      ×
                    </Text>
                  </Pressable>
                </View>

                <View style={styles.spawnBadges}>
                  <View
                    style={[
                      styles.receiptPill,
                      styles.spawnBadgePill,
                      {
                        backgroundColor:
                          isReuse || isHarness ? theme.okBg : theme.infoBg,
                      },
                    ]}
                  >
                    <HarnessBrandIcon kind={badgeKind} size={14} />
                    <Text
                      style={[
                        styles.receiptText,
                        {
                          color:
                            isReuse || isHarness ? theme.okInk : theme.infoInk,
                        },
                      ]}
                    >
                      {spawnDecisionBadgeLabel(decision)}
                    </Text>
                  </View>
                  <View
                    style={[styles.receiptPill, { backgroundColor: theme.sunk }]}
                  >
                    <Text style={[styles.receiptText, { color: theme.soft }]}>
                      {subChipLabel}
                    </Text>
                  </View>
                </View>

                <Text style={[styles.spawnReason, { color: theme.soft }]}>
                  {decision.reason}
                </Text>

                <View style={styles.approvalActions}>
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => onCreateBotFromProposal(proposal.id)}
                    style={[
                      styles.approveBtn,
                      { backgroundColor: theme.accent },
                    ]}
                  >
                    <Text
                      style={[styles.approveBtnText, { color: theme.accentInk }]}
                    >
                      Create Bot
                    </Text>
                  </Pressable>
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => onSwitchProposalChoice(proposal.id)}
                    style={[
                      styles.holdBtn,
                      {
                        backgroundColor: theme.surface2,
                        borderColor: theme.lineStrong,
                      },
                    ]}
                  >
                    <Text style={[styles.holdBtnText, { color: theme.ink }]}>
                      Switch choice
                    </Text>
                  </Pressable>
                </View>
              </View>
            );
          })}

          {/* Inline approval cards directly inside the conversation */}
          {pendingApprovals.map((item) => (
            <View
              key={item.id}
              style={[
                styles.approvalCard,
                { backgroundColor: theme.warnBg, borderColor: theme.warnInk },
              ]}
            >
              <View style={styles.approvalTop}>
                <View style={styles.approvalTitleWrap}>
                  <View
                    style={[
                      styles.approvalDot,
                      { backgroundColor: theme.amberDot },
                    ]}
                  />
                  <Text style={[styles.approvalTitle, { color: theme.ink }]}>
                    {item.title}
                  </Text>
                </View>
                <View
                  style={[
                    styles.approvalBadge,
                    { backgroundColor: theme.raised },
                  ]}
                >
                  <Text
                    style={[styles.approvalBadgeText, { color: theme.warnInk }]}
                  >
                    Approval needed
                  </Text>
                </View>
              </View>

              <Text style={[styles.approvalDetail, { color: theme.soft }]}>
                {item.detail}
              </Text>

              <View style={styles.approvalActions}>
                <Pressable
                  accessibilityRole="button"
                  onPress={() => onDecideApproval(item.id, true)}
                  style={[
                    styles.approveBtn,
                    { backgroundColor: theme.accent },
                  ]}
                >
                  <Text
                    style={[styles.approveBtnText, { color: theme.accentInk }]}
                  >
                    Approve
                  </Text>
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  onPress={() => onDecideApproval(item.id, false)}
                  style={[
                    styles.holdBtn,
                    {
                      backgroundColor: theme.raised,
                      borderColor: theme.lineStrong,
                    },
                  ]}
                >
                  <Text style={[styles.holdBtnText, { color: theme.ink }]}>
                    Hold
                  </Text>
                </Pressable>
              </View>
            </View>
          ))}
        </View>
      </ScrollView>

      {/* Bottom Composer + Optional Warming Fallback */}
      <View style={styles.composerWrap}>
        {state.warmingModelId ? (
          <View
            style={[
              styles.warmingBanner,
              { backgroundColor: theme.warnBg, borderColor: theme.warnInk },
            ]}
          >
            <Text style={[styles.warmingText, { color: theme.warnInk }]}>
              Model warming up. Switch to Eigna Base now?
            </Text>
            <Pressable
              onPress={onSwitchToBaseModel}
              style={[styles.warmingBtn, { backgroundColor: theme.accent }]}
            >
              <Text style={[styles.warmingBtnText, { color: theme.accentInk }]}>
                Use {DEFAULT_EIGNA_MODEL_ID}
              </Text>
            </Pressable>
          </View>
        ) : null}

        {liveDuplexActive ? (
          <View
            style={[
              styles.duplexBanner,
              { backgroundColor: theme.okBg, borderColor: theme.okInk },
            ]}
          >
            <View style={styles.duplexBannerCopy}>
              <Text style={[styles.duplexBannerTitle, { color: theme.okInk }]}>
                Duplex Voice active · {activeBotVoiceLabel}
              </Text>
              <Text style={[styles.duplexBannerSub, { color: theme.okInk }]}>
                {DEFAULT_DUPLEX_MODEL_ID} · Turns speak back automatically
              </Text>
            </View>
            <Pressable
              accessibilityRole="button"
              onPress={() => setLiveDuplexActive(false)}
              style={[
                styles.warmingBtn,
                { backgroundColor: theme.surface, borderColor: theme.okInk, borderWidth: 1 },
              ]}
            >
              <Text style={[styles.warmingBtnText, { color: theme.okInk }]}>
                Stop
              </Text>
            </Pressable>
          </View>
        ) : null}

        <Composer
          value={draft}
          onChangeText={setDraft}
          onSubmit={handleSend}
          replyTo={pendingReply}
          onClearReply={() => setPendingReply(null)}
          slashCommands={slashCommands}
          onSelectSlashCommand={handleSelectSlashCommand}
          placeholder={
            activeGroup
              ? `Message ${activeGroup.name} (use @Bot)...`
              : `Message ${activeCw.name}...`
          }
          disabled={state.thinking}
          capabilities={activeCapabilities}
          mediaMode={mediaMode}
          onChangeMediaMode={(nextMode) => {
            setMediaMode(nextMode);
            setComposerNotice(null);
          }}
          videoSize={videoSize}
          onChangeVideoSize={setVideoSize}
          videoSeconds={videoSeconds}
          onChangeVideoSeconds={setVideoSeconds}
          onPickFile={handlePickReferenceImage}
          characterImageName={refImageName}
          characterImageUri={refImageUri}
          onPickCharacterImage={handlePickReferenceImage}
          onClearCharacterImage={clearReferenceImage}
          refVideoName={refVideoName}
          onClearRefVideo={() => {
            setRefVideoName(null);
            setRefVideoB64(null);
            setPerformerConsentConfirmed(false);
          }}
          performerConsentConfirmed={performerConsentConfirmed}
          onTogglePerformerConsent={() => {
            setPerformerConsentConfirmed((prev) => {
              const next = !prev;
              if (next) setComposerNotice(null);
              return next;
            });
          }}
          keepSourceAudio={keepSourceAudio}
          onToggleKeepSourceAudio={() => setKeepSourceAudio((prev) => !prev)}
          liveDuplexActive={liveDuplexActive}
          onToggleLiveDuplex={() => {
            setLiveDuplexActive((prev) => {
              const next = !prev;
              if (next) {
                setVoiceDictationActive(false);
                setComposerNotice(null);
              }
              return next;
            });
          }}
          voiceDictationActive={voiceDictationActive}
          onToggleDictation={() => {
            const next = !voiceDictationActive;
            setVoiceDictationActive(next);
            setLiveDuplexActive(false);
            setComposerNotice(next ? AUDIO_TRANSCRIPTION_NOTICE : null);
          }}
          onOpenCreateGroup={
            onOpenCreateGroup ? () => onOpenCreateGroup(activeCw.id) : undefined
          }
          onTriggerSpawnBot={
            isOrchestrator && !activeGroup
              ? () => {
                  const clean = draft.trim();
                  if (!clean) {
                    setDraft("Create a ");
                    return;
                  }
                  setDraft("");
                  onTriggerSpawnFromText(clean);
                }
              : undefined
          }
          notice={
            composerNotice === LIVE_DUPLEX_SELECTED_NOTICE &&
            !activeCapabilities.audioDuplexLive
              ? null
              : composerNotice
          }
          onDismissNotice={() => setComposerNotice(null)}
        />
      </View>

      <ModelPickerSheet
        visible={pickerOpen}
        state={state}
        coworkerId={activeCw.id}
        conversationId={activeConvId}
        onClose={onClosePicker}
        onSelectChoice={(choice) => onSelectModelChoice(activeConvId, choice)}
        onSelectReasoningEffort={(effort) =>
          onSelectReasoningEffort(activeCw.id, effort)
        }
        onSelectSpeedTier={
          onSelectSpeedTier
            ? (tier) => onSelectSpeedTier(activeCw.id, tier)
            : undefined
        }
        onOpenHarnesses={onOpenHarnesses}
      />

      <CloudVmSheet
        visible={effectiveVmSheetOpen}
        botId={activeCw.id}
        botName={activeCw.name}
        groupId={activeGroup?.id ?? null}
        groupName={activeGroup?.name ?? null}
        showVmTabs={canOpenCloudVm && !activeGroup}
        initialTab={sheetInitialTab}
        isAwake={activePlacementBadge.cloudState === "awake"}
        vmView={activeCloudVmView}
        busyAction={activeCloudBusy}
        vaultSecrets={state.userVaultSecrets}
        botConversations={scopedConversations}
        scopedRoutines={scopedRoutines}
        selectedConversationId={activeConvId}
        onClose={closeVmSheet}
        onWake={async () => {
          await onWakeCloudVm?.(activeCw.id);
        }}
        onPause={async () => {
          await onPauseCloudVm?.(activeCw.id);
        }}
        onFetchScreen={() =>
          onFetchCloudVmScreen
            ? onFetchCloudVmScreen(activeCw.id)
            : Promise.reject(new Error("Cloud VM not enabled for this Bot."))
        }
        onSendInput={(payload) =>
          onSendCloudVmInput
            ? onSendCloudVmInput(activeCw.id, payload)
            : Promise.reject(new Error("Cloud VM not enabled for this Bot."))
        }
        onRunTerminal={(command) =>
          onRunCloudVmTerminal
            ? onRunCloudVmTerminal(activeCw.id, command)
            : Promise.reject(new Error("Cloud VM not enabled for this Bot."))
        }
        onOpenZed={
          onOpenZedCloudVm ? () => onOpenZedCloudVm(activeCw.id) : undefined
        }
        onListFiles={
          onListCloudVmFiles
            ? (subpath) => onListCloudVmFiles(activeCw.id, subpath)
            : undefined
        }
        onClearFiles={
          onClearCloudVmFiles
            ? () => onClearCloudVmFiles(activeCw.id)
            : undefined
        }
        onSaveVaultSecret={onSaveVaultSecret}
        onDeleteVaultSecret={onDeleteVaultSecret}
        onSyncVaultToVm={
          onSyncVaultToCloudVm
            ? () => onSyncVaultToCloudVm(activeCw.id)
            : undefined
        }
        onCreateRoutine={onCreateRoutine}
        onToggleRoutine={onToggleRoutine}
        onRunRoutineNow={onRunRoutineNow}
        onDeleteRoutine={onDeleteRoutine}
        onSelectConversation={onSelectConversation}
        onNewChat={
          onNewChatForBot && !activeGroup
            ? () => onNewChatForBot(activeCw.id)
            : undefined
        }
      />
    </KeyboardAvoidingView>
  );
};

const styles = StyleSheet.create({
  screen: {
    flex: 1,
  },
  threadScroll: {
    flex: 1,
  },
  threadContent: {
    paddingHorizontal: 16,
    paddingTop: 18,
    paddingBottom: 24,
    gap: 18,
    maxWidth: 640,
    width: "100%",
    alignSelf: "center",
  },
  introRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 12,
  },
  introText: {
    flex: 1,
    minWidth: 0,
    gap: 2,
  },
  introName: {
    fontFamily: FONTS.semibold,
    fontSize: 17,
  },
  introSummary: {
    fontFamily: FONTS.regular,
    fontSize: 13,
    lineHeight: 18,
  },
  messagesWrap: {
    gap: 16,
  },
  userRow: {
    width: "100%",
    alignItems: "flex-end",
  },
  userBubble: {
    maxWidth: "84%",
    paddingHorizontal: 14,
    paddingVertical: 11,
    borderRadius: RADII.lg,
    gap: 8,
  },
  userAttachedImagesRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 8,
  },
  userAttachedImage: {
    width: 132,
    height: 132,
    borderRadius: 12,
    borderWidth: 1,
  },
  messageText: {
    fontFamily: FONTS.regular,
    fontSize: 14,
    lineHeight: 20,
  },
  assistantBlock: {
    gap: 8,
  },
  metaRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  receiptPill: {
    paddingHorizontal: 10,
    paddingVertical: 3,
    borderRadius: 999,
  },
  receiptText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  timestamp: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  assistantText: {
    fontFamily: FONTS.regular,
    fontSize: 14.5,
    lineHeight: 22,
  },
  thinkingWrap: {
    gap: 6,
    alignItems: "flex-start",
  },
  thinkingToggle: {
    paddingHorizontal: 10,
    paddingVertical: 4,
    borderRadius: RADII.sm,
    borderWidth: 1,
  },
  thinkingToggleText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  thinkingTraceBox: {
    width: "100%",
    paddingHorizontal: 12,
    paddingVertical: 9,
    borderRadius: RADII.sm,
    borderLeftWidth: 2,
  },
  thinkingTraceText: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 18,
  },
  msgActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  msgActionBtn: {
    paddingHorizontal: 8,
    paddingVertical: 4,
    borderRadius: 6,
  },
  msgActionText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  thinkingCard: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 14,
    paddingVertical: 11,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  thinkingLabel: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  thinkingEngine: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  approvalCard: {
    padding: 14,
    borderRadius: RADII.lg,
    borderWidth: 1,
    gap: 9,
  },
  approvalTop: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
    flexWrap: "wrap",
  },
  approvalTitleWrap: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    flexShrink: 1,
  },
  approvalDot: {
    width: 8,
    height: 8,
    borderRadius: 4,
  },
  approvalTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 14,
  },
  approvalBadge: {
    paddingHorizontal: 9,
    paddingVertical: 3,
    borderRadius: 999,
  },
  approvalBadgeText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  approvalDetail: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
  },
  approvalActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    paddingTop: 2,
  },
  approveBtn: {
    paddingHorizontal: 16,
    paddingVertical: 8,
    borderRadius: 999,
  },
  approveBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  holdBtn: {
    paddingHorizontal: 16,
    paddingVertical: 8,
    borderRadius: 999,
    borderWidth: 1,
  },
  holdBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  composerWrap: {
    paddingHorizontal: 14,
    paddingTop: 8,
    paddingBottom: 14,
    gap: 8,
    maxWidth: 640,
    width: "100%",
    alignSelf: "center",
  },
  warmingBanner: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    paddingHorizontal: 12,
    paddingVertical: 9,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  warmingText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
    flex: 1,
  },
  warmingBtn: {
    paddingHorizontal: 11,
    paddingVertical: 6,
    borderRadius: 999,
  },
  warmingBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  introNameRow: {
    flexDirection: "row",
    alignItems: "center",
    flexWrap: "wrap",
    gap: 8,
  },
  routingPill: {
    paddingHorizontal: 9,
    paddingVertical: 2,
    borderRadius: 999,
    borderWidth: 1,
  },
  routingPillText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  spawnCard: {
    padding: 14,
    borderRadius: RADII.lg,
    borderWidth: 1,
    gap: 10,
  },
  spawnHeader: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
  },
  spawnIdentity: {
    flexDirection: "row",
    alignItems: "center",
    gap: 10,
    flex: 1,
    minWidth: 0,
  },
  spawnIdentityText: {
    flex: 1,
    minWidth: 0,
  },
  spawnName: {
    fontFamily: FONTS.semibold,
    fontSize: 14,
  },
  spawnRole: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  dismissBtn: {
    paddingHorizontal: 6,
    paddingVertical: 2,
  },
  dismissText: {
    fontFamily: FONTS.medium,
    fontSize: 16,
  },
  spawnBadges: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 6,
  },
  spawnBadgePill: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
  },
  spawnReason: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
  },
  groupAvatarStack: {
    flexDirection: "row",
    alignItems: "center",
    gap: 4,
  },
  groupMentionRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 6,
    marginTop: 4,
  },
  userBlock: {
    gap: 8,
  },
  senderBotChip: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
    paddingRight: 4,
  },
  senderBotName: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
  handoffList: {
    gap: 8,
  },
  handoffCard: {
    borderRadius: RADII.md,
    borderWidth: 1,
    padding: 10,
    gap: 8,
  },
  handoffTopRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    flexWrap: "wrap",
    gap: 8,
  },
  handoffFlow: {
    flexDirection: "row",
    alignItems: "center",
    flexWrap: "wrap",
    gap: 6,
    flex: 1,
  },
  handoffNode: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderRadius: 999,
    borderWidth: 1,
    maxWidth: 150,
  },
  handoffNodeText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  handoffArrowWrap: {
    flexDirection: "row",
    alignItems: "center",
    gap: 2,
  },
  handoffArrowLine: {
    width: 18,
    height: 2,
    borderRadius: 999,
  },
  handoffArrowHead: {
    fontSize: 10,
  },
  handoffStatusPill: {
    paddingHorizontal: 7,
    paddingVertical: 2,
    borderRadius: 999,
  },
  handoffStatusText: {
    fontFamily: FONTS.semibold,
    fontSize: 10.5,
  },
  handoffFooterRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
  },
  handoffSummary: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 17,
    flex: 1,
  },
  handoffOpenBtn: {
    paddingHorizontal: 10,
    paddingVertical: 4,
    borderRadius: 999,
    borderWidth: 1,
  },
  handoffOpenText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  inlineMediaWrap: {
    gap: 8,
    alignItems: "flex-start",
  },
  inlineImageCard: {
    width: 300,
    maxWidth: "100%",
    height: 300,
    borderRadius: 14,
    borderWidth: 1,
    overflow: "hidden",
    position: "relative",
  },
  inlineImageEl: {
    width: "100%",
    height: "100%",
  },
  inlineVideoCard: {
    maxWidth: "100%",
    borderRadius: 14,
    borderWidth: 1,
    overflow: "hidden",
    backgroundColor: "#14161a",
    position: "relative",
  },
  inlineVideoPoster: {
    width: "100%",
    height: "100%",
  },
  mediaOverlayTopRow: {
    position: "absolute",
    top: 8,
    left: 8,
    right: 8,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 6,
    flexWrap: "wrap",
  },
  mediaOverlayBadge: {
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderRadius: 999,
    backgroundColor: "rgba(13,14,16,0.75)",
  },
  mediaOverlayBadgeText: {
    fontFamily: FONTS.semibold,
    fontSize: 10,
    color: "#ffffff",
  },
  mediaOverlayModelText: {
    fontFamily: FONTS.medium,
    fontSize: 10,
    color: "#e5e7eb",
  },
  inlineVideoPlayCenter: {
    ...StyleSheet.absoluteFillObject,
    alignItems: "center",
    justifyContent: "center",
  },
  inlineVideoPlayCircle: {
    width: 48,
    height: 48,
    borderRadius: 24,
    backgroundColor: "rgba(13,14,16,0.72)",
    borderWidth: 1,
    borderColor: "rgba(255,255,255,0.35)",
    alignItems: "center",
    justifyContent: "center",
  },
  inlineVideoPlayTriangle: {
    color: "#ffffff",
    fontSize: 18,
    marginLeft: 2,
  },
  inlineMediaActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    flexWrap: "wrap",
  },
  inlineMediaActionBtn: {
    paddingHorizontal: 11,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
  },
  inlineMediaActionText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  mediaSkeletonCard: {
    maxWidth: "100%",
    borderRadius: 16,
    borderWidth: 1,
    padding: 12,
    justifyContent: "space-between",
    overflow: "hidden",
  },
  audioSkeletonCard: {
    width: 320,
    maxWidth: "100%",
    borderRadius: 16,
    borderWidth: 1,
    padding: 12,
    gap: 10,
  },
  audioWaveRow: {
    height: 36,
    borderRadius: 10,
    paddingHorizontal: 10,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 4,
  },
  audioWaveBar: {
    width: 4,
    borderRadius: 999,
  },
  skeletonTopRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 6,
    flexWrap: "wrap",
  },
  skeletonKindPill: {
    paddingHorizontal: 8,
    paddingVertical: 2,
    borderRadius: 999,
  },
  skeletonKindText: {
    fontFamily: FONTS.semibold,
    fontSize: 10,
  },
  skeletonModelPill: {
    paddingHorizontal: 8,
    paddingVertical: 2,
    borderRadius: 999,
  },
  skeletonModelText: {
    fontFamily: FONTS.medium,
    fontSize: 10,
  },
  skeletonEmblemCircle: {
    width: 52,
    height: 52,
    borderRadius: 26,
    borderWidth: 1,
    alignSelf: "center",
    alignItems: "center",
    justifyContent: "center",
  },
  skeletonEmblemGlyph: {
    fontSize: 18,
  },
  skeletonBottomBox: {
    padding: 9,
    borderRadius: 12,
    borderWidth: 1,
    gap: 6,
  },
  skeletonStatusRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
  },
  skeletonStatusText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  skeletonPercentText: {
    fontFamily: FONTS.semibold,
    fontSize: 11,
  },
  skeletonTrack: {
    height: 5,
    borderRadius: 999,
    overflow: "hidden",
    width: "100%",
  },
  skeletonFill: {
    height: "100%",
    borderRadius: 999,
  },
  userActionsRow: {
    flexDirection: "row",
    justifyContent: "flex-end",
    alignItems: "center",
    gap: 8,
    paddingRight: 4,
  },
  replyQuoteBox: {
    flexDirection: "row",
    alignItems: "stretch",
    gap: 8,
    paddingHorizontal: 9,
    paddingVertical: 6,
    borderRadius: 10,
    borderWidth: 1,
  },
  replyQuoteStripe: {
    width: 2.5,
    borderRadius: 999,
  },
  replyQuoteBody: {
    flex: 1,
    minWidth: 0,
    gap: 1,
  },
  replyQuoteSender: {
    fontFamily: FONTS.semibold,
    fontSize: 11,
  },
  replyQuotePreview: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  markdownBlocksWrap: {
    gap: 10,
  },
  tableCard: {
    borderRadius: RADII.md,
    borderWidth: 1,
    alignSelf: "stretch",
  },
  tableRow: {
    flexDirection: "row",
    alignItems: "stretch",
  },
  tableHeaderRow: {
    borderBottomWidth: 1,
  },
  tableCell: {
    minWidth: 104,
    maxWidth: 220,
    paddingHorizontal: 10,
    paddingVertical: 8,
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 17,
  },
  tableHeaderCell: {
    fontFamily: FONTS.semibold,
  },
  voiceLoadingInline: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
  },
  duplexBanner: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    paddingHorizontal: 12,
    paddingVertical: 9,
    borderRadius: RADII.md,
    borderWidth: 1,
    marginBottom: 8,
  },
  duplexBannerCopy: {
    flex: 1,
    minWidth: 0,
    gap: 2,
  },
  duplexBannerTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 12.5,
  },
  duplexBannerSub: {
    fontFamily: FONTS.regular,
    fontSize: 11,
  },
});
