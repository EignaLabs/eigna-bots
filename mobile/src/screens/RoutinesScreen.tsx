import React, { useState } from "react";
import {
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import { AppState } from "../lib/appState";
import {
  readRoutineSentence,
  ROUTINE_PRESETS,
  RoutineDraft,
  RoutineReading,
} from "../lib/routines";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface RoutinesScreenProps {
  state: AppState;
  onCreateRoutine: (draft: RoutineDraft) => void;
  onDeleteRoutine: (routineId: string) => void;
}

export const RoutinesScreen: React.FC<RoutinesScreenProps> = ({
  state,
  onCreateRoutine,
  onDeleteRoutine,
}) => {
  const { theme } = useTheme();
  const [sentence, setSentence] = useState("");
  const [reading, setReading] = useState<RoutineReading | null>(null);

  const handleEvaluate = (input: string) => {
    setSentence(input);
    setReading(readRoutineSentence(input));
  };

  return (
    <ScrollView
      style={[styles.screen, { backgroundColor: theme.canvas }]}
      contentContainerStyle={styles.content}
      keyboardShouldPersistTaps="handled"
      showsVerticalScrollIndicator={false}
    >
      <View style={styles.headerBlock}>
        <Text style={[styles.title, { color: theme.ink }]}>Routines</Text>
        <Text style={[styles.subtitle, { color: theme.soft }]}>
          Write a schedule in plain English for your Bots.
        </Text>
      </View>

      <View
        style={[
          styles.card,
          { backgroundColor: theme.surface, borderColor: theme.line },
        ]}
      >
        <TextInput
          value={sentence}
          onChangeText={setSentence}
          placeholder="Every weekday at 9am summarize open PRs"
          placeholderTextColor={theme.muted}
          onSubmitEditing={() => handleEvaluate(sentence)}
          style={[
            styles.input,
            {
              backgroundColor: theme.sunk,
              borderColor: theme.lineStrong,
              color: theme.ink,
            },
          ]}
        />

        <View style={styles.presetRow}>
          {ROUTINE_PRESETS.map((preset) => {
            const active = sentence === preset.sentence;
            return (
              <Pressable
                key={preset.label}
                onPress={() => handleEvaluate(preset.sentence)}
                style={[
                  styles.presetChip,
                  {
                    backgroundColor: active ? theme.accent : theme.sunk,
                    borderColor: active ? theme.accent : theme.line,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.presetChipText,
                    { color: active ? theme.accentInk : theme.soft },
                  ]}
                >
                  {preset.label}
                </Text>
              </Pressable>
            );
          })}
        </View>

        <View style={styles.actionsRow}>
          <Pressable
            onPress={() => handleEvaluate(sentence)}
            style={[styles.primaryPill, { backgroundColor: theme.accent }]}
          >
            <Text style={[styles.primaryPillText, { color: theme.accentInk }]}>
              Check schedule
            </Text>
          </Pressable>
        </View>

        {reading?.kind === "ready" ? (
          <View
            style={[
              styles.resultCard,
              { backgroundColor: theme.okBg, borderColor: theme.okInk },
            ]}
          >
            <Text style={[styles.resultTag, { color: theme.okInk }]}>
              Ready · {reading.draft.cron} · {reading.draft.timezone}
            </Text>
            <Text style={[styles.resultCopy, { color: theme.okInk }]}>
              {reading.draft.instruction}
            </Text>
            <Pressable
              onPress={() => {
                onCreateRoutine(reading.draft);
                setSentence("");
                setReading(null);
              }}
              style={[styles.primaryPill, { backgroundColor: theme.accent }]}
            >
              <Text
                style={[styles.primaryPillText, { color: theme.accentInk }]}
              >
                Create routine
              </Text>
            </Pressable>
          </View>
        ) : reading?.kind === "needs_more" ? (
          <View
            style={[
              styles.resultCard,
              { backgroundColor: theme.warnBg, borderColor: theme.warnInk },
            ]}
          >
            <Text style={[styles.resultTag, { color: theme.warnInk }]}>
              Needs schedule
            </Text>
            <Text style={[styles.resultCopy, { color: theme.warnInk }]}>
              Add a {reading.missing}.
            </Text>
          </View>
        ) : reading?.kind === "refused" ? (
          <View
            style={[
              styles.resultCard,
              { backgroundColor: theme.dangerBg, borderColor: theme.dangerInk },
            ]}
          >
            <Text style={[styles.resultTag, { color: theme.dangerInk }]}>
              Too frequent
            </Text>
            <Text style={[styles.resultCopy, { color: theme.dangerInk }]}>
              {reading.detail} {reading.fix}
            </Text>
          </View>
        ) : null}
      </View>

      {state.routines.length === 0 ? (
        <View
          style={[
            styles.emptyCard,
            { backgroundColor: theme.sunk, borderColor: theme.line },
          ]}
        >
          <Text style={[styles.emptyText, { color: theme.soft }]}>
            No active routines yet.
          </Text>
        </View>
      ) : (
        <View style={styles.list}>
          {state.routines.map((rtn) => (
            <View
              key={rtn.id}
              style={[
                styles.routineCard,
                { backgroundColor: theme.surface, borderColor: theme.line },
              ]}
            >
              <View style={styles.routineInfo}>
                <Text style={[styles.routineTitle, { color: theme.ink }]}>
                  {rtn.title}
                </Text>
                <Text style={[styles.routineMeta, { color: theme.muted }]}>
                  {rtn.coworkerName} · {rtn.schedule}
                </Text>
              </View>
              <Pressable
                onPress={() => onDeleteRoutine(rtn.id)}
                style={[
                  styles.deletePill,
                  { backgroundColor: theme.dangerBg },
                ]}
              >
                <Text
                  style={[styles.deletePillText, { color: theme.dangerInk }]}
                >
                  Remove
                </Text>
              </Pressable>
            </View>
          ))}
        </View>
      )}
    </ScrollView>
  );
};

const styles = StyleSheet.create({
  screen: {
    flex: 1,
  },
  content: {
    paddingHorizontal: 18,
    paddingTop: 18,
    paddingBottom: 32,
    gap: 14,
    maxWidth: 640,
    width: "100%",
    alignSelf: "center",
  },
  headerBlock: {
    gap: 3,
  },
  title: {
    fontFamily: FONTS.bold,
    fontSize: 22,
  },
  subtitle: {
    fontFamily: FONTS.regular,
    fontSize: 13,
  },
  card: {
    borderRadius: RADII.lg,
    borderWidth: 1,
    padding: 15,
    gap: 12,
  },
  input: {
    height: 42,
    borderRadius: 10,
    borderWidth: 1,
    paddingHorizontal: 12,
    fontFamily: FONTS.regular,
    fontSize: 13.5,
  },
  presetRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 7,
  },
  presetChip: {
    paddingHorizontal: 11,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  presetChipText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  actionsRow: {
    flexDirection: "row",
    alignItems: "center",
  },
  primaryPill: {
    alignSelf: "flex-start",
    paddingHorizontal: 15,
    paddingVertical: 8,
    borderRadius: 999,
  },
  primaryPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  resultCard: {
    padding: 12,
    borderRadius: RADII.md,
    borderWidth: 1,
    gap: 6,
  },
  resultTag: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
  resultCopy: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
  },
  emptyCard: {
    padding: 16,
    borderRadius: RADII.lg,
    borderWidth: 1,
  },
  emptyText: {
    fontFamily: FONTS.regular,
    fontSize: 13,
  },
  list: {
    gap: 8,
  },
  routineCard: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    padding: 14,
    borderRadius: RADII.lg,
    borderWidth: 1,
  },
  routineInfo: {
    flex: 1,
    minWidth: 0,
    gap: 2,
  },
  routineTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 13.5,
  },
  routineMeta: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  deletePill: {
    paddingHorizontal: 11,
    paddingVertical: 6,
    borderRadius: 999,
  },
  deletePillText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
});
