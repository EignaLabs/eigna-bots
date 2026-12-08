import React, { useState } from "react";
import {
  Image,
  Modal,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import {
  ComposerPlusActionId,
  composerPlaceholderForCapabilities,
  composerPlusMenuItems,
  effectiveMediaMode,
  formatModelCapabilitiesCaption,
  isVideoEditMode,
  MediaGenMode,
  mediaModeLabel,
  ModelCapabilities,
  nextVideoAspectSize,
  textOnlyCapabilities,
  videoAspectBadgeForSize,
  VideoDurationSeconds,
} from "../modelCapabilities";
import { FONTS } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";
import type { ReplyQuote } from "../lib/appState";
import {
  filterSlashCommands,
  SlashCommandItem,
} from "../lib/slashCommands";
import {
  AnimatedEignaVoiceMark,
  BotIcon,
  EignaMarkIcon,
  FilmIcon,
  FolderIcon,
  ImageIcon,
  MicIcon,
  PaperclipIcon,
  PlayIcon,
  PlusIcon,
  UsersIcon,
} from "./ComposerIcons";

interface ComposerProps {
  value: string;
  onChangeText: (text: string) => void;
  onSubmit: () => void;
  placeholder?: string;
  modelLabel?: string;
  onOpenModelPicker?: () => void;
  disabled?: boolean;
  capabilities?: ModelCapabilities;
  mediaMode?: MediaGenMode;
  onChangeMediaMode?: (mode: MediaGenMode) => void;
  videoSize?: string;
  onChangeVideoSize?: (size: string) => void;
  videoSeconds?: VideoDurationSeconds;
  onChangeVideoSeconds?: (seconds: VideoDurationSeconds) => void;
  onPickFile?: () => void;
  refVideoName?: string | null;
  onPickRefVideo?: () => void;
  onClearRefVideo?: () => void;
  characterImageName?: string | null;
  characterImageUri?: string | null;
  onPickCharacterImage?: () => void;
  onClearCharacterImage?: () => void;
  performerConsentConfirmed?: boolean;
  onTogglePerformerConsent?: () => void;
  keepSourceAudio?: boolean;
  onToggleKeepSourceAudio?: () => void;
  liveDuplexActive?: boolean;
  onToggleLiveDuplex?: () => void;
  voiceDictationActive?: boolean;
  onToggleDictation?: () => void;
  onOpenImports?: () => void;
  onOpenCreateGroup?: () => void;
  onTriggerSpawnBot?: () => void;
  notice?: string | null;
  onDismissNotice?: () => void;
  replyTo?: ReplyQuote | null;
  onClearReply?: () => void;
  slashCommands?: readonly SlashCommandItem[];
  onSelectSlashCommand?: (cmd: SlashCommandItem) => void;
}

export const Composer: React.FC<ComposerProps> = ({
  value,
  onChangeText,
  onSubmit,
  placeholder = "Message...",
  modelLabel,
  onOpenModelPicker,
  disabled = false,
  capabilities,
  mediaMode = "video",
  onChangeMediaMode,
  videoSize = "480x832",
  onChangeVideoSize,
  videoSeconds = 3,
  onChangeVideoSeconds,
  onPickFile,
  refVideoName = null,
  onPickRefVideo,
  onClearRefVideo,
  characterImageName = null,
  characterImageUri = null,
  onPickCharacterImage,
  onClearCharacterImage,
  performerConsentConfirmed = false,
  onTogglePerformerConsent,
  keepSourceAudio = true,
  onToggleKeepSourceAudio,
  liveDuplexActive = false,
  onToggleLiveDuplex,
  voiceDictationActive = false,
  onToggleDictation,
  onOpenImports,
  onOpenCreateGroup,
  onTriggerSpawnBot,
  notice,
  onDismissNotice,
  replyTo = null,
  onClearReply,
  slashCommands = [],
  onSelectSlashCommand,
}) => {
  const { theme } = useTheme();
  const [plusMenuOpen, setPlusMenuOpen] = useState(false);
  const matchingSlashCommands = filterSlashCommands(value, slashCommands);

  const resolvedCaps = capabilities ?? textOnlyCapabilities();
  const activeMediaMode = capabilities
    ? effectiveMediaMode(capabilities, mediaMode)
    : null;
  const inVideoEditMode = activeMediaMode ? isVideoEditMode(activeMediaMode) : false;
  const editReady = Boolean(refVideoName) && performerConsentConfirmed;
  const hasAttachedImage = Boolean(characterImageUri || characterImageName);
  const hasDraft = value.trim().length > 0 || hasAttachedImage;
  const canSubmit = !disabled && (inVideoEditMode || hasDraft);
  const sendActive = !disabled && (inVideoEditMode ? editReady : hasDraft);
  const imageRolePill =
    activeMediaMode === "video" ||
    activeMediaMode === "motion" ||
    activeMediaMode === "swap"
      ? "Used as video reference"
      : activeMediaMode === "image"
        ? "Ref image"
        : null;
  const resolvedPlaceholder = capabilities
    ? composerPlaceholderForCapabilities(capabilities, mediaMode, placeholder)
    : placeholder;

  const { attachActions, capabilityActions } = composerPlusMenuItems(resolvedCaps, {
    includeFiles: true,
    includeImport: Boolean(onOpenImports),
    includeNewGroup: Boolean(onOpenCreateGroup),
    includeSpawnBot: Boolean(onTriggerSpawnBot),
  });

  const handleMenuAction = (actionId: ComposerPlusActionId) => {
    setPlusMenuOpen(false);
    switch (actionId) {
      case "add_files":
        onPickFile?.();
        break;
      case "add_ref_image":
        onPickCharacterImage?.();
        break;
      case "add_driving_video":
        onPickRefVideo?.();
        break;
      case "import_sessions":
        onOpenImports?.();
        break;
      case "new_group":
        onOpenCreateGroup?.();
        break;
      case "spawn_bot":
        onTriggerSpawnBot?.();
        break;
      case "create_video":
        onChangeMediaMode?.("video");
        break;
      case "motion_transfer":
        onChangeMediaMode?.("motion");
        break;
      case "character_swap":
        onChangeMediaMode?.("swap");
        break;
      case "create_image":
        onChangeMediaMode?.("image");
        break;
      case "talk_live":
        onToggleLiveDuplex?.();
        break;
    }
  };

  const renderMenuIcon = (actionId: ComposerPlusActionId, color: string) => {
    switch (actionId) {
      case "add_files":
        return <PaperclipIcon size={16} color={color} />;
      case "add_ref_image":
      case "create_image":
        return <ImageIcon size={16} color={color} />;
      case "add_driving_video":
      case "create_video":
        return <FilmIcon size={16} color={color} />;
      case "motion_transfer":
        return <PlayIcon size={16} color={color} />;
      case "character_swap":
      case "new_group":
        return <UsersIcon size={16} color={color} />;
      case "import_sessions":
        return <FolderIcon size={16} color={color} />;
      case "spawn_bot":
        return <BotIcon size={16} color={color} />;
      case "talk_live":
        return <EignaMarkIcon height={16} color={color} />;
    }
  };

  const isActionActive = (actionId: ComposerPlusActionId): boolean => {
    if (actionId === "create_video") return activeMediaMode === "video";
    if (actionId === "motion_transfer") return activeMediaMode === "motion";
    if (actionId === "character_swap") return activeMediaMode === "swap";
    if (actionId === "create_image") return activeMediaMode === "image";
    if (actionId === "talk_live") return liveDuplexActive;
    return false;
  };

  const showDuplexTalk = Boolean(capabilities?.audioDuplexLive && onToggleLiveDuplex);

  return (
    <View style={styles.outerWrap}>
      {matchingSlashCommands.length > 0 ? (
        <View
          style={[
            styles.slashPaletteCard,
            {
              backgroundColor: theme.surface2,
              borderColor: theme.lineStrong,
            },
          ]}
        >
          <Text style={[styles.slashPaletteHeader, { color: theme.muted }]}>
            Commands
          </Text>
          {matchingSlashCommands.map((cmd, idx) => (
            <Pressable
              key={cmd.id}
              accessibilityRole="button"
              onPress={() => {
                if (onSelectSlashCommand) {
                  onSelectSlashCommand(cmd);
                } else if (cmd.promptTemplate) {
                  onChangeText(cmd.promptTemplate);
                }
              }}
              style={[
                styles.slashRow,
                idx > 0
                  ? {
                      borderTopWidth: 1,
                      borderTopColor: theme.hairlineSubtle,
                    }
                  : null,
              ]}
            >
              <View style={styles.slashRowLeft}>
                <Text style={[styles.slashTrigger, { color: theme.ink }]}>
                  {cmd.trigger}
                </Text>
                <Text
                  numberOfLines={1}
                  style={[styles.slashDesc, { color: theme.muted }]}
                >
                  {cmd.description}
                </Text>
              </View>
              <View
                style={[
                  styles.slashScopePill,
                  {
                    backgroundColor:
                      cmd.scopeLabel === "Bot" ? theme.infoBg : theme.sunk,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.slashScopeText,
                    {
                      color:
                        cmd.scopeLabel === "Bot" ? theme.infoInk : theme.soft,
                    },
                  ]}
                >
                  {cmd.scopeLabel}
                </Text>
              </View>
            </Pressable>
          ))}
        </View>
      ) : null}

      <View
        style={[
          styles.card,
          {
            backgroundColor: theme.surface,
            borderColor: theme.lineStrong,
            shadowColor: "#000000",
          },
        ]}
      >
        {notice ? (
          <View
            style={[
              styles.noticeBanner,
              { backgroundColor: theme.warnBg, borderColor: theme.line },
            ]}
          >
            <Text style={[styles.noticeText, { color: theme.warnInk }]}>
              {notice}
            </Text>
            {onDismissNotice ? (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Dismiss notice"
                onPress={onDismissNotice}
                style={styles.noticeDismiss}
              >
                <Text style={[styles.noticeText, { color: theme.warnInk }]}>×</Text>
              </Pressable>
            ) : null}
          </View>
        ) : null}

        {replyTo ? (
          <View
            style={[
              styles.replyBanner,
              { backgroundColor: theme.surface1, borderColor: theme.line },
            ]}
          >
            <View
              style={[styles.replyStripe, { backgroundColor: theme.accent }]}
            />
            <View style={styles.replyBody}>
              <Text
                numberOfLines={1}
                style={[styles.replySender, { color: theme.ink }]}
              >
                Replying to {replyTo.senderLabel}
              </Text>
              <Text
                numberOfLines={1}
                style={[styles.replyPreview, { color: theme.muted }]}
              >
                {replyTo.preview}
              </Text>
            </View>
            {onClearReply ? (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Cancel reply"
                onPress={onClearReply}
                style={styles.noticeDismiss}
              >
                <Text style={[styles.noticeText, { color: theme.muted }]}>×</Text>
              </Pressable>
            ) : null}
          </View>
        ) : null}

        {hasAttachedImage ? (
          <View style={styles.imagePreviewStrip}>
            <View
              style={[
                styles.imageThumbWrap,
                { backgroundColor: theme.sunk, borderColor: theme.lineStrong },
              ]}
            >
              {characterImageUri ? (
                <Image
                  source={{ uri: characterImageUri }}
                  style={styles.imageThumb}
                  resizeMode="cover"
                />
              ) : (
                <View style={styles.imageThumbFallback}>
                  <ImageIcon size={22} color={theme.soft} />
                </View>
              )}
              {onClearCharacterImage ? (
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel="Remove reference image"
                  onPress={onClearCharacterImage}
                  style={styles.imageThumbRemoveBtn}
                >
                  <Text style={styles.imageThumbRemoveText}>×</Text>
                </Pressable>
              ) : null}
            </View>
            <View style={styles.imageMetaCol}>
              <Text
                numberOfLines={1}
                style={[styles.imageMetaTitle, { color: theme.ink }]}
              >
                {characterImageName && !characterImageName.startsWith("pasted-")
                  ? characterImageName
                  : "Clipboard image"}
              </Text>
              {imageRolePill ? (
                <View
                  style={[
                    styles.imageRolePill,
                    { backgroundColor: theme.infoBg },
                  ]}
                >
                  <Text
                    style={[styles.imageRolePillText, { color: theme.infoInk }]}
                  >
                    {imageRolePill}
                  </Text>
                </View>
              ) : null}
            </View>
          </View>
        ) : null}

        {inVideoEditMode ? (
          <View style={styles.editStrip}>
            {refVideoName ? (
              <View
                style={[
                  styles.attachedPill,
                  { backgroundColor: theme.surface2, borderColor: theme.lineStrong },
                ]}
              >
                <FilmIcon size={12} color={theme.ink} />
                <Text
                  numberOfLines={1}
                  style={[styles.presetChipText, { color: theme.ink, maxWidth: 130 }]}
                >
                  {refVideoName}
                </Text>
                {onClearRefVideo ? (
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel="Remove driving video"
                    onPress={onClearRefVideo}
                  >
                    <Text style={[styles.presetChipText, { color: theme.muted }]}>×</Text>
                  </Pressable>
                ) : null}
              </View>
            ) : onPickRefVideo ? (
              <Pressable
                accessibilityRole="button"
                onPress={onPickRefVideo}
                style={[
                  styles.presetChip,
                  { backgroundColor: theme.sunk, borderColor: theme.lineStrong },
                ]}
              >
                <Text style={[styles.presetChipText, { color: theme.ink }]}>
                  + Driving video
                </Text>
              </Pressable>
            ) : null}

            {onTogglePerformerConsent ? (
              <Pressable
                accessibilityRole="button"
                onPress={onTogglePerformerConsent}
                style={[
                  styles.presetChip,
                  {
                    backgroundColor: performerConsentConfirmed
                      ? theme.okBg
                      : theme.warnBg,
                    borderColor: performerConsentConfirmed
                      ? theme.okInk
                      : theme.line,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.presetChipText,
                    {
                      color: performerConsentConfirmed
                        ? theme.okInk
                        : theme.warnInk,
                    },
                  ]}
                >
                  {performerConsentConfirmed
                    ? "✓ Consent confirmed"
                    : "☐ Confirm performer consent"}
                </Text>
              </Pressable>
            ) : null}

            {onToggleKeepSourceAudio ? (
              <Pressable
                accessibilityRole="button"
                onPress={onToggleKeepSourceAudio}
                style={[
                  styles.presetChip,
                  {
                    backgroundColor: keepSourceAudio ? theme.infoBg : theme.sunk,
                    borderColor: keepSourceAudio
                      ? theme.lineStrong
                      : theme.hairlineSubtle,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.presetChipText,
                    { color: keepSourceAudio ? theme.infoInk : theme.muted },
                  ]}
                >
                  {keepSourceAudio ? "♪ Keep audio" : "♪ Keep audio · Off"}
                </Text>
              </Pressable>
            ) : null}
          </View>
        ) : null}

        <TextInput
          value={value}
          onChangeText={onChangeText}
          placeholder={resolvedPlaceholder}
          placeholderTextColor={theme.muted}
          multiline
          returnKeyType="send"
          onSubmitEditing={canSubmit ? onSubmit : undefined}
          style={[styles.input, { color: theme.ink }]}
        />

        <View style={styles.footerRow}>
          <View style={styles.footerLeft}>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Open composer menu"
              onPress={() => setPlusMenuOpen((prev) => !prev)}
              style={[
                styles.plusBtn,
                {
                  backgroundColor: plusMenuOpen ? theme.sunk : "transparent",
                  borderColor: plusMenuOpen ? theme.lineStrong : "transparent",
                },
              ]}
            >
              <PlusIcon size={20} color={plusMenuOpen ? theme.ink : theme.soft} />
            </Pressable>

            {activeMediaMode ? (
              <View
                style={[
                  styles.compactModeChip,
                  { backgroundColor: theme.sunk, borderColor: theme.line },
                ]}
              >
                <Pressable
                  accessibilityRole="button"
                  onPress={() => setPlusMenuOpen(true)}
                  style={styles.compactModeLabelBtn}
                >
                  {activeMediaMode === "image" ? (
                    <ImageIcon size={12} color={theme.soft} />
                  ) : (
                    <FilmIcon size={12} color={theme.soft} />
                  )}
                  <Text style={[styles.compactModeText, { color: theme.ink }]}>
                    {mediaModeLabel(activeMediaMode)}
                  </Text>
                </Pressable>

                {activeMediaMode !== "image" && onChangeVideoSize ? (
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => onChangeVideoSize(nextVideoAspectSize(videoSize))}
                    style={[
                      styles.compactPillBtn,
                      {
                        backgroundColor: theme.surface2,
                        borderColor: theme.hairlineSubtle,
                      },
                    ]}
                  >
                    <Text style={[styles.compactPillText, { color: theme.soft }]}>
                      {videoAspectBadgeForSize(videoSize)}
                    </Text>
                  </Pressable>
                ) : null}

                {activeMediaMode === "video" && onChangeVideoSeconds ? (
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => onChangeVideoSeconds(videoSeconds === 5 ? 3 : 5)}
                    style={[
                      styles.compactPillBtn,
                      {
                        backgroundColor: theme.surface2,
                        borderColor: theme.hairlineSubtle,
                      },
                    ]}
                  >
                    <Text style={[styles.compactPillText, { color: theme.soft }]}>
                      {videoSeconds}s
                    </Text>
                  </Pressable>
                ) : null}

                {activeMediaMode === "image" ? (
                  <Text style={[styles.compactMutedText, { color: theme.muted }]}>
                    1024px
                  </Text>
                ) : null}
              </View>
            ) : null}
          </View>

          <View style={styles.footerRight}>
            {modelLabel && onOpenModelPicker ? (
              <Pressable
                accessibilityRole="button"
                onPress={onOpenModelPicker}
                style={[
                  styles.modelPill,
                  { backgroundColor: theme.sunk, borderColor: theme.line },
                ]}
              >
                <Text
                  numberOfLines={1}
                  style={[styles.modelPillText, { color: theme.ink }]}
                >
                  {modelLabel} ▾
                </Text>
              </Pressable>
            ) : null}

            {onToggleDictation ? (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Dictate"
                onPress={onToggleDictation}
                style={[
                  styles.micBtn,
                  {
                    backgroundColor: voiceDictationActive ? theme.infoBg : "transparent",
                    borderColor: voiceDictationActive ? theme.infoInk : "transparent",
                  },
                ]}
              >
                <MicIcon
                  size={18}
                  color={voiceDictationActive ? theme.infoInk : theme.soft}
                />
                {voiceDictationActive ? (
                  <View
                    style={[
                      styles.micActiveDot,
                      { backgroundColor: theme.infoInk },
                    ]}
                  />
                ) : null}
              </Pressable>
            ) : null}

            {!showDuplexTalk || sendActive ? (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Send message"
                onPress={canSubmit ? onSubmit : undefined}
                disabled={!canSubmit}
                style={[
                  styles.sendBtn,
                  {
                    backgroundColor: sendActive ? theme.accent : theme.sunk,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.sendArrow,
                    { color: sendActive ? theme.accentInk : theme.muted },
                  ]}
                >
                  ↑
                </Text>
              </Pressable>
            ) : null}

            {showDuplexTalk ? (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel="Talk live"
                onPress={onToggleLiveDuplex}
                style={[
                  styles.duplexTalkBtn,
                  {
                    backgroundColor: liveDuplexActive ? theme.okInk : theme.accent,
                    borderColor: liveDuplexActive ? theme.okInk : theme.accent,
                  },
                ]}
              >
                <AnimatedEignaVoiceMark
                  height={20}
                  color={liveDuplexActive ? theme.canvas : theme.accentInk}
                  active={liveDuplexActive}
                />
              </Pressable>
            ) : null}
          </View>
        </View>
      </View>

      {capabilities ? (
        <Text
          numberOfLines={1}
          style={[styles.capabilitiesCaption, { color: theme.inkFaint }]}
        >
          {formatModelCapabilitiesCaption(capabilities)}
        </Text>
      ) : null}

      <Modal
        visible={plusMenuOpen}
        transparent
        animationType="fade"
        onRequestClose={() => setPlusMenuOpen(false)}
      >
        <Pressable
          style={styles.menuBackdrop}
          onPress={() => setPlusMenuOpen(false)}
        >
          <Pressable
            style={[
              styles.menuSheet,
              {
                backgroundColor: theme.surface2,
                borderColor: theme.lineStrong,
              },
            ]}
            onPress={(e) => e.stopPropagation()}
          >
            <ScrollView
              bounces={false}
              showsVerticalScrollIndicator={false}
              contentContainerStyle={styles.menuSheetContent}
            >
              {attachActions.map((item) => (
                <Pressable
                  key={item.id}
                  accessibilityRole="button"
                  onPress={() => handleMenuAction(item.id)}
                  style={styles.menuRow}
                >
                  <View
                    style={[
                      styles.menuIconWrap,
                      { backgroundColor: theme.surface3 },
                    ]}
                  >
                    {renderMenuIcon(item.id, theme.soft)}
                  </View>
                  <View style={styles.menuRowTextWrap}>
                    <Text style={[styles.menuRowTitle, { color: theme.ink }]}>
                      {item.title}
                    </Text>
                    <Text style={[styles.menuRowSub, { color: theme.muted }]}>
                      {item.subtitle}
                    </Text>
                  </View>
                </Pressable>
              ))}

              {capabilityActions.length > 0 ? (
                <>
                  <View
                    style={[
                      styles.menuSectionHeader,
                      { borderTopColor: theme.hairlineSubtle },
                    ]}
                  >
                    <Text style={[styles.menuSectionLabel, { color: theme.muted }]}>
                      Model Capabilities
                    </Text>
                  </View>
                  {capabilityActions.map((item) => {
                    const active = isActionActive(item.id);
                    return (
                      <Pressable
                        key={item.id}
                        accessibilityRole="button"
                        onPress={() => handleMenuAction(item.id)}
                        style={[
                          styles.menuRow,
                          active ? { backgroundColor: theme.okBg } : null,
                        ]}
                      >
                        <View
                          style={[
                            styles.menuIconWrap,
                            { backgroundColor: theme.surface3 },
                          ]}
                        >
                          {renderMenuIcon(
                            item.id,
                            active ? theme.okInk : theme.soft
                          )}
                        </View>
                        <View style={styles.menuRowTextWrap}>
                          <Text style={[styles.menuRowTitle, { color: theme.ink }]}>
                            {item.title}
                          </Text>
                          <Text style={[styles.menuRowSub, { color: theme.muted }]}>
                            {item.subtitle}
                          </Text>
                        </View>
                        {active ? (
                          <View style={styles.menuActivePill}>
                            <View
                              style={[
                                styles.menuActiveDot,
                                { backgroundColor: theme.okInk },
                              ]}
                            />
                            <Text
                              style={[
                                styles.menuActiveText,
                                { color: theme.okInk },
                              ]}
                            >
                              Active
                            </Text>
                          </View>
                        ) : null}
                      </Pressable>
                    );
                  })}
                </>
              ) : null}
            </ScrollView>
          </Pressable>
        </Pressable>
      </Modal>
    </View>
  );
};

const styles = StyleSheet.create({
  outerWrap: {
    width: "100%",
    gap: 6,
  },
  card: {
    borderRadius: 20,
    borderWidth: 1,
    paddingHorizontal: 14,
    paddingTop: 12,
    paddingBottom: 10,
    gap: 10,
    shadowOffset: { width: 0, height: 4 },
    shadowOpacity: 0.06,
    shadowRadius: 12,
    elevation: 2,
  },
  noticeBanner: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
    paddingHorizontal: 10,
    paddingVertical: 6,
    borderRadius: 10,
    borderWidth: 1,
  },
  noticeText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
    flex: 1,
  },
  noticeDismiss: {
    paddingHorizontal: 4,
  },
  imagePreviewStrip: {
    flexDirection: "row",
    alignItems: "center",
    gap: 12,
  },
  imageThumbWrap: {
    width: 64,
    height: 64,
    borderRadius: 12,
    borderWidth: 1,
    overflow: "hidden",
    position: "relative",
  },
  imageThumb: {
    width: "100%",
    height: "100%",
  },
  imageThumbFallback: {
    flex: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  imageThumbRemoveBtn: {
    position: "absolute",
    top: 4,
    right: 4,
    width: 20,
    height: 20,
    borderRadius: 10,
    backgroundColor: "rgba(13,14,16,0.8)",
    borderWidth: 1,
    borderColor: "rgba(255,255,255,0.22)",
    alignItems: "center",
    justifyContent: "center",
  },
  imageThumbRemoveText: {
    color: "#ffffff",
    fontFamily: FONTS.semibold,
    fontSize: 12,
    lineHeight: 14,
  },
  imageMetaCol: {
    flex: 1,
    alignItems: "flex-start",
    gap: 4,
  },
  imageMetaTitle: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  imageRolePill: {
    paddingHorizontal: 8,
    paddingVertical: 2,
    borderRadius: 999,
  },
  imageRolePillText: {
    fontFamily: FONTS.medium,
    fontSize: 10,
  },
  editStrip: {
    flexDirection: "row",
    flexWrap: "wrap",
    alignItems: "center",
    gap: 6,
  },
  presetChip: {
    paddingHorizontal: 9,
    paddingVertical: 4,
    borderRadius: 999,
    borderWidth: 1,
  },
  presetChipText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  attachedPill: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    paddingHorizontal: 9,
    paddingVertical: 4,
    borderRadius: 999,
    borderWidth: 1,
  },
  input: {
    fontFamily: FONTS.regular,
    fontSize: 15,
    lineHeight: 21,
    minHeight: 42,
    maxHeight: 120,
    textAlignVertical: "top",
    paddingVertical: 0,
  },
  footerRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
  },
  footerLeft: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    flexShrink: 1,
  },
  footerRight: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    flexShrink: 0,
  },
  plusBtn: {
    width: 38,
    height: 38,
    borderRadius: 19,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  compactModeChip: {
    flexDirection: "row",
    alignItems: "center",
    gap: 4,
    height: 30,
    paddingHorizontal: 8,
    borderRadius: 999,
    borderWidth: 1,
  },
  compactModeLabelBtn: {
    flexDirection: "row",
    alignItems: "center",
    gap: 4,
    paddingRight: 2,
  },
  compactModeText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  compactPillBtn: {
    paddingHorizontal: 6,
    paddingVertical: 2,
    borderRadius: 999,
    borderWidth: 1,
  },
  compactPillText: {
    fontFamily: FONTS.medium,
    fontSize: 10.5,
  },
  compactMutedText: {
    fontFamily: FONTS.regular,
    fontSize: 10.5,
  },
  modelPill: {
    paddingHorizontal: 11,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
    maxWidth: 160,
  },
  modelPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  micBtn: {
    width: 36,
    height: 36,
    borderRadius: 18,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
    position: "relative",
  },
  micActiveDot: {
    position: "absolute",
    top: 6,
    right: 6,
    width: 6,
    height: 6,
    borderRadius: 3,
  },
  sendBtn: {
    width: 36,
    height: 36,
    borderRadius: 18,
    alignItems: "center",
    justifyContent: "center",
  },
  sendArrow: {
    fontFamily: FONTS.semibold,
    fontSize: 16,
    lineHeight: 19,
  },
  duplexTalkBtn: {
    width: 38,
    height: 38,
    borderRadius: 19,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  capabilitiesCaption: {
    fontFamily: FONTS.regular,
    fontSize: 11,
    textAlign: "center",
    paddingHorizontal: 8,
  },
  menuBackdrop: {
    flex: 1,
    backgroundColor: "rgba(0,0,0,0.42)",
    justifyContent: "flex-end",
    alignItems: "center",
    paddingHorizontal: 14,
    paddingBottom: 24,
  },
  menuSheet: {
    width: "100%",
    maxWidth: 360,
    maxHeight: 460,
    borderRadius: 18,
    borderWidth: 1,
    padding: 8,
  },
  menuSheetContent: {
    gap: 2,
  },
  menuRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 10,
    paddingHorizontal: 10,
    paddingVertical: 9,
    borderRadius: 11,
  },
  menuIconWrap: {
    width: 30,
    height: 30,
    borderRadius: 9,
    alignItems: "center",
    justifyContent: "center",
  },
  menuRowTextWrap: {
    flex: 1,
    gap: 1,
  },
  menuRowTitle: {
    fontFamily: FONTS.medium,
    fontSize: 13.5,
  },
  menuRowSub: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  menuSectionHeader: {
    marginTop: 4,
    paddingTop: 8,
    paddingHorizontal: 10,
    paddingBottom: 4,
    borderTopWidth: 1,
  },
  menuSectionLabel: {
    fontFamily: FONTS.semibold,
    fontSize: 11,
  },
  menuActivePill: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
  },
  menuActiveDot: {
    width: 6,
    height: 6,
    borderRadius: 3,
  },
  menuActiveText: {
    fontFamily: FONTS.semibold,
    fontSize: 11,
  },
  replyBanner: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    paddingHorizontal: 10,
    paddingVertical: 7,
    borderRadius: 12,
    borderWidth: 1,
  },
  replyStripe: {
    width: 2.5,
    alignSelf: "stretch",
    borderRadius: 999,
  },
  replyBody: {
    flex: 1,
    minWidth: 0,
    gap: 1,
  },
  replySender: {
    fontFamily: FONTS.semibold,
    fontSize: 11,
  },
  replyPreview: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  slashPaletteCard: {
    borderRadius: 14,
    borderWidth: 1,
    paddingHorizontal: 10,
    paddingVertical: 6,
  },
  slashPaletteHeader: {
    fontFamily: FONTS.semibold,
    fontSize: 10.5,
    paddingHorizontal: 4,
    paddingBottom: 4,
  },
  slashRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
    paddingVertical: 7,
    paddingHorizontal: 4,
  },
  slashRowLeft: {
    flex: 1,
    minWidth: 0,
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  slashTrigger: {
    fontFamily: FONTS.semibold,
    fontSize: 12.5,
  },
  slashDesc: {
    flex: 1,
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  slashScopePill: {
    paddingHorizontal: 7,
    paddingVertical: 2,
    borderRadius: 999,
  },
  slashScopeText: {
    fontFamily: FONTS.medium,
    fontSize: 10,
  },
});
