import React from "react";
import { StyleSheet, Text, View } from "react-native";
import Svg, { Circle, Path, Polygon, Rect } from "react-native-svg";
import {
  CanonicalPluginBrand,
  canonicalPluginBrand,
  fallbackMonogram,
} from "../lib/pluginBrands";
import { EIGNA_MARK_BASE_CROSSINGS, EIGNA_MARK_VIEWBOX } from "../modelCapabilities";
import { FONTS } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

export { canonicalPluginBrand, fallbackMonogram };
export type { CanonicalPluginBrand };

interface PluginBrandIconProps {
  slug: string;
  name: string;
  size?: number;
}

/**
 * Real company brand SVG marks for all 13 bundled Eigna Bots plugins.
 */
export const PluginBrandIcon: React.FC<PluginBrandIconProps> = ({
  slug,
  name,
  size = 38,
}) => {
  const { theme } = useTheme();
  const brand = canonicalPluginBrand(slug) ?? canonicalPluginBrand(name);
  const radius = Math.round(size * 0.25);

  if (!brand) {
    return (
      <View
        style={[
          styles.tile,
          {
            width: size,
            height: size,
            borderRadius: radius,
            backgroundColor: theme.sunk,
            borderColor: theme.lineStrong,
          },
        ]}
      >
        <Text style={[styles.monogram, { color: theme.ink }]}>
          {fallbackMonogram(name)}
        </Text>
      </View>
    );
  }

  return (
    <View style={[styles.svgWrap, { width: size, height: size, borderRadius: radius }]}>
      {renderBrandSvg(brand, size)}
    </View>
  );
};

