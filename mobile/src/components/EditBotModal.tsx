import React, { useEffect, useState } from "react";
import {
  ActivityIndicator,
  Modal,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import { AvatarId } from "../data/avatars";
import {
  CoWorker,
  DEFAULT_BOT_VOICE_ID,
  isImmutableOrchestratorBot,
} from "../lib/appState";
import { BotVoiceProfile } from "../lib/gatewayApi";
import { VoicePlaybackPhase } from "../lib/voicePlayback";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";
import { LookCarousel } from "./LookCarousel";

export interface EditBotSavePayload {
  name?: string;
  role: string;
  systemPrompt: string;
  outfitId: AvatarId;
  customAvatarB64: string | null;
  voiceId: string;
  inheritHostSkills: boolean;
}

interface EditBotModalProps {
  visible: boolean;
  bot: CoWorker | null;
  voices: readonly BotVoiceProfile[];
  hideOrchestratorBot: boolean;
  voicePreviewPhaseFor: (voiceId: string) => VoicePlaybackPhase;
  onPreviewVoice: (voiceId: string) => void;
  onGenerateAvatar?: (prompt: string) => Promise<string>;
  onClose: () => void;
  onSave: (botId: string, payload: EditBotSavePayload) => void;
  onDelete: (botId: string) => void;
  onToggleHideOrchestrator: (hide: boolean) => void;
}

export const EditBotModal: React.FC<EditBotModalProps> = ({
  visible,
  bot,
  voices,
  hideOrchestratorBot,
  voicePreviewPhaseFor,
  onPreviewVoice,
  onGenerateAvatar,
  onClose,
  onSave,
  onDelete,
  onToggleHideOrchestrator,
}) => {
  const { theme } = useTheme();
  const [name, setName] = useState("");
  const [role, setRole] = useState("");
  const [instructions, setInstructions] = useState("");
  const [outfitId, setOutfitId] = useState<AvatarId>("b01");
  const [customAvatarB64, setCustomAvatarB64] = useState<string | null>(null);
  const [voiceId, setVoiceId] = useState<string>(DEFAULT_BOT_VOICE_ID);
  const [inheritHostSkills, setInheritHostSkills] = useState(true);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!bot || !visible) return;
    setName(bot.name);
    setRole(bot.role);
    setInstructions(bot.systemPrompt);
    setOutfitId(bot.outfitId);
    setCustomAvatarB64(bot.customAvatarB64 ?? null);
    setVoiceId(bot.voiceId?.trim() || DEFAULT_BOT_VOICE_ID);
    setInheritHostSkills(bot.inheritHostSkills ?? true);
    setConfirmDelete(false);
    setError(null);
  }, [bot, visible]);

  if (!bot) return null;
  const immutable = isImmutableOrchestratorBot(bot);

  const handleSave = () => {
    if (!immutable && !name.trim()) {
      setError("Bot name cannot be empty.");
      return;
    }
    onSave(bot.id, {
      ...(immutable ? {} : { name: name.trim() }),
      role: role.trim() || bot.role,
      systemPrompt: instructions.trim() || bot.systemPrompt,
      outfitId,
      customAvatarB64,
      voiceId,
      inheritHostSkills,
    });
    onClose();
  };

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
            styles.card,
            { backgroundColor: theme.surface, borderColor: theme.lineStrong },
          ]}
        >
          <View style={[styles.header, { borderBottomColor: theme.line }]}>
            <Text style={[styles.title, { color: theme.ink }]}>Edit Bot</Text>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Close edit bot modal"
              onPress={onClose}
              style={styles.closeBtn}
            >
              <Text style={[styles.closeText, { color: theme.muted }]}>×</Text>
            </Pressable>
          </View>

          <ScrollView
            style={styles.scroll}
            contentContainerStyle={styles.scrollContent}
            keyboardShouldPersistTaps="handled"
            showsVerticalScrollIndicator={false}
          >
            <LookCarousel
              selectedOutfit={outfitId}
              customAvatarB64={customAvatarB64}
              onSelectOutfit={setOutfitId}
              onChangeCustomAvatar={setCustomAvatarB64}
              onGenerateAvatar={onGenerateAvatar}
            />

            <View style={styles.fieldGroup}>
              <Text style={[styles.fieldLabel, { color: theme.soft }]}>
                Name
              </Text>
              <TextInput
                value={name}
                onChangeText={(txt) => {
                  setName(txt);
                  setError(null);
                }}
                editable={!immutable}
                placeholder="Bot name"
                placeholderTextColor={theme.muted}
                style={[
                  styles.input,
                  {
                    backgroundColor: immutable ? theme.sunk : theme.canvas,
                    borderColor: theme.lineStrong,
                    color: immutable ? theme.muted : theme.ink,
                  },
                ]}
              />
              {immutable ? (
                <Text style={[styles.helperText, { color: theme.muted }]}>
                  Orchestrator Bot name is reserved across devices.
                </Text>
              ) : null}
            </View>

            <View style={styles.fieldGroup}>
              <Text style={[styles.fieldLabel, { color: theme.soft }]}>
                Role
              </Text>
              <TextInput
                value={role}
                onChangeText={setRole}
                placeholder="Specialist role"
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
                  styles.inputMulti,
                  {
                    backgroundColor: theme.canvas,
                    borderColor: theme.lineStrong,
                    color: theme.ink,
                  },
                ]}
              />
            </View>

            {/* Persistent Voice selector with 3-state Preview */}
            <View style={styles.fieldGroup}>
              <View style={styles.rowBetween}>
                <Text style={[styles.fieldLabel, { color: theme.soft }]}>
                  Voice
                </Text>
                <Pressable
                  accessibilityRole="button"
                  onPress={() => onPreviewVoice(voiceId)}
                  style={[
                    styles.previewBtn,
                    {
                      backgroundColor:
                        voicePreviewPhaseFor(voiceId) === "playing"
                          ? theme.okBg
                          : theme.surface2,
                      borderColor:
                        voicePreviewPhaseFor(voiceId) === "playing"
                          ? theme.okInk
                          : theme.lineStrong,
                    },
                  ]}
                >
                  {voicePreviewPhaseFor(voiceId) === "loading" ? (
                    <View style={styles.loadingRow}>
                      <ActivityIndicator size="small" color={theme.ink} />
                      <Text
                        style={[styles.previewBtnText, { color: theme.ink }]}
                      >
                        Loading...
                      </Text>
                    </View>
                  ) : (
                    <Text
                      style={[
                        styles.previewBtnText,
                        {
                          color:
                            voicePreviewPhaseFor(voiceId) === "playing"
                              ? theme.okInk
                              : theme.ink,
                        },
                      ]}
                    >
                      {voicePreviewPhaseFor(voiceId) === "playing"
                        ? "Stop"
                        : "Preview"}
                    </Text>
                  )}
                </Pressable>
              </View>
              <View style={styles.chipWrap}>
                {voices.map((v) => {
                  const active = v.id === voiceId;
                  return (
                    <Pressable
                      key={v.id}
                      accessibilityRole="button"
                      onPress={() => setVoiceId(v.id)}
                      style={[
                        styles.voiceChip,
                        {
                          backgroundColor: active
                            ? theme.accent
                            : theme.surface2,
                          borderColor: active ? theme.accent : theme.line,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.voiceChipText,
                          { color: active ? theme.accentInk : theme.ink },
                        ]}
                      >
                        {v.origin === "cloned" ? `${v.name} (Cloned)` : v.name}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>
            </View>

            {/* Inherit host skills toggle */}
            <View
              style={[
                styles.toggleRow,
                { backgroundColor: theme.sunk, borderColor: theme.line },
              ]}
            >
              <View style={styles.toggleCopy}>
                <Text style={[styles.toggleTitle, { color: theme.ink }]}>
                  Inherit host skills
                </Text>
                <Text style={[styles.toggleSub, { color: theme.muted }]}>
                  Discover slash commands and skills from host workspaces.
                </Text>
              </View>
              <Pressable
                accessibilityRole="switch"
                accessibilityState={{ checked: inheritHostSkills }}
                onPress={() => setInheritHostSkills((prev) => !prev)}
                style={[
                  styles.switchPill,
                  {
                    backgroundColor: inheritHostSkills
                      ? theme.okBg
                      : theme.surface,
                    borderColor: inheritHostSkills
                      ? theme.okInk
                      : theme.lineStrong,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.switchText,
                    { color: inheritHostSkills ? theme.okInk : theme.ink },
                  ]}
                >
                  {inheritHostSkills ? "ON" : "OFF"}
                </Text>
              </Pressable>
            </View>

            {/* Orchestrator immutability + Hide from sidebar OR Delete Bot confirmation */}
            {immutable ? (
              <View
                style={[
                  styles.immutableBox,
                  { backgroundColor: theme.sunk, borderColor: theme.line },
                ]}
              >
                <Text style={[styles.immutableTitle, { color: theme.ink }]}>
                  Orchestrator Bot cannot be deleted
                </Text>
                <Text style={[styles.toggleSub, { color: theme.muted }]}>
                  You can hide it from the sidebar and restore it anytime from
                  the drawer + menu or Settings.
                </Text>
                <View style={styles.rowBetween}>
                  <Text style={[styles.toggleTitle, { color: theme.ink }]}>
                    Hide from sidebar
                  </Text>
                  <Pressable
                    accessibilityRole="switch"
                    accessibilityState={{ checked: hideOrchestratorBot }}
                    onPress={() =>
                      onToggleHideOrchestrator(!hideOrchestratorBot)
                    }
                    style={[
                      styles.switchPill,
                      {
                        backgroundColor: hideOrchestratorBot
                          ? theme.warnBg
                          : theme.surface,
                        borderColor: hideOrchestratorBot
                          ? theme.warnInk
                          : theme.lineStrong,
                      },
                    ]}
                  >
                    <Text
                      style={[
                        styles.switchText,
                        {
                          color: hideOrchestratorBot
                            ? theme.warnInk
                            : theme.ink,
                        },
                      ]}
                    >
                      {hideOrchestratorBot ? "Hidden" : "Visible"}
                    </Text>
                  </Pressable>
                </View>
              </View>
            ) : confirmDelete ? (
              <View
                style={[
                  styles.dangerConfirmBox,
                  {
                    backgroundColor: theme.dangerBg,
                    borderColor: theme.dangerInk,
                  },
                ]}
              >
                <Text style={[styles.dangerTitle, { color: theme.dangerInk }]}>
                  Delete {bot.name} permanently?
                </Text>
                <Text style={[styles.dangerSub, { color: theme.dangerInk }]}>
                  This removes the Bot across your synced devices and destroys
                  any attached Cloud microVM.
                </Text>
                <View style={styles.dangerActions}>
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => setConfirmDelete(false)}
                    style={[
                      styles.smallBtn,
                      {
                        backgroundColor: theme.surface,
                        borderColor: theme.lineStrong,
                        borderWidth: 1,
                      },
                    ]}
                  >
                    <Text style={[styles.smallBtnText, { color: theme.ink }]}>
                      Cancel
                    </Text>
                  </Pressable>
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => {
                      setConfirmDelete(false);
                      onDelete(bot.id);
                      onClose();
                    }}
                    style={[
                      styles.smallBtn,
                      { backgroundColor: theme.dangerInk },
                    ]}
                  >
                    <Text
                      style={[styles.smallBtnText, { color: theme.canvas }]}
                    >
                      Delete permanently
                    </Text>
                  </Pressable>
                </View>
              </View>
            ) : (
              <Pressable
                accessibilityRole="button"
                onPress={() => setConfirmDelete(true)}
                style={[
                  styles.deleteTriggerBtn,
                  {
                    backgroundColor: theme.dangerBg,
                    borderColor: theme.dangerInk,
                  },
                ]}
              >
                <Text
                  style={[styles.deleteTriggerText, { color: theme.dangerInk }]}
                >
                  Delete Bot
                </Text>
              </Pressable>
            )}

            {error ? (
              <Text style={[styles.errorText, { color: theme.dangerInk }]}>
                {error}
              </Text>
            ) : null}
          </ScrollView>

          <View style={[styles.footer, { borderTopColor: theme.line }]}>
            <Pressable
              accessibilityRole="button"
              onPress={onClose}
              style={[
                styles.footerBtn,
                { backgroundColor: theme.sunk, borderColor: theme.line },
              ]}
            >
              <Text style={[styles.footerBtnText, { color: theme.ink }]}>
                Cancel
              </Text>
            </Pressable>
            <Pressable
              accessibilityRole="button"
              onPress={handleSave}
              style={[styles.footerPrimaryBtn, { backgroundColor: theme.accent }]}
            >
              <Text style={[styles.footerBtnText, { color: theme.accentInk }]}>
                Save changes
              </Text>
            </Pressable>
          </View>
        </View>
      </View>
    </Modal>
  );
};

const styles = StyleSheet.create({
  backdrop: {
    flex: 1,
    alignItems: "center",
    justifyContent: "center",
    padding: 16,
  },
  card: {
    width: "100%",
    maxWidth: 520,
    maxHeight: "88%",
    borderRadius: RADII.xl,
    borderWidth: 1,
    overflow: "hidden",
  },
  header: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 16,
    paddingVertical: 13,
    borderBottomWidth: 1,
  },
  title: {
    fontFamily: FONTS.bold,
    fontSize: 16,
  },
  closeBtn: {
    width: 28,
    height: 28,
    alignItems: "center",
    justifyContent: "center",
  },
  closeText: {
    fontSize: 22,
    lineHeight: 24,
  },
  scroll: {
    maxHeight: 540,
  },
  scrollContent: {
    padding: 16,
    gap: 13,
  },
  fieldGroup: {
    gap: 6,
  },
  fieldLabel: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  helperText: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  input: {
    height: 40,
    borderRadius: 10,
    borderWidth: 1,
    paddingHorizontal: 12,
    fontFamily: FONTS.regular,
    fontSize: 13.5,
  },
  inputMulti: {
    minHeight: 62,
    borderRadius: 10,
    borderWidth: 1,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontFamily: FONTS.regular,
    fontSize: 13.5,
    textAlignVertical: "top",
  },
  rowBetween: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
  },
  previewBtn: {
    paddingHorizontal: 11,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
  },
  loadingRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
  },
  previewBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  chipWrap: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 7,
  },
  voiceChip: {
    paddingHorizontal: 11,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  voiceChipText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  toggleRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    padding: 12,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  toggleCopy: {
    flex: 1,
    gap: 2,
  },
  toggleTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  toggleSub: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
    lineHeight: 16,
  },
  switchPill: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  switchText: {
    fontFamily: FONTS.semibold,
    fontSize: 11.5,
  },
  immutableBox: {
    padding: 12,
    borderRadius: RADII.md,
    borderWidth: 1,
    gap: 8,
  },
  immutableTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  dangerConfirmBox: {
    padding: 12,
    borderRadius: RADII.md,
    borderWidth: 1,
    gap: 8,
  },
  dangerTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  dangerSub: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 17,
  },
  dangerActions: {
    flexDirection: "row",
    gap: 8,
    marginTop: 2,
  },
  smallBtn: {
    paddingHorizontal: 12,
    paddingVertical: 7,
    borderRadius: 999,
  },
  smallBtnText: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
  deleteTriggerBtn: {
    alignSelf: "flex-start",
    paddingHorizontal: 13,
    paddingVertical: 8,
    borderRadius: 999,
    borderWidth: 1,
  },
  deleteTriggerText: {
    fontFamily: FONTS.semibold,
    fontSize: 12.5,
  },
  errorText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  footer: {
    flexDirection: "row",
    justifyContent: "flex-end",
    gap: 8,
    paddingHorizontal: 16,
    paddingVertical: 12,
    borderTopWidth: 1,
  },
  footerBtn: {
    paddingHorizontal: 14,
    paddingVertical: 9,
    borderRadius: 999,
    borderWidth: 1,
  },
  footerPrimaryBtn: {
    paddingHorizontal: 16,
    paddingVertical: 9,
    borderRadius: 999,
  },
  footerBtnText: {
    fontFamily: FONTS.semibold,
    fontSize: 12.5,
  },
});
