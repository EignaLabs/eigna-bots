import React from "react";
import { StyleSheet, View } from "react-native";
import Svg, { Circle, Path, Rect } from "react-native-svg";
import { HarnessItem } from "../lib/appState";
import { useTheme } from "../theme/ThemeContext";
import { PluginBrandIcon } from "./PluginBrandIcon";

interface HarnessBrandIconProps {
  kind: HarnessItem["kind"];
  size?: number;
}

/**
 * Zed / OpenBot-style rounded bordered harness logo tile with automatic Light & Dark contrast.
 */
export const HarnessBrandIcon: React.FC<HarnessBrandIconProps> = ({
  kind,
  size = 34,
}) => {
  const { theme } = useTheme();
  const radius = Math.round(size * 0.26);
  const glyphSize = Math.round(size * 0.58);

  if (kind === "eigna") {
    return (
      <View
        style={[
          styles.eignaWrap,
          {
            width: size,
            height: size,
            borderRadius: radius,
            borderColor: theme.line,
          },
        ]}
      >
        <PluginBrandIcon slug="eigna" name="Eigna" size={size - 2} />
      </View>
    );
  }

  return (
    <View
      style={[
        styles.tile,
        {
          width: size,
          height: size,
          borderRadius: radius,
          backgroundColor: theme.surface2,
          borderColor: theme.line,
        },
      ]}
    >
      {renderHarnessGlyph(kind, glyphSize, theme.ink, theme.okInk)}
    </View>
  );
};

interface HarnessAvatarBadgeProps {
  kind: HarnessItem["kind"];
  ringColor: string;
  size?: number;
}

/**
 * Crisp 18px circular harness-logo badge overlaid at the bottom-right corner of a Bot avatar
 * with a 2px cutout ring matching the surrounding row surface.
 */
export const HarnessAvatarBadge: React.FC<HarnessAvatarBadgeProps> = ({
  kind,
  ringColor,
  size = 18,
}) => {
  const { theme } = useTheme();
  const glyphSize = Math.round(size * 0.56);

  return (
    <View
      style={[
        styles.avatarBadge,
        {
          width: size,
          height: size,
          borderRadius: size / 2,
          borderColor: ringColor,
          backgroundColor: theme.surface2,
        },
      ]}
    >
      {kind === "eigna" ? (
        <PluginBrandIcon slug="eigna" name="Eigna" size={size - 4} />
      ) : (
        renderHarnessGlyph(kind, glyphSize, theme.ink, theme.okInk)
      )}
    </View>
  );
};

function renderHarnessGlyph(
  kind: Exclude<HarnessItem["kind"], "eigna">,
  size: number,
  ink: string,
  accent: string
): React.ReactElement {
  switch (kind) {
    case "burst":
      return (
        <Svg width={size} height={size} viewBox="0 0 24 24">
          <Circle cx="12" cy="12" r="7.5" fill="none" stroke={ink} strokeWidth="1.7" />
          <Path
            d="M12 4.5v15M5.5 8.2l13 7.6M18.5 8.2l-13 7.6"
            fill="none"
            stroke={ink}
            strokeWidth="1.5"
            strokeLinecap="round"
          />
          <Circle cx="12" cy="12" r="2.2" fill={ink} />
        </Svg>
      );
    case "bars":
      return (
        <Svg width={size} height={size} viewBox="0 0 24 24">
          <Path
            d="M5 18L10.5 6h2.2L7.2 18H5zm8.2 0L16 11.5 18.8 18h-2.1l-.7-1.8-.7 1.8h-2.1z"
            fill={ink}
          />
        </Svg>
      );
    case "star":
      return (
        <Svg width={size} height={size} viewBox="0 0 24 24">
          <Path
            d="M12 3c1.2 5.2 3.8 7.8 9 9-5.2 1.2-7.8 3.8-9 9-1.2-5.2-3.8-7.8-9-9 5.2-1.2 7.8-3.8 9-9z"
            fill={ink}
          />
        </Svg>
      );
    case "routes":
      return (
        <Svg width={size} height={size} viewBox="0 0 24 24">
          <Path
            d="M5 7h5l4 10h5M5 17h5l4-10h5"
            fill="none"
            stroke={ink}
            strokeWidth="1.9"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <Circle cx="19" cy="7" r="1.8" fill={accent} />
          <Circle cx="19" cy="17" r="1.8" fill={ink} />
        </Svg>
      );
    case "local":
      return (
        <Svg width={size} height={size} viewBox="0 0 24 24">
          <Rect
            x="5"
            y="6"
            width="14"
            height="12"
            rx="6"
            fill="none"
            stroke={ink}
            strokeWidth="1.8"
          />
          <Circle cx="9.5" cy="11.5" r="1.2" fill={ink} />
          <Circle cx="14.5" cy="11.5" r="1.2" fill={ink} />
          <Path
            d="M10 15h4"
            stroke={ink}
            strokeWidth="1.5"
            strokeLinecap="round"
          />
        </Svg>
      );
    case "studio":
      return (
        <Svg width={size} height={size} viewBox="0 0 24 24">
          <Rect
            x="4"
            y="4"
            width="16"
            height="16"
            rx="3.5"
            fill="none"
            stroke={ink}
            strokeWidth="1.8"
          />
          <Path
            d="M8 9v6h4M14 9v6"
            fill="none"
            stroke={ink}
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </Svg>
      );
    case "mcp":
      return (
        <Svg width={size} height={size} viewBox="0 0 24 24">
          <Path
            d="M4 17l5-6 4 3 7-8"
            fill="none"
            stroke={ink}
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <Circle cx="20" cy="6" r="2.2" fill={accent} />
          <Path
            d="M4 20h16"
            stroke={ink}
            strokeOpacity="0.45"
            strokeWidth="1.6"
            strokeLinecap="round"
          />
        </Svg>
      );
    case "relay":
      return (
        <Svg width={size} height={size} viewBox="0 0 24 24">
          <Rect
            x="3"
            y="4"
            width="18"
            height="13"
            rx="2.5"
            fill="none"
            stroke={ink}
            strokeWidth="1.8"
          />
          <Path
            d="M8.5 20h7M12 17v3"
            fill="none"
            stroke={ink}
            strokeWidth="1.8"
            strokeLinecap="round"
          />
          <Path
            d="M8 9.5l2.4 2-2.4 2M12.5 13.5h3.5"
            fill="none"
            stroke={ink}
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </Svg>
      );
    case "custom":
      return (
        <Svg width={size} height={size} viewBox="0 0 24 24">
          <Rect
            x="3"
            y="4"
            width="18"
            height="16"
            rx="3.5"
            fill="none"
            stroke={ink}
            strokeWidth="1.8"
          />
          <Path
            d="M7.5 9.5l3 2.5-3 2.5M12.5 14.5h4"
            fill="none"
            stroke={ink}
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </Svg>
      );
  }
}

const styles = StyleSheet.create({
  eignaWrap: {
    borderWidth: 1,
    overflow: "hidden",
    alignItems: "center",
    justifyContent: "center",
    flexShrink: 0,
  },
  tile: {
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
    flexShrink: 0,
  },
  avatarBadge: {
    position: "absolute",
    right: -3,
    bottom: -2,
    borderWidth: 2,
    overflow: "hidden",
    alignItems: "center",
    justifyContent: "center",
  },
});
