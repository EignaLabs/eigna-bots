import React, { useState } from "react";
import {
  ActivityIndicator,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import Svg, { Path } from "react-native-svg";
import { AVATAR_CATALOG, AvatarId, avatarMetaFor } from "../data/avatars";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";
import { Avatar } from "./Avatar";

interface LookCarouselProps {
  selectedOutfit: AvatarId;
  customAvatarB64: string | null;
  onSelectOutfit: (id: AvatarId) => void;
  onChangeCustomAvatar: (b64: string | null) => void;
  onGenerateAvatar?: (prompt: string) => Promise<string>;
}

/**
 * Horizontal scrollable Look carousel featuring "Prompt yours" custom AI avatar generation
 * (`POST /v1/bots/avatar`) + all 10 built-in looks (Figure..Twin).
 */
export const LookCarousel: React.FC<LookCarouselProps> = ({
  selectedOutfit,
  customAvatarB64,
  onSelectOutfit,
  onChangeCustomAvatar,
  onGenerateAvatar,
}) => {
  const { theme } = useTheme();
  const [promptMode, setPromptMode] = useState(Boolean(customAvatarB64));
  const [avatarPrompt, setAvatarPrompt] = useState("");
  const [generating, setGenerating] = useState(false);
  const [genError, setGenError] = useState<string | null>(null);

  const activeLook = avatarMetaFor(selectedOutfit);
  const isCustomActive = promptMode || Boolean(customAvatarB64);

  const handleGenerate = async () => {
    const clean = avatarPrompt.trim();
    if (!clean || !onGenerateAvatar || generating) return;
    setGenerating(true);
    setGenError(null);
    try {
      const b64 = await onGenerateAvatar(clean);
      onChangeCustomAvatar(b64);
      setPromptMode(true);
    } catch (err) {
      setGenError(
        err instanceof Error ? err.message : "Could not generate avatar."
      );
    } finally {
      setGenerating(false);
    }
  };

  return (
    <View style={styles.root}>
      <View style={styles.previewRow}>
        <Avatar
          outfitId={selectedOutfit}
          customAvatarB64={customAvatarB64}
          size={64}
          rounded="card"
        />
        <View style={styles.previewCopy}>
          <Text style={[styles.sectionLabel, { color: theme.ink }]}>Look</Text>
          <Text style={[styles.previewTitle, { color: theme.soft }]}>
            {customAvatarB64 ? "Custom avatar" : activeLook.name}
          </Text>
          <Text style={[styles.previewHint, { color: theme.muted }]}>
            Swipe across built-in looks or prompt a custom square portrait.
          </Text>
        </View>
      </View>

      <ScrollView
        horizontal
        showsHorizontalScrollIndicator={false}
        contentContainerStyle={styles.carouselContent}
      >
        <Pressable
          accessibilityRole="button"
          onPress={() => {
            setPromptMode(true);
            setGenError(null);
          }}
          style={[
            styles.lookCard,
            {
              backgroundColor: isCustomActive ? theme.accent : theme.surface2,
              borderColor: isCustomActive ? theme.accent : theme.lineStrong,
            },
          ]}
        >
          <View
            style={[
              styles.sparkleBadge,
              {
                backgroundColor: isCustomActive
                  ? theme.accentInk
                  : theme.surface3,
              },
            ]}
          >
            <Svg width={18} height={18} viewBox="0 0 24 24" fill="none">
              <Path
                d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z"
                stroke={isCustomActive ? theme.accent : theme.ink}
                strokeWidth={1.8}
                strokeLinejoin="round"
              />
            </Svg>
          </View>
          <Text
            numberOfLines={1}
            style={[
              styles.lookCardLabel,
              { color: isCustomActive ? theme.accentInk : theme.ink },
            ]}
          >
            Prompt yours
          </Text>
        </Pressable>

        {AVATAR_CATALOG.map((item) => {
          const active = !isCustomActive && item.id === selectedOutfit;
          return (
            <Pressable
              key={item.id}
              accessibilityRole="button"
              onPress={() => {
                setPromptMode(false);
                setGenError(null);
                onChangeCustomAvatar(null);
                onSelectOutfit(item.id);
              }}
              style={[
                styles.lookCard,
                {
                  backgroundColor: active ? theme.accent : theme.surface2,
                  borderColor: active ? theme.accent : theme.line,
                },
              ]}
            >
              <Avatar outfitId={item.id} size={38} rounded="card" />
              <Text
                numberOfLines={1}
                style={[
                  styles.lookCardLabel,
                  { color: active ? theme.accentInk : theme.ink },
                ]}
              >
                {item.name}
              </Text>
            </Pressable>
          );
        })}
      </ScrollView>

      {promptMode ? (
        <View
          style={[
            styles.promptPanel,
            { backgroundColor: theme.surface2, borderColor: theme.lineStrong },
          ]}
        >
          <View style={styles.promptInputRow}>
            <TextInput
              value={avatarPrompt}
              onChangeText={(txt) => {
                setAvatarPrompt(txt);
                setGenError(null);
              }}
              placeholder="e.g. Minimal obsidian robotic owl portrait"
              placeholderTextColor={theme.muted}
              editable={!generating}
              returnKeyType="done"
              onSubmitEditing={() => {
                void handleGenerate();
              }}
              style={[
                styles.promptInput,
                {
                  backgroundColor: theme.canvas,
                  borderColor: theme.line,
                  color: theme.ink,
                },
              ]}
            />
            <Pressable
              accessibilityRole="button"
              disabled={generating || !avatarPrompt.trim() || !onGenerateAvatar}
              onPress={() => {
                void handleGenerate();
              }}
              style={[
                styles.generateBtn,
                {
                  backgroundColor: theme.accent,
                  opacity:
                    generating || !avatarPrompt.trim() || !onGenerateAvatar
                      ? 0.55
                      : 1,
                },
              ]}
            >
              {generating ? (
                <View style={styles.loadingRow}>
                  <ActivityIndicator size="small" color={theme.accentInk} />
                  <Text
                    style={[styles.generateBtnText, { color: theme.accentInk }]}
                  >
                    Generating...
                  </Text>
                </View>
              ) : (
                <Text
                  style={[styles.generateBtnText, { color: theme.accentInk }]}
                >
                  Generate
                </Text>
              )}
            </Pressable>
          </View>
          {customAvatarB64 ? (
            <View style={styles.customSavedRow}>
              <Text style={[styles.customSavedText, { color: theme.okInk }]}>
                Custom portrait ready
              </Text>
              <Pressable
                accessibilityRole="button"
                onPress={() => {
                  onChangeCustomAvatar(null);
                  setPromptMode(false);
                }}
              >
                <Text style={[styles.clearText, { color: theme.muted }]}>
                  Use built-in look
                </Text>
              </Pressable>
            </View>
          ) : null}
          {genError ? (
            <Text style={[styles.errorText, { color: theme.dangerInk }]}>
              {genError}
            </Text>
          ) : null}
        </View>
      ) : null}
    </View>
  );
};

const styles = StyleSheet.create({
  root: {
    gap: 10,
  },
  previewRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 12,
  },
  previewCopy: {
    flex: 1,
    minWidth: 0,
    gap: 2,
  },
  sectionLabel: {
    fontFamily: FONTS.semibold,
    fontSize: 13.5,
  },
  previewTitle: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  previewHint: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
    lineHeight: 16,
  },
  carouselContent: {
    flexDirection: "row",
    gap: 8,
    paddingVertical: 2,
  },
  lookCard: {
    width: 82,
    paddingVertical: 8,
    paddingHorizontal: 6,
    borderRadius: RADII.md,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
    gap: 6,
  },
  sparkleBadge: {
    width: 38,
    height: 38,
    borderRadius: 10,
    alignItems: "center",
    justifyContent: "center",
  },
  lookCardLabel: {
    fontFamily: FONTS.medium,
    fontSize: 11,
    textAlign: "center",
  },
  promptPanel: {
    borderRadius: RADII.md,
    borderWidth: 1,
    padding: 10,
    gap: 8,
  },
  promptInputRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  promptInput: {
    flex: 1,
    minWidth: 0,
    height: 38,
    borderRadius: 9,
    borderWidth: 1,
    paddingHorizontal: 10,
    fontFamily: FONTS.regular,
    fontSize: 13,
  },
  generateBtn: {
    height: 38,
    paddingHorizontal: 14,
    borderRadius: 999,
    alignItems: "center",
    justifyContent: "center",
  },
  loadingRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
  },
  generateBtnText: {
    fontFamily: FONTS.semibold,
    fontSize: 12.5,
  },
  customSavedRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
  },
  customSavedText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  clearText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  errorText: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
});
