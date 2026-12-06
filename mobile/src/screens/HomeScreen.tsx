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
import { resolveActiveModelId, resolveEffortEngineKind } from "../lib/effortBar";
import {
  DEFAULT_EIGNA_MODEL_ID,
  ReasoningEffort,
  SpeedTier,
} from "../lib/gatewayApi";
import {
  AUDIO_TRANSCRIPTION_NOTICE,
  capabilitiesForModel,
  effectiveMediaMode,
  isVideoEditMode,
  LIVE_DUPLEX_SELECTED_NOTICE,
  MediaGenMode,
  validateLiveDuplex,
  validateVideoEditSubmission,
  VideoDurationSeconds,
} from "../modelCapabilities";
import { FONTS } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface HomeScreenProps {
  state: AppState;
  onSubmitPrompt: (text: string) => void;
  onOpenCoworker: (coworkerId: string) => void;
  onSelectModelChoice: (coworkerId: string, choice: CoWorkerModelChoice) => void;
  onSelectReasoningEffort: (coworkerId: string, effort: ReasoningEffort) => void;
  onSelectSpeedTier?: (coworkerId: string, tier: SpeedTier) => void;
  onOpenHarnesses: () => void;
}

export const HomeScreen: React.FC<HomeScreenProps> = ({
  state,
  onSubmitPrompt,
  onOpenCoworker,
  onSelectModelChoice,
  onSelectReasoningEffort,
  onSelectSpeedTier,
  onOpenHarnesses,
}) => {
  const { theme } = useTheme();
  const [draft, setDraft] = useState("");
  const [pickerOpen, setPickerOpen] = useState(false);
  const [mediaMode, setMediaMode] = useState<MediaGenMode>("video");
  const [videoSize, setVideoSize] = useState("480x832");
  const [videoSeconds, setVideoSeconds] = useState<VideoDurationSeconds>(3);
  const [refVideoName, setRefVideoName] = useState<string | null>(null);
  const [refVideoB64, setRefVideoB64] = useState<string | null>(null);
  const [performerConsentConfirmed, setPerformerConsentConfirmed] = useState(false);
  const [keepSourceAudio, setKeepSourceAudio] = useState(true);
  const [liveDuplexActive, setLiveDuplexActive] = useState(false);
  const [voiceDictationActive, setVoiceDictationActive] = useState(false);
  const [composerNotice, setComposerNotice] = useState<string | null>(null);

  const modelLabel = effectiveModelLabelForCoworker(
    state,
    state.selectedCoworkerId
  );
  const activeCw = state.coworkers.find((c) => c.id === state.selectedCoworkerId);
  const activeChoice: CoWorkerModelChoice = activeCw?.modelChoice ?? {
    kind: "eigna",
    modelId: state.selectedModelId || DEFAULT_EIGNA_MODEL_ID,
  };
  const activeEngineKind = resolveEffortEngineKind(activeChoice, state.harnesses);
  const activeModelId = resolveActiveModelId(activeChoice, state.harnesses);
  const matchedEignaModel =
    activeEngineKind === "eigna"
      ? state.models.find((m) => m.id === activeModelId)
      : undefined;
  const activeCapabilities =
    matchedEignaModel?.capabilities ??
    capabilitiesForModel(activeEngineKind, activeModelId, {
      eignaBusiness: matchedEignaModel?.business ?? matchedEignaModel?.kind ?? null,
    });
  const customBots = state.coworkers.filter((cw) => !cw.isOrchestrator);

  const activeMediaMode = effectiveMediaMode(activeCapabilities, mediaMode);

  const handleSubmit = () => {
    const clean = draft.trim();
    if (activeMediaMode && isVideoEditMode(activeMediaMode)) {
      const check = validateVideoEditSubmission({
        mode: activeMediaMode,
        referenceVideoB64: refVideoB64,
        consentConfirmed: performerConsentConfirmed,
      });
      if (!check.ok) {
        setComposerNotice(check.error);
        return;
      }
      setComposerNotice(null);
      setDraft("");
      setRefVideoName(null);
      setRefVideoB64(null);
      setPerformerConsentConfirmed(false);
      onSubmitPrompt(clean || `${activeMediaMode === "motion" ? "Motion transfer" : "Character swap"} · [Ref video: ${refVideoName ?? "clip.mp4"}]`);
      return;
    }
    if (!clean) return;
    setComposerNotice(null);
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
      {/* Crisp centered headline */}
      <View style={styles.hero}>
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
        capabilities={activeCapabilities}
        mediaMode={mediaMode}
        onChangeMediaMode={(nextMode) => {
          setMediaMode(nextMode);
          setComposerNotice(null);
        }}
        videoSize={videoSize}
        onChangeVideoSize={setVideoSize}
        videoSeconds={videoSeconds}
        onChangeVideoSeconds={setVideoSeconds}
        refVideoName={refVideoName}
        onClearRefVideo={() => {
          setRefVideoName(null);
          setRefVideoB64(null);
          setPerformerConsentConfirmed(false);
        }}
        performerConsentConfirmed={performerConsentConfirmed}
        onTogglePerformerConsent={() => {
          setPerformerConsentConfirmed((prev) => {
            const next = !prev;
            if (next) setComposerNotice(null);
            return next;
          });
        }}
        keepSourceAudio={keepSourceAudio}
        onToggleKeepSourceAudio={() => setKeepSourceAudio((prev) => !prev)}
        liveDuplexActive={activeCapabilities.audioDuplexLive && liveDuplexActive}
        onToggleLiveDuplex={() => {
          if (liveDuplexActive) {
            setLiveDuplexActive(false);
            setComposerNotice(null);
            return;
          }
          const check = validateLiveDuplex(activeCapabilities);
          if (!check.ok) {
            setLiveDuplexActive(false);
            setComposerNotice(check.error);
            return;
          }
          setLiveDuplexActive(true);
          setVoiceDictationActive(false);
          setComposerNotice(LIVE_DUPLEX_SELECTED_NOTICE);
        }}
        voiceDictationActive={voiceDictationActive}
        onToggleDictation={() => {
          const next = !voiceDictationActive;
          setVoiceDictationActive(next);
          setLiveDuplexActive(false);
          setComposerNotice(next ? AUDIO_TRANSCRIPTION_NOTICE : null);
        }}
        notice={
          composerNotice === LIVE_DUPLEX_SELECTED_NOTICE &&
          !activeCapabilities.audioDuplexLive
            ? null
            : composerNotice
        }
        onDismissNotice={() => setComposerNotice(null)}
      />

      {/* Quiet specialist Bot pills (hidden when only the default orchestrator exists) */}
      {customBots.length > 0 ? (
        <View style={styles.customBotsWrap}>
          {customBots.slice(0, 6).map((cw) => (
            <Pressable
              key={cw.id}
              onPress={() => onOpenCoworker(cw.id)}
              style={[
                styles.customBotPill,
                {
                  backgroundColor: theme.surface,
                  borderColor: theme.line,
                },
              ]}
            >
              <Avatar outfitId={cw.outfitId} size={22} />
              <Text
                numberOfLines={1}
                style={[styles.customBotPillText, { color: theme.ink }]}
              >
                {cw.name}
              </Text>
            </Pressable>
          ))}
        </View>
      ) : null}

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
        onSelectSpeedTier={
          onSelectSpeedTier
            ? (tier) => onSelectSpeedTier(state.selectedCoworkerId, tier)
            : undefined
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
    flexGrow: 1,
    justifyContent: "center",
    paddingHorizontal: 18,
    paddingTop: 26,
    paddingBottom: 40,
    gap: 18,
    maxWidth: 640,
    width: "100%",
    alignSelf: "center",
  },
  hero: {
    alignItems: "center",
    marginBottom: 2,
  },
  heading: {
    fontFamily: FONTS.bold,
    fontSize: 25,
    lineHeight: 31,
    textAlign: "center",
    letterSpacing: -0.3,
  },
  customBotsWrap: {
    flexDirection: "row",
    flexWrap: "wrap",
    justifyContent: "center",
    gap: 8,
    marginTop: 4,
  },
  customBotPill: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    paddingHorizontal: 12,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
  },
  customBotPillText: {
    fontFamily: FONTS.medium,
    fontSize: 13,
  },
});