function renderBrandSvg(brand: CanonicalPluginBrand, size: number): React.ReactElement {
  switch (brand) {
    case "github":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#181717" />
          <Path
            fill="#ffffff"
            fillRule="evenodd"
            clipRule="evenodd"
            d="M18 7.5C12.2 7.5 7.5 12.2 7.5 18c0 4.64 3.01 8.58 7.18 9.97.53.1.72-.23.72-.51 0-.25-.01-1.08-.01-1.96-2.92.63-3.54-1.24-3.54-1.24-.48-1.21-1.17-1.54-1.17-1.54-.95-.65.07-.64.07-.64 1.06.07 1.61 1.09 1.61 1.09.94 1.61 2.46 1.14 3.06.87.09-.68.37-1.14.67-1.41-2.33-.26-4.78-1.17-4.78-5.19 0-1.15.41-2.08 1.08-2.82-.11-.27-.47-1.33.1-2.78 0 0 .88-.28 2.89 1.08a10.04 10.04 0 0 1 5.26 0c2-1.36 2.88-1.08 2.88-1.08.58 1.45.21 2.51.11 2.78.67.74 1.08 1.67 1.08 2.82 0 4.03-2.46 4.92-4.8 5.18.38.33.71.97.71 1.95 0 1.41-.01 2.55-.01 2.89 0 .28.19.61.73.51A10.51 10.51 0 0 0 28.5 18c0-5.8-4.7-10.5-10.5-10.5Z"
          />
        </Svg>
      );
    case "slack":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#ffffff" stroke="rgba(13,14,16,0.10)" />
          <Path d="M12.3 20.6a2.1 2.1 0 1 1-2.1-2.1h2.1v2.1Zm1.05 0a2.1 2.1 0 1 1 4.2 0v5.25a2.1 2.1 0 1 1-4.2 0V20.6Z" fill="#e01e5a" />
          <Path d="M15.45 12.3a2.1 2.1 0 1 1 2.1-2.1v2.1h-2.1Zm0 1.05a2.1 2.1 0 1 1 0 4.2H10.2a2.1 2.1 0 1 1 0-4.2h5.25Z" fill="#36c5f0" />
          <Path d="M23.7 15.45a2.1 2.1 0 1 1 2.1 2.1h-2.1v-2.1Zm-1.05 0a2.1 2.1 0 1 1-4.2 0V10.2a2.1 2.1 0 1 1 4.2 0v5.25Z" fill="#2eb67d" />
          <Path d="M20.55 23.7a2.1 2.1 0 1 1-2.1 2.1v-2.1h2.1Zm0-1.05a2.1 2.1 0 1 1 0-4.2h5.25a2.1 2.1 0 1 1 0 4.2h-5.25Z" fill="#ecb22e" />
        </Svg>
      );
    case "linear":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#5e6ad2" />
          <Circle cx="18" cy="18" r="9.5" fill="none" stroke="#ffffff" strokeWidth="1.9" />
          <Path d="M10.8 21.8L14.2 25.2M9.7 17.7L18.3 26.3M11.6 13.7L22.3 24.4" stroke="#ffffff" strokeWidth="1.9" strokeLinecap="round" />
        </Svg>
      );
    case "notion":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#ffffff" stroke="rgba(13,14,16,0.12)" />
          <Path
            d="M10.4 10.6l12.2-.9c1-.1 1.3.2 2 .8l2.5 1.8c.4.3.5.4.5.8v12.8c0 .8-.3 1.3-1.3 1.4l-13.4.8c-.8 0-1.2-.1-1.6-.6l-2.5-3.2c-.4-.6-.6-1-.6-1.7V11.8c0-.7.3-1.1 1.2-1.2Z"
            fill="#ffffff"
            stroke="#111111"
            strokeWidth="1.6"
          />
          <Path
            d="M14.2 23.4v-8.8h1.9l4.3 6.2v-6.2h1.8v8.8h-1.8l-4.4-6.3v6.3h-1.8Z"
            fill="#111111"
          />
        </Svg>
      );
    case "jira":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#0052cc" />
          <Path d="M26.2 9.5H17.6a4 4 0 0 0 4 4h1.7v1.6a4 4 0 0 0 4 4V10.6a1.1 1.1 0 0 0-1.1-1.1Z" fill="#ffffff" />
          <Path d="M21.9 13.9h-8.6a4 4 0 0 0 4 4h1.7v1.6a4 4 0 0 0 4 4V15a1.1 1.1 0 0 0-1.1-1.1Z" fill="#a8c7fa" />
          <Path d="M17.5 18.3H8.9a4 4 0 0 0 4 4h1.7V24a4 4 0 0 0 4 4v-8.6a1.1 1.1 0 0 0-1.1-1.1Z" fill="#639bff" />
        </Svg>
      );
    case "hubspot":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#ff7a59" />
          <Circle cx="18.5" cy="18.5" r="4.8" fill="none" stroke="#ffffff" strokeWidth="2.4" />
          <Path d="M18.5 13.7v-3.4M22.7 20.8l3 1.7M14.3 20.9l-2.9 1.9" stroke="#ffffff" strokeWidth="2.2" strokeLinecap="round" />
          <Circle cx="18.5" cy="9.2" r="2.1" fill="#ffffff" />
          <Circle cx="26.8" cy="23.2" r="2.1" fill="#ffffff" />
          <Circle cx="10.4" cy="23.5" r="2.4" fill="#ffffff" />
        </Svg>
      );
    case "stripe":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#635bff" />
          <Path
            d="M17.4 14.3c0-.95.78-1.35 2.02-1.35 1.82 0 4.1.55 5.91 1.54V9.3c-1.98-.78-3.94-1.1-5.91-1.1-4.84 0-8.06 2.53-8.06 6.76 0 6.59 9.07 5.54 9.07 8.38 0 1.12-.97 1.48-2.32 1.48-2 0-4.56-.83-6.59-1.95v5.25c2.24.97 4.51 1.38 6.59 1.38 4.96 0 8.37-2.45 8.37-6.75-.02-7.11-9.08-5.85-9.08-8.45Z"
            fill="#ffffff"
          />
        </Svg>
      );
    case "google-drive":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#ffffff" stroke="rgba(13,14,16,0.10)" />
          <Polygon points="14.5,9.5 21.5,9.5 28.5,21.5 21.5,21.5" fill="#fbbc04" />
          <Polygon points="14.5,9.5 7.5,21.5 11,27.5 18,15.5" fill="#0f9d58" />
          <Polygon points="11,27.5 25,27.5 28.5,21.5 14.5,21.5" fill="#4285f4" />
        </Svg>
      );
    case "gmail":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#ffffff" stroke="rgba(13,14,16,0.10)" />
          <Path d="M8.5 12.2v12.8c0 1.1.9 2 2 2h2.2V17.4L8.5 12.2Z" fill="#4285f4" />
          <Path d="M27.5 12.2v12.8c0 1.1-.9 2-2 2h-2.2V17.4l4.2-5.2Z" fill="#34a853" />
          <Path d="M23.3 17.4L27.5 12.2a2 2 0 0 0-3.2-1.6L18 15.4l-6.3-4.8a2 2 0 0 0-3.2 1.6l4.2 5.2 5.3 4 5.3-4Z" fill="#ea4335" />
          <Path d="M23.3 17.4l4.2-5.2a2 2 0 0 0-3.2-1.6l-1 .8v6Z" fill="#fbbc04" />
        </Svg>
      );
    case "figma":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#1e1e1e" />
          <Path d="M14.5 15a3.5 3.5 0 0 1 0-7H18v7h-3.5Z" fill="#f24e1e" />
          <Path d="M18 8h3.5a3.5 3.5 0 0 1 0 7H18V8Z" fill="#ff7262" />
          <Path d="M14.5 22a3.5 3.5 0 0 1 0-7H18v7h-3.5Z" fill="#a259ff" />
          <Circle cx="21.5" cy="18.5" r="3.5" fill="#1abcfe" />
          <Path d="M14.5 29a3.5 3.5 0 0 1 0-7H18v3.5a3.5 3.5 0 0 1-3.5 3.5Z" fill="#0acf83" />
        </Svg>
      );
    case "discord":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#5865f2" />
          <Path
            d="M25.2 11.4a16.8 16.8 0 0 0-4.2-1.3l-.5 1.1a15.3 15.3 0 0 0-5 0l-.5-1.1a16.8 16.8 0 0 0-4.2 1.3C8.2 15.2 7.5 19 7.8 22.7a16.9 16.9 0 0 0 5.1 2.6l1.1-1.8a11 11 0 0 1-1.7-.8l.4-.3a12 12 0 0 0 10.6 0l.4.3a11 11 0 0 1-1.7.8l1.1 1.8a16.9 16.9 0 0 0 5.1-2.6c.4-4.3-.7-8.1-3-11.3ZM14.6 20.4c-1 0-1.8-.9-1.8-2s.8-2 1.8-2 1.8.9 1.8 2-.8 2-1.8 2Zm6.8 0c-1 0-1.8-.9-1.8-2s.8-2 1.8-2 1.8.9 1.8 2-.8 2-1.8 2Z"
            fill="#ffffff"
          />
        </Svg>
      );
    case "postgres":
      return (
        <Svg width={size} height={size} viewBox="0 0 36 36">
          <Rect width="36" height="36" rx="9" fill="#336791" />
          <Path
            d="M24.6 14.3c0-3.3-2.6-5.3-6.6-5.3-4.1 0-6.6 2-6.6 5.4 0 2.5 1.1 4.6 2.8 5.8-.1 1.8.2 3.7 1.3 4.8.7.7 1.8 1 2.9 1 .6 0 1.2-.2 1.7-.5.5 1.3 1.5 2 2.7 2 1.4 0 2.4-.9 2.4-2.3 0-.8-.5-1.5-1.2-1.7.1-.7.2-1.5.2-2.3 1.7-1.2 2.9-3.6 2.9-6.9h-2.5Z"
            fill="none"
            stroke="#ffffff"
            strokeWidth="1.9"
            strokeLinejoin="round"
          />
          <Circle cx="15.3" cy="14.2" r="1.2" fill="#ffffff" />
          <Circle cx="20.7" cy="14.2" r="1.2" fill="#ffffff" />
          <Path d="M18 16.5v6.2c0 1.2.8 2.1 2 2.1" stroke="#ffffff" strokeWidth="1.9" strokeLinecap="round" fill="none" />
        </Svg>
      );
    case "eigna": {
      const markHeight = Math.max(10, Math.round(size * 0.68));
      const markWidth = (markHeight * 433.01) / 651.8;
      return (
        <View
          style={{
            width: size,
            height: size,
            borderRadius: Math.round(size * 0.25),
            backgroundColor: "#0d0e10",
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <Svg
            width={markWidth}
            height={markHeight}
            viewBox={EIGNA_MARK_VIEWBOX}
          >
            {EIGNA_MARK_BASE_CROSSINGS.map((d, idx) => (
              <Path key={`eigna-mark-${idx}`} d={d} fill="#ffffff" />
            ))}
          </Svg>
        </View>
      );
    }
  }
}

const styles = StyleSheet.create({
  tile: {
    alignItems: "center",
    justifyContent: "center",
    borderWidth: 1,
    flexShrink: 0,
  },
  svgWrap: {
    overflow: "hidden",
    flexShrink: 0,
  },
  monogram: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
});
