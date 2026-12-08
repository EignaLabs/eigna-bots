import React from "react";
import { Linking, Pressable, StyleSheet, Text, View } from "react-native";
import { Avatar } from "../components/Avatar";
import { AppState } from "../lib/appState";
import {
  ACCESS_DENIED_TITLE,
  EIGNA_SESSION_EXPIRED_MSG,
  EIGNA_WAITLIST_URL,
  sanitizeAccessDeniedCopy,
} from "../lib/gatewayApi";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface OnboardingScreenProps {
  state: AppState;
  onStartSignIn: () => void;
  onCancelSignIn: () => void;
  onReopenAuthUrl: (url: string) => void;
  onToggleTheme: () => void;
}

/**
 * Minimal first screen (Login screen) with strict Workspace Admin Approval Gate.
 * Zero unapproved offline bypass.
 */
export const OnboardingScreen: React.FC<OnboardingScreenProps> = ({
  state,
  onStartSignIn,
  onCancelSignIn,
  onReopenAuthUrl,
  onToggleTheme,
}) => {
  const { theme } = useTheme();
  const signIn = state.signInState;

  const openWaitlist = () => {
    Linking.openURL(EIGNA_WAITLIST_URL).catch(() => {});
  };

  return (
    <View style={[styles.screen, { backgroundColor: theme.canvas }]}>
      <View style={styles.topRow}>
        <Pressable
          accessibilityRole="button"
          onPress={onToggleTheme}
          style={[
            styles.themePill,
            { backgroundColor: theme.surface, borderColor: theme.line },
          ]}
        >
          <Text style={[styles.themePillText, { color: theme.soft }]}>
            {state.themeMode === "light" ? "Light" : "Dark"}
          </Text>
        </Pressable>
      </View>

      <View style={styles.centerStack}>
        {/* Brand emblem + Eigna Bots */}
        <View style={styles.brandRow}>
          <Avatar outfitId="b01" size={50} ringColor={theme.lineStrong} />
          <Text style={[styles.brandTitle, { color: theme.ink }]}>
            Eigna Bots
          </Text>
        </View>

        {/* Calm login subtitle */}
        <Text style={[styles.subtitle, { color: theme.soft }]}>
          AI of your own, Bots of your own
        </Text>

        {/* Primary action / inline browser waiting / HQ approval gate */}
        <View style={styles.actionArea}>
          {signIn.kind === "waiting" ? (
            <View
              style={[
                styles.statusCard,
                { backgroundColor: theme.surface, borderColor: theme.lineStrong },
              ]}
            >
              <Text style={[styles.statusTitle, { color: theme.ink }]}>
                Waiting for browser sign-in...
              </Text>
              <Text style={[styles.statusDesc, { color: theme.soft }]}>
                {signIn.detail}
              </Text>
              <View style={styles.actionRow}>
                <Pressable
                  accessibilityRole="button"
                  onPress={() => onReopenAuthUrl(signIn.authorizationUrl)}
                  style={[styles.smallPrimaryPill, { backgroundColor: theme.accent }]}
                >
                  <Text
                    style={[styles.smallPrimaryText, { color: theme.accentInk }]}
                  >
                    Open browser again
                  </Text>
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  onPress={onCancelSignIn}
                  style={[
                    styles.smallSecondaryPill,
                    { backgroundColor: theme.sunk, borderColor: theme.lineStrong },
                  ]}
                >
                  <Text style={[styles.smallSecondaryText, { color: theme.ink }]}>
                    Cancel
                  </Text>
                </Pressable>
              </View>
            </View>
          ) : signIn.kind === "not_approved" ? (
            <View
              style={[
                styles.statusCard,
                { backgroundColor: theme.warnBg, borderColor: theme.warnInk },
              ]}
            >
              <Text style={[styles.statusTitle, { color: theme.warnInk }]}>
                {ACCESS_DENIED_TITLE}
              </Text>
              <Text style={[styles.statusDesc, { color: theme.warnInk }]}>
                {sanitizeAccessDeniedCopy(signIn.message)}
              </Text>
              <View style={styles.actionRow}>
                <Pressable
                  accessibilityRole="button"
                  onPress={openWaitlist}
                  style={[styles.smallPrimaryPill, { backgroundColor: theme.accent }]}
                >
                  <Text
                    style={[styles.smallPrimaryText, { color: theme.accentInk }]}
                  >
                    Join waitlist
                  </Text>
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  onPress={onStartSignIn}
                  style={[
                    styles.smallSecondaryPill,
                    {
                      backgroundColor: theme.surface,
                      borderColor: theme.lineStrong,
                    },
                  ]}
                >
                  <Text style={[styles.smallSecondaryText, { color: theme.ink }]}>
                    Sign in with another account
                  </Text>
                </Pressable>
              </View>
            </View>
          ) : (
            <View style={styles.signInWrap}>
              {state.sessionExpired && signIn.kind !== "error" ? (
                <View
                  style={[
                    styles.statusCard,
                    { backgroundColor: theme.warnBg, borderColor: theme.warnInk },
                  ]}
                >
                  <Text style={[styles.statusDesc, { color: theme.warnInk }]}>
                    {EIGNA_SESSION_EXPIRED_MSG}
                  </Text>
                </View>
              ) : null}
              {signIn.kind === "error" ? (
                <View
                  style={[styles.errorBox, { backgroundColor: theme.dangerBg }]}
                >
                  <Text style={[styles.errorText, { color: theme.dangerInk }]}>
                    {signIn.message}
                  </Text>
                </View>
              ) : null}
              <Pressable
                accessibilityRole="button"
                onPress={signIn.kind === "starting" ? undefined : onStartSignIn}
                style={[styles.primaryPill, { backgroundColor: theme.accent }]}
              >
                <Text
                  style={[styles.primaryPillText, { color: theme.accentInk }]}
                >
                  {signIn.kind === "starting"
                    ? "Opening browser..."
                    : "Sign in with Eigna"}
                </Text>
              </Pressable>
            </View>
          )}
        </View>
      </View>
    </View>
  );
};

