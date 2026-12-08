import React, { useEffect, useState } from "react";
import { Pressable, ScrollView, StyleSheet, Text, View } from "react-native";
import { Avatar } from "../components/Avatar";
import { Composer } from "../components/Composer";
import { ModelPickerSheet } from "../components/ModelPickerSheet";
import { SendMessageOptions } from "./ChatScreen";
import { stripBase64DataUriPrefix } from "../videoApi";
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
  onSubmitPrompt: (text: string, options?: SendMessageOptions) => void;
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
  const [refImageName, setRefImageName] = useState<string | null>(null);
  const [refImageUri, setRefImageUri] = useState<string | null>(null);
  const [refImageB64, setRefImageB64] = useState<string | null>(null);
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

  const stageReferenceImageDataUrl = (dataUrl: string, filename: string) => {
    const cleanB64 = stripBase64DataUriPrefix(dataUrl);
    if (!cleanB64) return;
    setRefImageName(filename || "pasted.png");
    setRefImageUri(dataUrl);
    setRefImageB64(cleanB64);
    setComposerNotice(null);
  };

  const clearReferenceImage = () => {
    setRefImageName(null);
    setRefImageUri(null);
    setRefImageB64(null);
  };

  useEffect(() => {
    if (typeof window === "undefined" || typeof FileReader === "undefined") {
      return;
    }
    const stageDroppedImageFile = (file: File) => {
      const reader = new FileReader();
      reader.onload = () => {
        if (typeof reader.result === "string") {
          stageReferenceImageDataUrl(
            reader.result,
            file.name || `dropped-${Date.now()}.png`
          );
        }
      };
      reader.readAsDataURL(file);
    };
    const onPaste = (event: Event) => {
      const clipEvent = event as ClipboardEvent;
      const items = clipEvent.clipboardData?.items;
      if (!items) return;
      for (let i = 0; i < items.length; i += 1) {
        const item = items[i];
        if (item.type.startsWith("image/")) {
          const file = item.getAsFile();
          if (!file) continue;
          stageDroppedImageFile(file);
          clipEvent.preventDefault();
          break;
        }
      }
    };
    const onDragOver = (event: Event) => {
      const dragEvent = event as DragEvent;
      if (dragEvent.dataTransfer?.types?.includes("Files")) {
        dragEvent.preventDefault();
      }
    };
    const onDrop = (event: Event) => {
      const dragEvent = event as DragEvent;
      const files = dragEvent.dataTransfer?.files;
      if (!files || files.length === 0) return;
      for (let i = 0; i < files.length; i += 1) {
        const file = files[i];
        if (file.type.startsWith("image/")) {
          stageDroppedImageFile(file);
          dragEvent.preventDefault();
          break;
        }
      }
    };
    window.addEventListener("paste", onPaste);
    window.addEventListener("dragover", onDragOver);
    window.addEventListener("drop", onDrop);
    return () => {
      window.removeEventListener("paste", onPaste);
      window.removeEventListener("dragover", onDragOver);
      window.removeEventListener("drop", onDrop);
    };
  }, []);

  const handlePickReferenceImage = () => {
    if (typeof document === "undefined" || typeof FileReader === "undefined") {
      setComposerNotice("Attach a photo from your device library to use as a reference image.");
      return;
    }
    const input = document.createElement("input");
    input.type = "file";
    input.accept = "image/*";
    input.onchange = () => {
      const file = input.files?.[0];
      if (!file) return;
      const reader = new FileReader();
      reader.onload = () => {
        if (typeof reader.result === "string") {
          stageReferenceImageDataUrl(reader.result, file.name);
        }
      };
      reader.readAsDataURL(file);
    };
    input.click();
  };

  const handleSubmit = () => {
    const clean = draft.trim();
    const sendOptions: SendMessageOptions = {
      mediaMode: activeMediaMode,
      videoSize,
      videoSeconds,
      referenceImageB64: refImageB64,
      referenceImageUri: refImageUri,
      referenceImageName: refImageName,
      referenceVideoB64: refVideoB64,
      consentConfirmed: performerConsentConfirmed,
      keepSourceAudio,
    };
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
      clearReferenceImage();
      setRefVideoName(null);
      setRefVideoB64(null);
      setPerformerConsentConfirmed(false);
      onSubmitPrompt(
        clean ||
          `${activeMediaMode === "motion" ? "Motion transfer" : "Character swap"} · [Ref video: ${refVideoName ?? "clip.mp4"}]`,
        sendOptions
      );
      return;
    }
    if (!clean && !refImageB64) return;
    setComposerNotice(null);
    setDraft("");
    clearReferenceImage();
    onSubmitPrompt(clean || "Reference image", sendOptions);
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
        onPickFile={handlePickReferenceImage}
        characterImageName={refImageName}
        characterImageUri={refImageUri}
        onPickCharacterImage={handlePickReferenceImage}
        onClearCharacterImage={clearReferenceImage}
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
              <Avatar
                outfitId={cw.outfitId}
                customAvatarB64={cw.customAvatarB64}
                size={22}
              />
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
