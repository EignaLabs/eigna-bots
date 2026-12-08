import React from "react";
import {
  Image,
  Modal,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from "react-native";
import {
  FeatureSpotlight,
  RELEASE_CHANGELOG,
} from "../lib/whatsNew";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

const HERO_IMAGE = require("../../assets/whats-new-hero.png");

interface WhatsNewSpotlightModalProps {
  visible: boolean;
  spotlight: FeatureSpotlight | null;
  onDismiss: () => void;
  onOpenChangelog: () => void;
}

/**
 * Compact Minor/Major Feature Spotlight Modal (`#185`).
 * Shown once per Minor (`x.Y.0`) or Major (`X.0.0`) release when signed in,
 * NEVER behind the mandatory login gate, and NEVER on Patch hotfixes.
 */
export const WhatsNewSpotlightModal: React.FC<WhatsNewSpotlightModalProps> = ({
  visible,
  spotlight,
  onDismiss,
  onOpenChangelog,
}) => {
  const { theme } = useTheme();
  if (!spotlight) return null;

  return (
    <Modal
      visible={visible}
      transparent
      animationType="fade"
      onRequestClose={onDismiss}
    >
      <View style={[styles.backdrop, { backgroundColor: theme.backdrop }]}>
        <Pressable style={StyleSheet.absoluteFill} onPress={onDismiss} />
        <View
          style={[
            styles.spotlightCard,
            { backgroundColor: theme.surface, borderColor: theme.lineStrong },
          ]}
        >
          <View style={styles.heroWrap}>
            <Image
              source={HERO_IMAGE}
              style={styles.heroImg}
              resizeMode="cover"
            />
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Close what's new"
              onPress={onDismiss}
              style={styles.heroCloseBtn}
            >
              <Text style={styles.heroCloseText}>×</Text>
            </Pressable>
          </View>

          <ScrollView
            style={styles.spotlightScroll}
            contentContainerStyle={styles.spotlightBody}
            showsVerticalScrollIndicator={false}
          >
            <View style={[styles.eyebrowPill, { backgroundColor: theme.infoBg }]}>
              <Text style={[styles.eyebrowText, { color: theme.infoInk }]}>
                {spotlight.eyebrow}
              </Text>
            </View>
            <Text style={[styles.headline, { color: theme.ink }]}>
              {spotlight.headline}
            </Text>
            <Text style={[styles.summary, { color: theme.soft }]}>
              {spotlight.summary}
            </Text>

            <View style={styles.highlightList}>
              {spotlight.highlights.map((item) => (
                <View
                  key={item.id}
                  style={[
                    styles.highlightRow,
                    { backgroundColor: theme.surface2, borderColor: theme.line },
                  ]}
                >
                  <View
                    style={[
                      styles.highlightDot,
                      { backgroundColor: theme.accent },
                    ]}
                  />
                  <View style={styles.highlightCopy}>
                    <Text style={[styles.highlightTitle, { color: theme.ink }]}>
                      {item.title}
                    </Text>
                    <Text
                      style={[styles.highlightDetail, { color: theme.muted }]}
                    >
                      {item.detail}
                    </Text>
                  </View>
                </View>
              ))}
            </View>
          </ScrollView>

          <View style={[styles.footer, { borderTopColor: theme.line }]}>
            <Pressable
              accessibilityRole="button"
              onPress={onOpenChangelog}
              style={[
                styles.secondaryBtn,
                { backgroundColor: theme.sunk, borderColor: theme.lineStrong },
              ]}
            >
              <Text style={[styles.secondaryBtnText, { color: theme.ink }]}>
                View changelog
              </Text>
            </Pressable>
            <Pressable
              accessibilityRole="button"
              onPress={onDismiss}
              style={[styles.primaryBtn, { backgroundColor: theme.accent }]}
            >
              <Text style={[styles.primaryBtnText, { color: theme.accentInk }]}>
                {spotlight.primaryCtaLabel}
              </Text>
            </Pressable>
          </View>
        </View>
      </View>
    </Modal>
  );
};

interface ReleaseChangelogModalProps {
  visible: boolean;
  currentVersion: string;
  onClose: () => void;
}

/**
 * Full chronological Release Changelog modal listing all Minor, Major, and Patch entries.
 */
export const ReleaseChangelogModal: React.FC<ReleaseChangelogModalProps> = ({
  visible,
  currentVersion,
  onClose,
}) => {
  const { theme } = useTheme();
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
            styles.changelogCard,
            { backgroundColor: theme.surface, borderColor: theme.lineStrong },
          ]}
        >
          <View style={[styles.changelogHead, { borderBottomColor: theme.line }]}>
            <View style={styles.changelogHeadCopy}>
              <Text style={[styles.headline, { color: theme.ink }]}>
                Release Changelog
              </Text>
              <Text style={[styles.changelogSub, { color: theme.muted }]}>
                Current version v{currentVersion}
              </Text>
            </View>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Close changelog"
              onPress={onClose}
              style={styles.closeBtn}
            >
              <Text style={[styles.closeText, { color: theme.muted }]}>×</Text>
            </Pressable>
          </View>

          <ScrollView
            style={styles.changelogScroll}
            contentContainerStyle={styles.changelogList}
            showsVerticalScrollIndicator={false}
          >
            {RELEASE_CHANGELOG.map((entry) => {
              const isFeature = entry.kind === "feature";
              return (
                <View
                  key={entry.version}
                  style={[
                    styles.entryCard,
                    { backgroundColor: theme.canvas, borderColor: theme.line },
                  ]}
                >
                  <View style={styles.entryTopRow}>
                    <Text style={[styles.entryVersion, { color: theme.ink }]}>
                      v{entry.version}
                    </Text>
                    <View
                      style={[
                        styles.kindPill,
                        {
                          backgroundColor: isFeature
                            ? theme.infoBg
                            : theme.sunk,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.kindPillText,
                          { color: isFeature ? theme.infoInk : theme.soft },
                        ]}
                      >
                        {isFeature ? "Feature" : "Fix"}
                      </Text>
                    </View>
                    <Text style={[styles.entryDate, { color: theme.muted }]}>
                      {entry.date}
                    </Text>
                  </View>
                  <Text style={[styles.entryTitle, { color: theme.ink }]}>
                    {entry.title}
                  </Text>
                  <View style={styles.bulletList}>
                    {entry.bullets.map((bullet, idx) => (
                      <View
                        key={`${entry.version}-b-${idx}`}
                        style={styles.bulletRow}
                      >
                        <Text style={[styles.bulletDot, { color: theme.muted }]}>
                          •
                        </Text>
                        <Text
                          style={[styles.bulletText, { color: theme.soft }]}
                        >
                          {bullet}
                        </Text>
                      </View>
                    ))}
                  </View>
                </View>
              );
            })}
          </ScrollView>

          <View style={[styles.footer, { borderTopColor: theme.line }]}>
            <Pressable
              accessibilityRole="button"
              onPress={onClose}
              style={[styles.primaryBtn, { backgroundColor: theme.accent }]}
            >
              <Text style={[styles.primaryBtnText, { color: theme.accentInk }]}>
                Done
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
  spotlightCard: {
    width: "100%",
    maxWidth: 460,
    maxHeight: "88%",
    borderRadius: RADII.xl,
    borderWidth: 1,
    overflow: "hidden",
  },
  heroWrap: {
    position: "relative",
    width: "100%",
    aspectRatio: 16 / 9,
    backgroundColor: "#0b0c0e",
  },
  heroImg: {
    width: "100%",
    height: "100%",
  },
  heroCloseBtn: {
    position: "absolute",
    top: 10,
    right: 10,
    width: 30,
    height: 30,
    borderRadius: 15,
    backgroundColor: "rgba(13,14,16,0.72)",
    alignItems: "center",
    justifyContent: "center",
  },
  heroCloseText: {
    color: "#ffffff",
    fontSize: 20,
    lineHeight: 22,
  },
  spotlightScroll: {
    maxHeight: 360,
  },
  spotlightBody: {
    padding: 16,
    gap: 10,
  },
  eyebrowPill: {
    alignSelf: "flex-start",
    paddingHorizontal: 10,
    paddingVertical: 4,
    borderRadius: 999,
  },
  eyebrowText: {
    fontFamily: FONTS.semibold,
    fontSize: 11.5,
  },
  headline: {
    fontFamily: FONTS.bold,
    fontSize: 17,
    lineHeight: 22,
  },
  summary: {
    fontFamily: FONTS.regular,
    fontSize: 13,
    lineHeight: 19,
  },
  highlightList: {
    gap: 8,
    marginTop: 2,
  },
  highlightRow: {
    flexDirection: "row",
    alignItems: "flex-start",
    gap: 9,
    padding: 10,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  highlightDot: {
    width: 7,
    height: 7,
    borderRadius: 4,
    marginTop: 6,
  },
  highlightCopy: {
    flex: 1,
    gap: 2,
  },
  highlightTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 12.5,
  },
  highlightDetail: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 17,
  },
  footer: {
    flexDirection: "row",
    justifyContent: "flex-end",
    gap: 8,
    paddingHorizontal: 16,
    paddingVertical: 12,
    borderTopWidth: 1,
  },
  secondaryBtn: {
    paddingHorizontal: 14,
    paddingVertical: 9,
    borderRadius: 999,
    borderWidth: 1,
  },
  secondaryBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  primaryBtn: {
    paddingHorizontal: 18,
    paddingVertical: 9,
    borderRadius: 999,
  },
  primaryBtnText: {
    fontFamily: FONTS.semibold,
    fontSize: 12.5,
  },
  changelogCard: {
    width: "100%",
    maxWidth: 520,
    maxHeight: "88%",
    borderRadius: RADII.xl,
    borderWidth: 1,
    overflow: "hidden",
  },
  changelogHead: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 16,
    paddingVertical: 14,
    borderBottomWidth: 1,
  },
  changelogHeadCopy: {
    gap: 2,
  },
  changelogSub: {
    fontFamily: FONTS.regular,
    fontSize: 12,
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
  changelogScroll: {
    maxHeight: 500,
  },
  changelogList: {
    padding: 16,
    gap: 12,
  },
  entryCard: {
    borderRadius: RADII.md,
    borderWidth: 1,
    padding: 13,
    gap: 6,
  },
  entryTopRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  entryVersion: {
    fontFamily: FONTS.bold,
    fontSize: 14,
  },
  kindPill: {
    paddingHorizontal: 8,
    paddingVertical: 2.5,
    borderRadius: 999,
  },
  kindPillText: {
    fontFamily: FONTS.semibold,
    fontSize: 10.5,
  },
  entryDate: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
    marginLeft: "auto",
  },
  entryTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  bulletList: {
    gap: 4,
    marginTop: 2,
  },
  bulletRow: {
    flexDirection: "row",
    alignItems: "flex-start",
    gap: 6,
  },
  bulletDot: {
    fontFamily: FONTS.bold,
    fontSize: 12.5,
    lineHeight: 18,
  },
  bulletText: {
    flex: 1,
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
  },
});