const styles = StyleSheet.create({
  screen: {
    flex: 1,
    paddingHorizontal: 24,
    paddingVertical: 16,
  },
  topRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "flex-end",
  },
  themePill: {
    paddingHorizontal: 12,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
  },
  themePillText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  centerStack: {
    flex: 1,
    alignItems: "center",
    justifyContent: "center",
    paddingBottom: 32,
    gap: 18,
  },
  brandRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
    gap: 14,
  },
  brandTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 34,
    lineHeight: 40,
    letterSpacing: -0.5,
  },
  subtitle: {
    fontFamily: FONTS.regular,
    fontSize: 15.5,
    lineHeight: 23,
    textAlign: "center",
    maxWidth: 310,
  },
  actionArea: {
    paddingTop: 12,
    width: "100%",
    maxWidth: 340,
    alignItems: "center",
  },
  signInWrap: {
    width: "100%",
    alignItems: "center",
    gap: 12,
  },
  primaryPill: {
    paddingHorizontal: 24,
    paddingVertical: 12,
    borderRadius: 999,
    alignItems: "center",
    justifyContent: "center",
  },
  primaryPillText: {
    fontFamily: FONTS.medium,
    fontSize: 14.5,
  },
  statusCard: {
    width: "100%",
    padding: 16,
    borderRadius: RADII.lg,
    borderWidth: 1,
    alignItems: "center",
    gap: 8,
  },
  statusTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13.5,
    textAlign: "center",
  },
  statusDesc: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
    textAlign: "center",
  },
  actionRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    justifyContent: "center",
    gap: 8,
    paddingTop: 4,
  },
  smallPrimaryPill: {
    paddingHorizontal: 16,
    paddingVertical: 8,
    borderRadius: 999,
  },
  smallPrimaryText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  smallSecondaryPill: {
    paddingHorizontal: 16,
    paddingVertical: 8,
    borderRadius: 999,
    borderWidth: 1,
  },
  smallSecondaryText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  errorBox: {
    width: "100%",
    paddingHorizontal: 14,
    paddingVertical: 9,
    borderRadius: RADII.md,
  },
  errorText: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 17,
    textAlign: "center",
  },
});
