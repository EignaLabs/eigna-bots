import React from "react";
import { Pressable, StyleSheet, Text, View } from "react-native";
import { Avatar } from "./Avatar";
import { FONTS } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface TopBarProps {
  title: string;
  subtitle?: string;
  avatarOutfitId?: string | null;
  avatarCustomB64?: string | null;
  attentionDot?: "blue" | "amber" | null;
  onOpenDrawer: () => void;
  rightAction?: {
    label: string;
    onPress: () => void;
    tone?: "default" | "accent" | "ok";
  };
  rightNode?: React.ReactNode;
}

export const TopBar: React.FC<TopBarProps> = ({
  title,
  subtitle,
  avatarOutfitId,
  avatarCustomB64,
  attentionDot,
  onOpenDrawer,
  rightAction,
  rightNode,
}) => {
  const { theme } = useTheme();

  const rightBg =
    rightAction?.tone === "accent"
      ? theme.accent
      : rightAction?.tone === "ok"
        ? theme.okBg
        : theme.surface;
  const rightInk =
    rightAction?.tone === "accent"
      ? theme.accentInk
      : rightAction?.tone === "ok"
        ? theme.okInk
        : theme.ink;
  const rightBorder =
    rightAction?.tone === "accent"
      ? theme.accent
      : rightAction?.tone === "ok"
        ? theme.okInk
        : theme.line;

  return (
    <View
      style={[
        styles.bar,
        {
          backgroundColor: theme.canvas,
          borderBottomColor: theme.line,
        },
      ]}
    >
      <View style={styles.leftGroup}>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel="Open navigation menu"
          onPress={onOpenDrawer}
          style={[
            styles.menuButton,
            { backgroundColor: theme.surface, borderColor: theme.line },
          ]}
        >
          <View style={[styles.menuLine, { backgroundColor: theme.ink }]} />
          <View style={[styles.menuLineShort, { backgroundColor: theme.ink }]} />
          <View style={[styles.menuLine, { backgroundColor: theme.ink }]} />
          {attentionDot ? (
            <View
              style={[
                styles.dot,
                {
                  backgroundColor:
                    attentionDot === "amber" ? theme.amberDot : theme.unreadDot,
                  borderColor: theme.canvas,
                },
              ]}
            />
          ) : null}
        </Pressable>

        {avatarOutfitId ? (
          <Avatar
            outfitId={avatarOutfitId}
            customAvatarB64={avatarCustomB64}
            size={26}
          />
        ) : null}

        <View style={styles.titleWrap}>
          <Text
            numberOfLines={1}
            style={[styles.title, { color: theme.ink }]}
          >
            {title}
          </Text>
          {subtitle ? (
            <Text
              numberOfLines={1}
              style={[styles.subtitle, { color: theme.soft }]}
            >
              {subtitle}
            </Text>
          ) : null}
        </View>
      </View>

      {rightNode ? (
        <View style={styles.rightWrap}>{rightNode}</View>
      ) : rightAction ? (
        <Pressable
          accessibilityRole="button"
          onPress={rightAction.onPress}
          style={[
            styles.rightPill,
            { backgroundColor: rightBg, borderColor: rightBorder },
          ]}
        >
          <Text style={[styles.rightPillText, { color: rightInk }]}>
            {rightAction.label}
          </Text>
        </Pressable>
      ) : null}
    </View>
  );
};

const styles = StyleSheet.create({
  bar: {
    height: 56,
    paddingHorizontal: 14,
    borderBottomWidth: 1,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
  },
  leftGroup: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    flex: 1,
    minWidth: 0,
  },
  menuButton: {
    width: 36,
    height: 36,
    borderRadius: 10,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
    gap: 4,
    position: "relative",
  },
  menuLine: {
    width: 15,
    height: 1.7,
    borderRadius: 1,
  },
  menuLineShort: {
    width: 11,
    height: 1.7,
    borderRadius: 1,
    alignSelf: "flex-start",
    marginLeft: 10,
  },
  dot: {
    position: "absolute",
    top: -3,
    right: -3,
    width: 10,
    height: 10,
    borderRadius: 5,
    borderWidth: 2,
  },
  titleWrap: {
    flex: 1,
    minWidth: 0,
  },
  title: {
    fontFamily: FONTS.semibold,
    fontSize: 15,
    lineHeight: 20,
  },
  subtitle: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
    lineHeight: 14,
  },
  rightWrap: {
    flexShrink: 0,
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
  },
  rightPill: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
    flexShrink: 0,
  },
  rightPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
});
