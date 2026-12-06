import React, { useEffect, useRef, useState } from "react";
import {
  AccessibilityActionEvent,
  Animated,
  Easing,
  GestureResponderEvent,
  LayoutChangeEvent,
  Modal,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from "react-native";
import Svg, { Path } from "react-native-svg";
import { HarnessBrandIcon } from "./HarnessBrandIcon";
import { PluginBrandIcon } from "./PluginBrandIcon";
import {
  AppState,
  CoWorkerModelChoice,
  effectiveBindingForConversation,
  reasoningEffortForCoworker,
  speedTierForCoworker,
} from "../lib/appState";
import {
  clampEffortFor,
  clampSpeedTierFor,
  commitEffortSelection,
  deduplicateAntigravityModels,
  EFFORT_DETENT_SIZE,
  EFFORT_THUMB_SIZE,
  effortAccentColor,
  effortAnimationProfile,
  effortDetentLeft,
  effortFromTrackX,
  effortIntensityFactor,
  effortNormalizedPosition,
  harnessEffortPalette,
  hexWithAlpha,
  isDarkObsidianPalette,
  isLightPrimaryPalette,
  normalizeAntigravityBaseModel,
  resolveActiveModelId,
  resolveEffortEngineKind,
  stepReasoningEffort,
  supportedEffortsFor,
  supportedSpeedTiersFor,
} from "../lib/effortBar";
import {
  DEFAULT_EIGNA_MODEL_ID,
  ReasoningEffort,
  reasoningEffortLabel,
  reasoningEffortShortLabel,
  SpeedTier,
  speedTierBoltCount,
  speedTierLabel,
} from "../lib/gatewayApi";
import { fallbackModelsForLocalHarness } from "../lib/providerCatalog";
import {
  capabilitiesForModel,
  capabilityTags,
  parseEignaModelCapabilities,
} from "../modelCapabilities";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

const ZapBolts: React.FC<{ count: number; size: number; color: string }> = ({
  count,
  size,
  color,
}) => (
  <View style={styles.zapRow}>
    {Array.from({ length: count }).map((_, idx) => (
      <Svg
        key={idx}
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        style={idx > 0 ? { marginLeft: -2 } : undefined}
      >
        <Path
          d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z"
          stroke={color}
          strokeWidth={1.75}
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </Svg>
    ))}
  </View>
);

interface ModelPickerSheetProps {
  visible: boolean;
  state: AppState;
  coworkerId: string;
  conversationId?: string;
  onClose: () => void;
  onSelectChoice: (choice: CoWorkerModelChoice) => void;
  onSelectReasoningEffort: (effort: ReasoningEffort) => void;
  onSelectSpeedTier?: (tier: SpeedTier) => void;
  onOpenHarnesses: () => void;
}

export const ModelPickerSheet: React.FC<ModelPickerSheetProps> = ({
  visible,
  state,
  coworkerId,
  conversationId,
  onClose,
  onSelectChoice,
  onSelectReasoningEffort,
  onSelectSpeedTier,
  onOpenHarnesses,
}) => {
  const { mode, theme } = useTheme();
  const isDark = mode === "dark";
  const cw = state.coworkers.find((c) => c.id === coworkerId);
  const current = conversationId
    ? effectiveBindingForConversation(state, conversationId).choice
    : (cw?.modelChoice ?? {
        kind: "eigna" as const,
        modelId: DEFAULT_EIGNA_MODEL_ID,
      });
  const activeEngineKind = resolveEffortEngineKind(current, state.harnesses);
  const activeModelId = resolveActiveModelId(current, state.harnesses);
  const activeStops = supportedEffortsFor(activeEngineKind, activeModelId);
  const rawEffort = reasoningEffortForCoworker(state, coworkerId);
  const currentEffort = clampEffortFor(rawEffort, activeEngineKind, activeModelId);
  const activeEffortLabel = reasoningEffortLabel(currentEffort);
  const activeEffortPos = effortNormalizedPosition(currentEffort, activeStops);
  const harnessPalette = harnessEffortPalette(
    activeEngineKind,
    isDark,
    activeModelId
  );
  const activeAccent = effortAccentColor(harnessPalette, isDark);
  const obsidianDark = isDarkObsidianPalette(harnessPalette, isDark);
  const lightPrimary = isLightPrimaryPalette(harnessPalette);
  const effortProfile = effortAnimationProfile(currentEffort);
  const effortIntensity = effortIntensityFactor(currentEffort);
  const isEffortEnergized = currentEffort !== "none";
  const isEffortBreathing =
    currentEffort === "medium" ||
    currentEffort === "high" ||
    currentEffort === "xhigh" ||
    currentEffort === "max" ||
    currentEffort === "ultra";

  const speedSupport = supportedSpeedTiersFor(activeEngineKind, activeModelId);
  const rawSpeedTier = speedTierForCoworker(state, coworkerId);
  const currentSpeedTier = clampSpeedTierFor(
    rawSpeedTier,
    activeEngineKind,
    activeModelId
  );

  const [trackWidth, setTrackWidth] = useState(0);
  const effortProgress = useRef(new Animated.Value(activeEffortPos)).current;
  const shimmerProgress = useRef(new Animated.Value(0)).current;
  const pulseProgress = useRef(new Animated.Value(0)).current;
  const currentEffortRef = useRef<ReasoningEffort>(currentEffort);
  currentEffortRef.current = currentEffort;
  const activeStopsRef = useRef<readonly ReasoningEffort[]>(activeStops);
  activeStopsRef.current = activeStops;
  const wasVisibleRef = useRef(visible);

  useEffect(() => {
    const justOpened = visible && !wasVisibleRef.current;
    wasVisibleRef.current = visible;
    if (!visible) return;

    if (justOpened) {
      effortProgress.setValue(activeEffortPos);
      return;
    }

    Animated.spring(effortProgress, {
      toValue: activeEffortPos,
      damping: 20,
      stiffness: 260,
      mass: 0.7,
      useNativeDriver: false,
    }).start();
  }, [activeEffortPos, effortProgress, visible]);

  useEffect(() => {
    const periodMs = effortProfile.shimmerPeriodMs;
    if (!visible || periodMs === null) {
      shimmerProgress.stopAnimation();
      shimmerProgress.setValue(0);
      pulseProgress.stopAnimation();
      pulseProgress.setValue(0);
      return;
    }

    shimmerProgress.setValue(0);
    const shimmerLoop = Animated.loop(
      Animated.timing(shimmerProgress, {
        toValue: 1,
        duration: periodMs,
        easing: Easing.linear,
        useNativeDriver: true,
      })
    );
    shimmerLoop.start();

    let pulseLoop: Animated.CompositeAnimation | null = null;
    if (isEffortBreathing) {
      pulseProgress.setValue(0);
      const halfPeriod = Math.max(180, Math.round(periodMs / 2));
      pulseLoop = Animated.loop(
        Animated.sequence([
          Animated.timing(pulseProgress, {
            toValue: 1,
            duration: halfPeriod,
            easing: Easing.inOut(Easing.sin),
            useNativeDriver: true,
          }),
          Animated.timing(pulseProgress, {
            toValue: 0,
            duration: halfPeriod,
            easing: Easing.inOut(Easing.sin),
            useNativeDriver: true,
          }),
        ])
      );
      pulseLoop.start();
    } else {
      pulseProgress.stopAnimation();
      pulseProgress.setValue(0);
    }

    return () => {
      shimmerLoop.stop();
      pulseLoop?.stop();
    };
  }, [
    activeEngineKind,
    effortProfile.shimmerPeriodMs,
    isEffortBreathing,
    pulseProgress,
    shimmerProgress,
    visible,
  ]);

  const handleRailLayout = (event: LayoutChangeEvent) => {
    const measured = event.nativeEvent.layout.width;
    if (measured > 0 && Math.abs(measured - trackWidth) > 0.5) {
      setTrackWidth(measured);
    }
  };

  const handleRailTouch = (event: GestureResponderEvent) => {
    if (trackWidth <= 0) return;
    const next = effortFromTrackX(
      event.nativeEvent.locationX,
      trackWidth,
      activeStopsRef.current
    );
    commitEffortSelection(
      currentEffortRef.current,
      next,
      onSelectReasoningEffort
    );
  };

  const handleEffortAccessibilityAction = (event: AccessibilityActionEvent) => {
    const action = event.nativeEvent.actionName;
    if (action === "increment" || action === "decrement") {
      const next = stepReasoningEffort(
        currentEffortRef.current,
        action,
        activeStopsRef.current
      );
      commitEffortSelection(
        currentEffortRef.current,
        next,
        onSelectReasoningEffort
      );
    }
  };

  const fillWidthStyle =
    trackWidth > 0
      ? effortProgress.interpolate({
          inputRange: [0, 1],
          outputRange: [0, trackWidth],
        })
      : effortProgress.interpolate({
          inputRange: [0, 1],
          outputRange: ["0%", "100%"],
        });

  const fillBackgroundColor = hexWithAlpha(
    harnessPalette.primary,
    isEffortEnergized ? effortProfile.fillAlpha : 0.45
  );

  const targetFillWidth = Math.max(1, activeEffortPos * trackWidth);
  const shimmerWidth = Math.max(34, Math.min(86, targetFillWidth * 0.42));
  const shimmerTranslateX = shimmerProgress.interpolate({
    inputRange: [0, 1],
    outputRange: [-shimmerWidth, targetFillWidth + shimmerWidth],
  });

  const badgeDotOpacity = isEffortBreathing
    ? pulseProgress.interpolate({
        inputRange: [0, 1],
        outputRange: [0.45, 1],
      })
    : 1;

  const auraOpacity = isEffortBreathing
    ? pulseProgress.interpolate({
        inputRange: [0, 1],
        outputRange: [0.52, 1],
      })
    : 1;

  const thumbTranslateX = effortProgress.interpolate({
    inputRange: [0, 1],
    outputRange: [0, Math.max(0, trackWidth - EFFORT_THUMB_SIZE)],
  });

  const activeBadgeDotColor = isEffortEnergized
    ? activeAccent
    : theme.inkFaint;
  const activeBadgeBorderColor =
    currentEffort === "none"
      ? theme.line
      : hexWithAlpha(activeAccent, 0.3 + 0.55 * effortIntensity);

  const hasBaseInModels = state.models.some((m) => m.id === DEFAULT_EIGNA_MODEL_ID);
  const eignaModels = hasBaseInModels
    ? state.models
    : [
        {
          id: DEFAULT_EIGNA_MODEL_ID,
          name: "Eigna Base",
          tier: "base" as const,
          status: "ready" as const,
        },
        ...state.models,
      ];

  const externalHarnesses = state.harnesses.filter(
    (h) => h.kind !== "eigna" && h.status !== "available"
  );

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
            styles.sheet,
            { backgroundColor: theme.raised, borderColor: theme.lineStrong },
          ]}
        >
          <View style={styles.sheetHeader}>
            <Text style={[styles.sheetTitle, { color: theme.ink }]}>
              Model & effort
            </Text>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Close model picker"
              onPress={onClose}
            >
              <Text style={[styles.closeText, { color: theme.muted }]}>×</Text>
            </Pressable>
          </View>

          <ScrollView style={styles.list} contentContainerStyle={styles.listInner}>
            <Text style={[styles.sectionLabel, { color: theme.soft }]}>
              Models
            </Text>

            {/* Eigna Base + synced Company / Custom models */}
            {eignaModels.map((m) => {
              const active =
                (current.kind === "eigna" && current.modelId === m.id) ||
                (current.kind === "auto" &&
                  (state.selectedModelId || DEFAULT_EIGNA_MODEL_ID) === m.id);
              const tierLabel =
                m.tier === "base"
                  ? "Base"
                  : m.tier === "custom"
                    ? "Custom"
                    : "Company";
              const modelCaps =
                "capabilities" in m && m.capabilities
                  ? m.capabilities
                  : parseEignaModelCapabilities(
                      m.id,
                      "business" in m ? m.business : null
                    );
              const capTags = capabilityTags(modelCaps).slice(0, 3);
              return (
                <Pressable
                  key={m.id}
                  accessibilityRole="button"
                  onPress={() => {
                    onSelectChoice({ kind: "eigna", modelId: m.id });
                    onClose();
                  }}
                  style={[
                    styles.row,
                    {
                      backgroundColor: active ? theme.okBg : theme.surface,
                      borderColor: active ? theme.okInk : theme.line,
                    },
                  ]}
                >
                  <PluginBrandIcon slug="eigna" name="Eigna" size={20} />
                  <View style={styles.rowText}>
                    <Text
                      numberOfLines={1}
                      style={[styles.rowTitle, { color: theme.ink }]}
                    >
                      {m.name}
                    </Text>
                    {capTags.length > 0 ? (
                      <View style={styles.capChipRow}>
                        {capTags.map((tag) => (
                          <View
                            key={tag}
                            style={[
                              styles.capChip,
                              {
                                backgroundColor:
                                  tag === "Video Gen" ||
                                  tag === "Image Gen" ||
                                  tag === "Motion / Swap"
                                    ? theme.infoBg
                                    : tag === "Duplex Live"
                                      ? theme.okBg
                                      : theme.sunk,
                              },
                            ]}
                          >
                            <Text
                              style={[
                                styles.capChipText,
                                {
                                  color:
                                    tag === "Video Gen" ||
                                    tag === "Image Gen" ||
                                    tag === "Motion / Swap"
                                      ? theme.infoInk
                                      : tag === "Duplex Live"
                                        ? theme.okInk
                                        : theme.muted,
                                },
                              ]}
                            >
                              {tag}
                            </Text>
                          </View>
                        ))}
                      </View>
                    ) : null}
                  </View>
                  <View style={styles.rowRight}>
                    {m.status !== "ready" ? (
                      <View
                        style={[
                          styles.badge,
                          { backgroundColor: theme.warnBg },
                        ]}
                      >
                        <Text
                          style={[styles.badgeText, { color: theme.warnInk }]}
                        >
                          {m.status}
                        </Text>
                      </View>
                    ) : null}
                    <View
                      style={[styles.badge, { backgroundColor: theme.sunk }]}
                    >
                      <Text style={[styles.badgeText, { color: theme.soft }]}>
                        {tierLabel}
                      </Text>
                    </View>
                    {active ? (
                      <Text style={[styles.checkMark, { color: theme.okInk }]}>
                        ✓
                      </Text>
                    ) : null}
                  </View>
                </Pressable>
              );
            })}

            {/* Configured providers grouped with their brand logo and discovered models */}
            {externalHarnesses.length > 0 ? (
              <View style={[styles.subsection, { borderTopColor: theme.line }]}>
                <Text style={[styles.sectionLabel, { color: theme.soft }]}>
                  Harnesses
                </Text>
                {externalHarnesses.map((h) => {
                  const discovered = h.discoveredModels ?? [];
                  const rawModels =
                    discovered.length > 0
                      ? discovered
                      : fallbackModelsForLocalHarness(h.id, h.name);
                  const isAgyHarness =
                    h.id.toLowerCase().includes("antigravity") ||
                    /\bagy\b/i.test(h.name);
                  const models = isAgyHarness
                    ? deduplicateAntigravityModels(rawModels)
                    : rawModels;
                  if (models.length === 0) {
                    const active =
                      (current.kind === "harness" && current.harnessId === h.id) ||
                      (current.kind === "markets_mcp" && h.kind === "mcp");
                    return (
                      <Pressable
                        key={h.id}
                        accessibilityRole="button"
                        onPress={() => {
                          if (h.kind === "mcp") {
                            onSelectChoice({ kind: "markets_mcp" });
                          } else {
                            onSelectChoice({
                              kind: "harness",
                              harnessId: h.id,
                              label: h.name,
                            });
                          }
                          onClose();
                        }}
                        style={[
                          styles.row,
                          {
                            backgroundColor: active ? theme.okBg : theme.surface,
                            borderColor: active ? theme.okInk : theme.line,
                          },
                        ]}
                      >
                        <HarnessBrandIcon kind={h.kind} size={26} />
                        <View style={styles.rowText}>
                          <Text
                            numberOfLines={1}
                            style={[styles.rowTitle, { color: theme.ink }]}
                          >
                            {h.name}
                          </Text>
                          <Text
                            numberOfLines={1}
                            style={[styles.rowSub, { color: theme.muted }]}
                          >
                            {h.detail}
                          </Text>
                        </View>
                        {active ? (
                          <Text style={[styles.checkMark, { color: theme.okInk }]}>
                            ✓
                          </Text>
                        ) : null}
                      </Pressable>
                    );
                  }

                  return (
                    <View key={h.id} style={styles.providerGroup}>
                      <View style={styles.providerHeader}>
                        <HarnessBrandIcon kind={h.kind} size={20} />
                        <Text
                          numberOfLines={1}
                          style={[styles.providerHeaderTitle, { color: theme.soft }]}
                        >
                          {h.name}
                        </Text>
                        <Text style={[styles.providerCount, { color: theme.muted }]}>
                          {models.length}
                        </Text>
                      </View>
                      {models.map((modelId) => {
                        const normalizedCurrent =
                          current.kind === "harness" && current.modelId
                            ? isAgyHarness
                              ? normalizeAntigravityBaseModel(current.modelId)
                              : current.modelId
                            : undefined;
                        const normalizedSelected = h.selectedModel
                          ? isAgyHarness
                            ? normalizeAntigravityBaseModel(h.selectedModel)
                            : h.selectedModel
                          : undefined;
                        const active =
                          current.kind === "harness" &&
                          current.harnessId === h.id &&
                          (normalizedCurrent === modelId ||
                            (!normalizedCurrent && normalizedSelected === modelId));
                        const rowEngineKind = resolveEffortEngineKind(
                          { kind: "harness", harnessId: h.id, label: h.name, modelId },
                          state.harnesses
                        );
                        const rowCaps = capabilitiesForModel(rowEngineKind, modelId);
                        const rowCapTags = capabilityTags(rowCaps).slice(0, 3);
                        return (
                          <Pressable
                            key={`${h.id}:${modelId}`}
                            accessibilityRole="button"
                            onPress={() => {
                              onSelectChoice({
                                kind: "harness",
                                harnessId: h.id,
                                label: h.name,
                                modelId,
                              });
                              onClose();
                            }}
                            style={[
                              styles.row,
                              {
                                backgroundColor: active ? theme.okBg : theme.surface,
                                borderColor: active ? theme.okInk : theme.line,
                              },
                            ]}
                          >
                            <HarnessBrandIcon kind={h.kind} size={22} />
                            <View style={styles.rowText}>
                              <Text
                                numberOfLines={1}
                                style={[styles.rowTitle, { color: theme.ink }]}
                              >
                                {modelId}
                              </Text>
                              {rowCapTags.length > 0 ? (
                                <View style={styles.capChipRow}>
                                  {rowCapTags.map((tag) => (
                                    <View
                                      key={tag}
                                      style={[
                                        styles.capChip,
                                        { backgroundColor: theme.sunk },
                                      ]}
                                    >
                                      <Text
                                        style={[
                                          styles.capChipText,
                                          { color: theme.muted },
                                        ]}
                                      >
                                        {tag}
                                      </Text>
                                    </View>
                                  ))}
                                </View>
                              ) : null}
                            </View>
                            {active ? (
                              <Text style={[styles.checkMark, { color: theme.okInk }]}>
                                ✓
                              </Text>
                            ) : null}
                          </Pressable>
                        );
                      })}
                    </View>
                  );
                })}
              </View>
            ) : null}

            {/* Dynamic N-stop Animated Reasoning Effort Bar (3..6 stops per harness/model) */}
            <View style={[styles.effortSection, { borderTopColor: theme.line }]}>
              <View style={styles.effortHeaderRow}>
                <Text style={[styles.effortHeading, { color: theme.soft }]}>
                  Reasoning effort
                </Text>
                <View
                  style={[
                    styles.effortBadge,
                    {
                      backgroundColor: isEffortEnergized
                        ? harnessPalette.badgeBg
                        : theme.sunk,
                      borderColor: activeBadgeBorderColor,
                    },
                  ]}
                >
                  <Animated.View
                    style={[
                      styles.effortBadgeDot,
                      {
                        backgroundColor: activeBadgeDotColor,
                        opacity: badgeDotOpacity,
                        shadowColor: isEffortEnergized
                          ? activeAccent
                          : "transparent",
                        shadowOpacity: isEffortBreathing ? 0.65 : 0,
                        shadowRadius: 3 + 3.5 * effortIntensity,
                        shadowOffset: { width: 0, height: 0 },
                      },
                    ]}
                  />
                  <Text
                    style={[
                      styles.effortBadgeText,
                      {
                        color: isEffortEnergized
                          ? harnessPalette.badgeInk
                          : theme.muted,
                      },
                    ]}
                  >
                    {activeEffortLabel}
                  </Text>
                </View>
              </View>

              <View
                accessible
                accessibilityRole="adjustable"
                accessibilityLabel="Reasoning effort"
                accessibilityValue={{ text: activeEffortLabel }}
                accessibilityActions={[
                  { name: "increment" },
                  { name: "decrement" },
                ]}
                onAccessibilityAction={handleEffortAccessibilityAction}
                onLayout={handleRailLayout}
                onStartShouldSetResponder={() => true}
                onMoveShouldSetResponder={() => true}
                onResponderTerminationRequest={() => false}
                onResponderGrant={handleRailTouch}
                onResponderMove={handleRailTouch}
                style={styles.effortRail}
              >
                {/* Recessed pill track */}
                <View
                  pointerEvents="none"
                  style={[
                    styles.effortTrack,
                    {
                      backgroundColor: theme.sunk,
                      borderColor: theme.line,
                    },
                  ]}
                />

                {/* Progressive harness-colored ambient glow aura */}
                {isEffortEnergized && effortProfile.glowAlpha > 0 ? (
                  <Animated.View
                    pointerEvents="none"
                    style={[
                      styles.effortAuraWrap,
                      {
                        width: fillWidthStyle,
                        height: effortProfile.trackHeightPx + 6,
                      },
                    ]}
                  >
                    <Animated.View
                      style={[
                        styles.effortAuraInner,
                        {
                          backgroundColor: hexWithAlpha(
                            activeAccent,
                            effortProfile.glowAlpha * 0.42
                          ),
                          shadowColor: activeAccent,
                          shadowOpacity: Math.min(
                            0.85,
                            effortProfile.glowAlpha + 0.18
                          ),
                          shadowRadius: 5 + 9 * effortIntensity,
                          opacity: auraOpacity,
                        },
                      ]}
                    />
                  </Animated.View>
                ) : null}

                {/* Harness-colored animated fill bar with clipped luminous shimmer sweep */}
                <Animated.View
                  pointerEvents="none"
                  style={[
                    styles.effortFill,
                    {
                      width: fillWidthStyle,
                      height: effortProfile.trackHeightPx,
                      backgroundColor: fillBackgroundColor,
                      borderWidth: obsidianDark ? 1 : 0,
                      borderColor: obsidianDark
                        ? hexWithAlpha(harnessPalette.highlight, 0.36)
                        : "transparent",
                    },
                  ]}
                >
                  {effortProfile.shimmerPeriodMs !== null && trackWidth > 0 ? (
                    <Animated.View
                      pointerEvents="none"
                      style={[
                        styles.effortShimmerRibbon,
                        {
                          width: shimmerWidth,
                          backgroundColor: hexWithAlpha(
                            harnessPalette.highlight,
                            effortProfile.shimmerAlpha * 0.42
                          ),
                          transform: [{ translateX: shimmerTranslateX }],
                        },
                      ]}
                    >
                      <View
                        style={[
                          styles.effortShimmerMid,
                          {
                            width: shimmerWidth * 0.62,
                            backgroundColor: hexWithAlpha(
                              harnessPalette.highlight,
                              effortProfile.shimmerAlpha * 0.7
                            ),
                          },
                        ]}
                      >
                        <View
                          style={[
                            styles.effortShimmerCore,
                            {
                              width: shimmerWidth * 0.28,
                              backgroundColor: hexWithAlpha(
                                "#FFFFFF",
                                effortProfile.shimmerAlpha * 0.85
                              ),
                            },
                          ]}
                        />
                      </View>
                    </Animated.View>
                  ) : null}
                </Animated.View>

                {/* Dynamic N-stop detents */}
                {trackWidth > 0
                  ? activeStops.map((stop) => {
                      const stopPos = effortNormalizedPosition(stop, activeStops);
                      const isLit =
                        activeEffortPos > 0.001 &&
                        stopPos <= activeEffortPos + 0.001;
                      return (
                        <View
                          key={`detent-${stop}`}
                          pointerEvents="none"
                          style={[
                            styles.effortDetent,
                            {
                              left: effortDetentLeft(stopPos, trackWidth),
                              backgroundColor: isLit
                                ? lightPrimary
                                  ? hexWithAlpha("#0D0E10", 0.42)
                                  : harnessPalette.highlight
                                : theme.lineStrong,
                              opacity: isLit ? 0.88 : 1,
                            },
                          ]}
                        />
                      );
                    })
                  : null}

                {/* Animated gliding circular thumb */}
                <Animated.View
                  pointerEvents="none"
                  style={[
                    styles.effortThumb,
                    {
                      backgroundColor: theme.surface2,
                      borderColor: isEffortEnergized
                        ? activeAccent
                        : theme.lineStrong,
                      shadowColor: isEffortEnergized
                        ? activeAccent
                        : "#000000",
                      shadowOpacity: isEffortEnergized
                        ? Math.min(0.85, 0.28 + effortProfile.glowAlpha * 0.75)
                        : 0.22,
                      shadowRadius: 3.5 + 7 * effortIntensity,
                      opacity: trackWidth > 0 ? 1 : 0,
                      transform: [{ translateX: thumbTranslateX }],
                    },
                  ]}
                >
                  {isEffortEnergized ? (
                    <View
                      style={[
                        styles.effortThumbCore,
                        {
                          backgroundColor: hexWithAlpha(
                            activeAccent,
                            effortProfile.fillAlpha
                          ),
                        },
                      ]}
                    />
                  ) : null}
                </Animated.View>
              </View>

              <View style={styles.effortLabelsRow}>
                {activeStops.map((stop, idx) => {
                  const active = currentEffort === stop;
                  const alignStyle =
                    idx === 0
                      ? styles.effortStopStart
                      : idx === activeStops.length - 1
                        ? styles.effortStopEnd
                        : styles.effortStopCenter;
                  return (
                    <Pressable
                      key={stop}
                      accessibilityRole="button"
                      accessibilityState={{ selected: active }}
                      onPress={() =>
                        commitEffortSelection(
                          currentEffort,
                          stop,
                          onSelectReasoningEffort
                        )
                      }
                      style={[styles.effortStopBtn, alignStyle]}
                    >
                      <Text
                        numberOfLines={1}
                        style={[
                          styles.effortStopText,
                          {
                            fontSize: activeStops.length >= 5 ? 10.5 : 11.5,
                            color: active ? harnessPalette.badgeInk : theme.muted,
                            fontFamily: active ? FONTS.semibold : FONTS.medium,
                          },
                        ]}
                      >
                        {reasoningEffortShortLabel(stop, activeStops.length)}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>
            </View>

            {/* Per-model Speed Tier section (Codex Standard/Fast/Ultrafast or Eigna Dedicated GPU) */}
            {speedSupport.kind === "always_ultrafast_dedicated" ? (
              <View
                style={[styles.speedDedicatedRow, { borderTopColor: theme.line }]}
              >
                <View style={styles.speedDedicatedLeft}>
                  <ZapBolts count={2} size={13} color={theme.ink} />
                  <Text style={[styles.speedDedicatedText, { color: theme.ink }]}>
                    Ultra-fast
                  </Text>
                </View>
                <View
                  style={[
                    styles.speedDedicatedBadge,
                    { backgroundColor: theme.sunk, borderColor: theme.line },
                  ]}
                >
                  <Text
                    style={[
                      styles.speedDedicatedBadgeText,
                      { color: theme.soft },
                    ]}
                  >
                    Dedicated GPU
                  </Text>
                </View>
              </View>
            ) : speedSupport.kind === "selectable" ? (
              <View style={[styles.speedSection, { borderTopColor: theme.line }]}>
                <View style={styles.effortHeaderRow}>
                  <Text style={[styles.effortHeading, { color: theme.soft }]}>
                    Speed
                  </Text>
                  {speedTierBoltCount(currentSpeedTier) > 0 ? (
                    <View
                      style={[
                        styles.effortBadge,
                        {
                          backgroundColor: harnessPalette.badgeBg,
                          borderColor: hexWithAlpha(activeAccent, 0.45),
                        },
                      ]}
                    >
                      <ZapBolts
                        count={speedTierBoltCount(currentSpeedTier)}
                        size={11}
                        color={activeAccent}
                      />
                      <Text
                        style={[
                          styles.effortBadgeText,
                          { color: harnessPalette.badgeInk },
                        ]}
                      >
                        {speedTierLabel(currentSpeedTier)}
                      </Text>
                    </View>
                  ) : null}
                </View>
                <View
                  style={[
                    styles.speedSegmentedBar,
                    { backgroundColor: theme.sunk, borderColor: theme.line },
                  ]}
                >
                  {speedSupport.tiers.map((tier) => {
                    const selected = currentSpeedTier === tier;
                    const bolts = speedTierBoltCount(tier);
                    return (
                      <Pressable
                        key={tier}
                        accessibilityRole="button"
                        accessibilityState={{ selected }}
                        onPress={() => {
                          if (!selected) onSelectSpeedTier?.(tier);
                        }}
                        style={[
                          styles.speedSegment,
                          selected
                            ? {
                                backgroundColor: harnessPalette.badgeBg,
                                borderColor: hexWithAlpha(activeAccent, 0.55),
                              }
                            : { borderColor: "transparent" },
                        ]}
                      >
                        {bolts > 0 ? (
                          <ZapBolts
                            count={bolts}
                            size={12}
                            color={selected ? activeAccent : theme.muted}
                          />
                        ) : null}
                        <Text
                          numberOfLines={1}
                          style={[
                            styles.speedSegmentText,
                            {
                              color: selected
                                ? harnessPalette.badgeInk
                                : theme.muted,
                              fontFamily: selected
                                ? FONTS.semibold
                                : FONTS.medium,
                            },
                          ]}
                        >
                          {speedTierLabel(tier)}
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>
              </View>
            ) : null}

            {/* Harnesses link */}
            <Pressable
              accessibilityRole="button"
              onPress={() => {
                onClose();
                onOpenHarnesses();
              }}
              style={[styles.manageBtn, { borderTopColor: theme.line }]}
            >
              <Text style={[styles.manageBtnText, { color: theme.soft }]}>
                + Manage harnesses
              </Text>
            </Pressable>
          </ScrollView>
        </View>
      </View>
    </Modal>
  );
};

const styles = StyleSheet.create({
  backdrop: {
    flex: 1,
    justifyContent: "flex-end",
    padding: 12,
  },
  sheet: {
    borderRadius: 20,
    borderWidth: 1,
    padding: 14,
    maxHeight: "78%",
  },
  sheetHeader: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 4,
    marginBottom: 8,
  },
  sheetTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 15,
  },
  closeText: {
    fontSize: 20,
    paddingHorizontal: 6,
  },
  list: {
    flexGrow: 0,
  },
  listInner: {
    gap: 6,
  },
  sectionLabel: {
    fontFamily: FONTS.semibold,
    fontSize: 11.5,
    paddingHorizontal: 4,
    marginBottom: 2,
  },
  subsection: {
    marginTop: 6,
    paddingTop: 10,
    borderTopWidth: 1,
    gap: 6,
  },
  providerGroup: {
    gap: 6,
    marginTop: 4,
  },
  providerHeader: {
    flexDirection: "row",
    alignItems: "center",
    gap: 7,
    paddingHorizontal: 4,
    paddingTop: 2,
  },
  providerHeaderTitle: {
    flex: 1,
    fontFamily: FONTS.semibold,
    fontSize: 11.5,
  },
  providerCount: {
    fontFamily: FONTS.regular,
    fontSize: 11,
  },
  row: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 11,
    paddingVertical: 10,
    borderRadius: RADII.md,
    borderWidth: 1,
    gap: 10,
  },
  rowText: {
    flex: 1,
    minWidth: 0,
  },
  rowTitle: {
    fontFamily: FONTS.medium,
    fontSize: 13.5,
  },
  rowSub: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
    marginTop: 1,
  },
  rowRight: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    flexShrink: 0,
  },
  badge: {
    paddingHorizontal: 7,
    paddingVertical: 2,
    borderRadius: 999,
  },
  badgeText: {
    fontFamily: FONTS.medium,
    fontSize: 10.5,
  },
  checkMark: {
    fontFamily: FONTS.semibold,
    fontSize: 13,
  },
  effortSection: {
    marginTop: 6,
    paddingTop: 12,
    borderTopWidth: 1,
    gap: 6,
    paddingHorizontal: 2,
  },
  effortHeaderRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
  },
  effortHeading: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  effortBadge: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    paddingHorizontal: 8,
    paddingVertical: 2,
    borderRadius: 999,
    borderWidth: 1,
  },
  effortBadgeDot: {
    width: 6,
    height: 6,
    borderRadius: 3,
  },
  effortBadgeText: {
    fontFamily: FONTS.semibold,
    fontSize: 11,
  },
  effortRail: {
    height: 32,
    width: "100%",
    position: "relative",
    justifyContent: "center",
  },
  effortTrack: {
    position: "absolute",
    left: 0,
    right: 0,
    height: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  effortFill: {
    position: "absolute",
    left: 0,
    height: 6,
    borderRadius: 999,
    overflow: "hidden",
    justifyContent: "center",
  },
  effortAuraWrap: {
    position: "absolute",
    left: 0,
    borderRadius: 999,
  },
  effortAuraInner: {
    ...StyleSheet.absoluteFillObject,
    borderRadius: 999,
    shadowOffset: { width: 0, height: 0 },
  },
  effortShimmerRibbon: {
    position: "absolute",
    left: 0,
    top: 0,
    bottom: 0,
    borderRadius: 999,
    alignItems: "center",
    justifyContent: "center",
  },
  effortShimmerMid: {
    height: "100%",
    borderRadius: 999,
    alignItems: "center",
    justifyContent: "center",
  },
  effortShimmerCore: {
    height: "100%",
    borderRadius: 999,
  },
  effortDetent: {
    position: "absolute",
    width: EFFORT_DETENT_SIZE,
    height: EFFORT_DETENT_SIZE,
    borderRadius: EFFORT_DETENT_SIZE / 2,
  },
  effortThumb: {
    position: "absolute",
    left: 0,
    width: EFFORT_THUMB_SIZE,
    height: EFFORT_THUMB_SIZE,
    borderRadius: EFFORT_THUMB_SIZE / 2,
    borderWidth: 2,
    alignItems: "center",
    justifyContent: "center",
    shadowOffset: { width: 0, height: 1.5 },
    shadowOpacity: 0.22,
    shadowRadius: 3,
    elevation: 3,
  },
  effortThumbCore: {
    width: 5,
    height: 5,
    borderRadius: 2.5,
  },
  effortLabelsRow: {
    flexDirection: "row",
    alignItems: "center",
  },
  effortStopBtn: {
    paddingVertical: 2,
  },
  effortStopStart: {
    flex: 0.5,
    alignItems: "flex-start",
  },
  effortStopCenter: {
    flex: 1,
    alignItems: "center",
  },
  effortStopEnd: {
    flex: 0.5,
    alignItems: "flex-end",
  },
  effortStopText: {
    fontSize: 11.5,
  },
  zapRow: {
    flexDirection: "row",
    alignItems: "center",
  },
  speedSection: {
    marginTop: 6,
    paddingTop: 10,
    borderTopWidth: 1,
    gap: 6,
    paddingHorizontal: 2,
  },
  speedSegmentedBar: {
    flexDirection: "row",
    alignItems: "center",
    borderRadius: 10,
    borderWidth: 1,
    padding: 2,
    gap: 2,
  },
  speedSegment: {
    flex: 1,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
    gap: 4,
    paddingVertical: 6,
    paddingHorizontal: 6,
    borderRadius: 8,
    borderWidth: 1,
  },
  speedSegmentText: {
    fontSize: 11.5,
  },
  speedDedicatedRow: {
    marginTop: 6,
    paddingTop: 10,
    borderTopWidth: 1,
    paddingHorizontal: 2,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
  },
  speedDedicatedLeft: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
  },
  speedDedicatedText: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
  speedDedicatedBadge: {
    paddingHorizontal: 8,
    paddingVertical: 2,
    borderRadius: 999,
    borderWidth: 1,
  },
  speedDedicatedBadgeText: {
    fontFamily: FONTS.medium,
    fontSize: 10.5,
  },
  manageBtn: {
    marginTop: 6,
    paddingTop: 12,
    paddingBottom: 4,
    paddingHorizontal: 4,
    borderTopWidth: 1,
  },
  manageBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  capChipRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 4,
    marginTop: 2,
  },
  capChip: {
    paddingHorizontal: 6,
    paddingVertical: 1.5,
    borderRadius: 999,
  },
  capChipText: {
    fontFamily: FONTS.medium,
    fontSize: 9.5,
  },
});
