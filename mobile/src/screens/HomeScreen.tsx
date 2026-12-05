import React, { useState } from "react";
import { Pressable, ScrollView, StyleSheet, Text, View } from "react-native";
import { Avatar } from "../components/Avatar";
import { Composer } from "../components/Composer";
import { ModelPickerSheet } from "../components/ModelPickerSheet";
import {
  AppState,
  CoWorkerModelChoice,
  effectiveModelLabelForCoworker,
} from "../lib/appState";
import type { ReasoningEffort } from "../lib/gatewayApi";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface HomeScreenProps {
  state: AppState;
  onOpenPrivacySettings: () => void;
  onSubmitPrompt: (text: string) => void;
  onOpenCoworker: (coworkerId: string) => void;
  onOpenForge: () => void;
  onSelectModelChoice: (coworkerId: string, choice: CoWorkerModelChoice) => void;
  onSelectReasoningEffort: (coworkerId: string, effort: ReasoningEffort) => void;
  onOpenHarnesses: () => void;
}

export const HomeScreen: React.FC<HomeScreenProps> = ({
  state,
  onOpenPrivacySettings,
  onSubmitPrompt,
  onOpenCoworker,
  onOpenForge,
  onSelectModelChoice,
  onSelectReasoningEffort,
  onOpenHarnesses,
}) => {
  const { theme } = useTheme();
  const [draft, setDraft] = useState("");
  const [pickerOpen, setPickerOpen] = useState(false);

  const modelLabel = effectiveModelLabelForCoworker(
    state,
    state.selectedCoworkerId
  );

  const handleSubmit = () => {
    const clean = draft.trim();
    if (!clean) return;
    setDraft("");
    onSubmitPrompt(clean);
  };

  return (
    <ScrollView
      style={[styles.screen, { backgroundColor: theme.canvas }]}
      contentContainerStyle={styles.content}
      keyboardShouldPersistTaps="handled"
      showsVerticalScrollIndicator={false}
    >
      {/* Clear Privacy / Hybrid status pill (opens Settings -> General) + Headline */}
      <View style={styles.hero}>
        <Pressable
          accessibilityRole="button"
          onPress={onOpenPrivacySettings}
          style={[
            styles.modePill,
            {
              backgroundColor: state.eignaOnlyMode ? theme.okBg : theme.surface,
              borderColor: state.eignaOnlyMode ? theme.okInk : theme.lineStrong,
            },
          ]}
        >
          <Text
            style={[
              styles.modePillText,
              { color: state.eignaOnlyMode ? theme.okInk : theme.soft },
            ]}
          >
            {state.eignaOnlyMode
              ? "Private · Eigna models only"
              : "Hybrid · Sensitive data masked"}
          </Text>
        </Pressable>

        <Text style={[styles.heading, { color: theme.ink }]}>
          What are we working on?
        </Text>
      </View>

      {/* Main minimalist Composer */}
      <Composer
        value={draft}
        onChangeText={setDraft}
        onSubmit={handleSubmit}
        placeholder="Message..."
        modelLabel={modelLabel}
        onOpenModelPicker={() => setPickerOpen(true)}
      />

      {/* Bots section header */}
      <View style={styles.sectionHeader}>
        <Text style={[styles.sectionTitle, { color: theme.soft }]}>
          Bots
        </Text>
        <Pressable
          onPress={onOpenForge}
          style={[
            styles.newCwPill,
            { backgroundColor: theme.surface, borderColor: theme.lineStrong },
          ]}
        >
          <Text style={[styles.newCwPillText, { color: theme.ink }]}>
            + New Bot
          </Text>
        </Pressable>
      </View>

      {/* Bot cards with Roman's 3D graphite avatars & <=6-word descriptions */}
      <View style={styles.cardsGrid}>
        {state.coworkers.slice(0, 4).map((cw) => (
          <Pressable
            key={cw.id}
            onPress={() => onOpenCoworker(cw.id)}
            style={[
              styles.cwCard,
              {
                backgroundColor: theme.surface,
                borderColor: theme.line,
              },
            ]}
          >
            <Avatar outfitId={cw.outfitId} size={46} />
            <View style={styles.cwBody}>
              <Text
                numberOfLines={1}
                style={[styles.cwName, { color: theme.ink }]}
              >
                {cw.name}
              </Text>
              <Text
                numberOfLines={2}
                style={[styles.cwSummary, { color: theme.soft }]}
              >
                {cw.summary}
              </Text>
            </View>
          </Pressable>
        ))}
      </View>

      <ModelPickerSheet
        visible={pickerOpen}
        state={state}
        coworkerId={state.selectedCoworkerId}
        onClose={() => setPickerOpen(false)}
        onSelectChoice={(choice) =>
          onSelectModelChoice(state.selectedCoworkerId, choice)
        }
        onSelectReasoningEffort={(effort) =>
          onSelectReasoningEffort(state.selectedCoworkerId, effort)
        }
        onOpenHarnesses={onOpenHarnesses}
      />
    </ScrollView>
  );
};

const styles = StyleSheet.create({
  screen: {
    flex: 1,
  },
  content: {
    paddingHorizontal: 18,
    paddingTop: 26,
    paddingBottom: 32,
    gap: 18,
    maxWidth: 640,
    width: "100%",
    alignSelf: "center",
  },
  hero: {
    alignItems: "center",
    gap: 12,
    marginBottom: 2,
  },
  modePill: {
    paddingHorizontal: 14,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  modePillText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  heading: {
    fontFamily: FONTS.bold,
    fontSize: 25,
    lineHeight: 31,
    textAlign: "center",
    letterSpacing: -0.3,
  },
  sectionHeader: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    marginTop: 8,
  },
  sectionTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13.5,
  },
  newCwPill: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  newCwPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  cardsGrid: {
    gap: 10,
  },
  cwCard: {
    flexDirection: "row",
    alignItems: "center",
    gap: 13,
    paddingHorizontal: 14,
    paddingVertical: 14,
    borderRadius: RADII.lg,
    borderWidth: 1,
  },
  cwBody: {
    flex: 1,
    minWidth: 0,
    gap: 3,
  },
  cwName: {
    fontFamily: FONTS.semibold,
    fontSize: 14.5,
  },
  cwSummary: {
    fontFamily: FONTS.regular,
    fontSize: 13,
    lineHeight: 18,
  },
});
