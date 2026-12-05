import type { ImageSourcePropType } from "react-native";
import { AvatarId } from "./avatarCatalog";

export * from "./avatarCatalog";

export const AVATAR_IMAGES: Record<AvatarId, ImageSourcePropType> = {
  b01: require("../../assets/avatars/b01.webp"),
  b02: require("../../assets/avatars/b02.webp"),
  b03: require("../../assets/avatars/b03.webp"),
  b04: require("../../assets/avatars/b04.webp"),
  b05: require("../../assets/avatars/b05.webp"),
  b06: require("../../assets/avatars/b06.webp"),
  b07: require("../../assets/avatars/b07.webp"),
  b08: require("../../assets/avatars/b08.webp"),
  b09: require("../../assets/avatars/b09.webp"),
  b10: require("../../assets/avatars/b10.webp"),
};
