import React from "react";
import { Image, StyleSheet, View } from "react-native";
import { AVATAR_IMAGES, resolveAvatarId } from "../data/avatars";
import { useTheme } from "../theme/ThemeContext";

interface AvatarProps {
  outfitId?: string | null;
  customAvatarB64?: string | null;
  size?: number;
  rounded?: "full" | "card";
  ringColor?: string;
}

export const Avatar: React.FC<AvatarProps> = ({
  outfitId,
  customAvatarB64,
  size = 44,
  rounded = "full",
  ringColor,
}) => {
  const { theme } = useTheme();
  const id = resolveAvatarId(outfitId);
  const borderRadius = rounded === "full" ? size / 2 : Math.round(size * 0.24);
  const trimmedCustom = customAvatarB64?.trim() || "";
  const imageSource = trimmedCustom
    ? {
        uri: trimmedCustom.startsWith("data:")
          ? trimmedCustom
          : `data:image/png;base64,${trimmedCustom}`,
      }
    : AVATAR_IMAGES[id];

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
        source={imageSource}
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
