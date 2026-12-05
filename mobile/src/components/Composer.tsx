import React from "react";
import { Pressable, StyleSheet, Text, TextInput, View } from "react-native";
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
}

export const Composer: React.FC<ComposerProps> = ({
  value,
  onChangeText,
  onSubmit,
  placeholder = "Message...",
  modelLabel,
  onOpenModelPicker,
  disabled = false,
}) => {
  const { theme } = useTheme();
  const canSend = value.trim().length > 0 && !disabled;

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
      <TextInput
        value={value}
        onChangeText={onChangeText}
        placeholder={placeholder}
        placeholderTextColor={theme.muted}
        multiline
        returnKeyType="send"
        onSubmitEditing={canSend ? onSubmit : undefined}
        style={[styles.input, { color: theme.ink }]}
      />
      <View style={styles.footerRow}>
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
    gap: 8,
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
