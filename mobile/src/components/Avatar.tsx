import React from "react";
import { Image, StyleSheet, View } from "react-native";
import { AVATAR_IMAGES, resolveAvatarId } from "../data/avatars";
import { useTheme } from "../theme/ThemeContext";

interface AvatarProps {
  outfitId?: string | null;
  size?: number;
  rounded?: "full" | "card";
  ringColor?: string;
}

export const Avatar: React.FC<AvatarProps> = ({
  outfitId,
  size = 44,
  rounded = "full",
  ringColor,
}) => {
  const { theme } = useTheme();
  const id = resolveAvatarId(outfitId);
  const borderRadius = rounded === "full" ? size / 2 : Math.round(size * 0.24);

  return (
    <View
      style={[
        styles.frame,
        {
          width: size,
          height: size,
          borderRadius,
          backgroundColor: "#0e1116",
          borderColor: ringColor ?? theme.line,
          borderWidth: ringColor ? 1.5 : 1,
        },
      ]}
    >
      <Image
        source={AVATAR_IMAGES[id]}
        style={{ width: size, height: size, borderRadius }}
        resizeMode="cover"
      />
    </View>
  );
};

const styles = StyleSheet.create({
  frame: {
    overflow: "hidden",
    flexShrink: 0,
    alignItems: "center",
    justifyContent: "center",
  },
});
