import React from "react";
import { Pressable, StyleSheet, Text, TextInput, View } from "react-native";
import {
  composerPlaceholderForCapabilities,
  effectiveMediaMode,
  MediaGenMode,
  ModelCapabilities,
  VIDEO_ASPECT_PRESETS,
  VIDEO_DURATION_OPTIONS,
  VideoDurationSeconds,
} from "../modelCapabilities";
import { FONTS } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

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
  liveDuplexActive?: boolean;
  onToggleLiveDuplex?: () => void;
  voiceDictationActive?: boolean;
  onToggleDictation?: () => void;
  notice?: string | null;
  onDismissNotice?: () => void;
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
  liveDuplexActive = false,
  onToggleLiveDuplex,
  voiceDictationActive = false,
  onToggleDictation,
  notice,
  onDismissNotice,
}) => {
  const { theme } = useTheme();
  const canSend = value.trim().length > 0 && !disabled;
  const activeMediaMode = capabilities
    ? effectiveMediaMode(capabilities, mediaMode)
    : null;
  const resolvedPlaceholder = capabilities
    ? composerPlaceholderForCapabilities(capabilities, mediaMode, placeholder)
    : placeholder;

  return (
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

      {capabilities && activeMediaMode ? (
        <View style={styles.mediaBar}>
          {capabilities.videoGen && capabilities.imageGen && onChangeMediaMode ? (
            <View
              style={[
                styles.modeSegment,
                { backgroundColor: theme.sunk, borderColor: theme.line },
              ]}
            >
              {(["video", "image"] as const).map((modeOption) => {
                const selected = activeMediaMode === modeOption;
                return (
                  <Pressable
                    key={modeOption}
                    accessibilityRole="button"
                    onPress={() => onChangeMediaMode(modeOption)}
                    style={[
                      styles.modeChip,
                      {
                        backgroundColor: selected ? theme.accent : "transparent",
                      },
                    ]}
                  >
                    <Text
                      style={[
                        styles.modeChipText,
                        { color: selected ? theme.accentInk : theme.soft },
                      ]}
                    >
                      {modeOption === "video" ? "Video" : "Image"}
                    </Text>
                  </Pressable>
                );
              })}
            </View>
          ) : null}

          {activeMediaMode === "video" ? (
            <>
              <View style={styles.presetGroup}>
                {VIDEO_ASPECT_PRESETS.map((preset) => {
                  const selected = videoSize === preset.size;
                  return (
                    <Pressable
                      key={preset.id}
                      accessibilityRole="button"
                      onPress={() => onChangeVideoSize?.(preset.size)}
                      style={[
                        styles.presetChip,
                        {
                          backgroundColor: selected ? theme.surface2 : theme.sunk,
                          borderColor: selected ? theme.lineStrong : theme.hairlineSubtle,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.presetChipText,
                          { color: selected ? theme.ink : theme.muted },
                        ]}
                      >
                        {preset.label}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>
              <View style={styles.presetGroup}>
                {VIDEO_DURATION_OPTIONS.map((secs) => {
                  const selected = videoSeconds === secs;
                  return (
                    <Pressable
                      key={secs}
                      accessibilityRole="button"
                      onPress={() => onChangeVideoSeconds?.(secs)}
                      style={[
                        styles.presetChip,
                        {
                          backgroundColor: selected ? theme.surface2 : theme.sunk,
                          borderColor: selected ? theme.lineStrong : theme.hairlineSubtle,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.presetChipText,
                          { color: selected ? theme.ink : theme.muted },
                        ]}
                      >
                        {secs}s
                      </Text>
                    </Pressable>
                  );
                })}
              </View>
            </>
          ) : (
            <View
              style={[
                styles.presetChip,
                { backgroundColor: theme.sunk, borderColor: theme.hairlineSubtle },
              ]}
            >
              <Text style={[styles.presetChipText, { color: theme.muted }]}>
                1024x1024 · PNG
              </Text>
            </View>
          )}
        </View>
      ) : null}

      <TextInput
        value={value}
        onChangeText={onChangeText}
        placeholder={resolvedPlaceholder}
        placeholderTextColor={theme.muted}
        multiline
        returnKeyType="send"
        onSubmitEditing={canSend ? onSubmit : undefined}
        style={[styles.input, { color: theme.ink }]}
      />
      <View style={styles.footerRow}>
        {capabilities?.audioDuplexLive && onToggleLiveDuplex ? (
          <Pressable
            accessibilityRole="button"
            onPress={onToggleLiveDuplex}
            style={[
              styles.voicePill,
              {
                backgroundColor: liveDuplexActive ? theme.okBg : theme.sunk,
                borderColor: liveDuplexActive ? theme.okInk : theme.line,
              },
            ]}
          >
            <Text
              style={[
                styles.voicePillText,
                { color: liveDuplexActive ? theme.okInk : theme.ink },
              ]}
            >
              {liveDuplexActive ? "Live Duplex · Selected" : "Live Duplex"}
            </Text>
          </Pressable>
        ) : onToggleDictation ? (
          <Pressable
            accessibilityRole="button"
            onPress={onToggleDictation}
            style={[
              styles.voicePill,
              {
                backgroundColor: voiceDictationActive ? theme.infoBg : "transparent",
                borderColor: voiceDictationActive ? theme.infoInk : theme.hairlineSubtle,
              },
            ]}
          >
            <Text
              style={[
                styles.voicePillText,
                { color: voiceDictationActive ? theme.infoInk : theme.soft },
              ]}
            >
              {voiceDictationActive ? "Dictate · Clip" : "Dictate"}
            </Text>
          </Pressable>
        ) : null}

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

        <Pressable
          accessibilityRole="button"
          accessibilityLabel="Send message"
          onPress={canSend ? onSubmit : undefined}
          disabled={!canSend}
          style={[
            styles.sendBtn,
            {
              backgroundColor: canSend ? theme.accent : theme.sunk,
            },
          ]}
        >
          <Text
            style={[
              styles.sendArrow,
              { color: canSend ? theme.accentInk : theme.muted },
            ]}
          >
            ↑
          </Text>
        </Pressable>
      </View>
    </View>
  );
};

const styles = StyleSheet.create({
  card: {
    borderRadius: 18,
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
  mediaBar: {
    flexDirection: "row",
    flexWrap: "wrap",
    alignItems: "center",
    gap: 6,
  },
  modeSegment: {
    flexDirection: "row",
    alignItems: "center",
    borderRadius: 999,
    borderWidth: 1,
    padding: 2,
    gap: 2,
  },
  modeChip: {
    paddingHorizontal: 9,
    paddingVertical: 3,
    borderRadius: 999,
  },
  modeChipText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  presetGroup: {
    flexDirection: "row",
    flexWrap: "wrap",
    alignItems: "center",
    gap: 4,
  },
  presetChip: {
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderRadius: 999,
    borderWidth: 1,
  },
  presetChipText: {
    fontFamily: FONTS.medium,
    fontSize: 10.5,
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
    justifyContent: "flex-end",
    flexWrap: "wrap",
    gap: 8,
  },
  voicePill: {
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
  },
  voicePillText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  modelPill: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
    maxWidth: 220,
  },
  modelPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  sendBtn: {
    width: 32,
    height: 32,
    borderRadius: 16,
    alignItems: "center",
    justifyContent: "center",
  },
  sendArrow: {
    fontFamily: FONTS.semibold,
    fontSize: 15,
    lineHeight: 18,
  },
});
