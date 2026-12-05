import React, { useState } from "react";
import {
  KeyboardAvoidingView,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from "react-native";
import { Avatar } from "../components/Avatar";
import { Composer } from "../components/Composer";
import { HarnessBrandIcon } from "../components/HarnessBrandIcon";
import { ModelPickerSheet } from "../components/ModelPickerSheet";
import { avatarMetaFor } from "../data/avatars";
import {
  AppState,
  botDevicePlacement,
  compactReceiptLabel,
  CoWorkerModelChoice,
  effectiveModelLabelForConversation,
  observationForMessage,
  pendingApprovalsForConversation,
  pendingSpawnProposalsForConversation,
} from "../lib/appState";
import { deviceTransportShortLabel } from "../lib/devices";
import {
  effectiveSpawnDecision,
  spawnDecisionBadgeLabel,
} from "../lib/botSpawner";
import {
  DEFAULT_EIGNA_MODEL_ID,
  ReasoningEffort,
} from "../lib/gatewayApi";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface ChatScreenProps {
  state: AppState;
  pickerOpen: boolean;
  onClosePicker: () => void;
  defaultExpandThinking?: boolean;
  onSendMessage: (text: string) => void;
  onDecideApproval: (approvalId: string, approve: boolean) => void;
  onToggleHelpful: (messageId: string) => void;
  onSelectModelChoice: (conversationId: string, choice: CoWorkerModelChoice) => void;
  onSelectReasoningEffort: (coworkerId: string, effort: ReasoningEffort) => void;
  onOpenHarnesses: () => void;
  onOpenDevices?: () => void;
  onSwitchToBaseModel: () => void;
  onTriggerSpawnFromText: (text: string) => void;
  onCreateBotFromProposal: (proposalId: string) => void;
  onSwitchProposalChoice: (proposalId: string) => void;
  onDismissProposal: (proposalId: string) => void;
  onSetLearningFeedback: (
    obsOrMsgId: string,
    accepted: boolean,
    skipped: boolean
  ) => void;
}

export const ChatScreen: React.FC<ChatScreenProps> = ({
  state,
  pickerOpen,
  onClosePicker,
  defaultExpandThinking = false,
  onSendMessage,
  onDecideApproval,
  onToggleHelpful,
  onSelectModelChoice,
  onSelectReasoningEffort,
  onOpenHarnesses,
  onOpenDevices,
  onSwitchToBaseModel,
  onTriggerSpawnFromText,
  onCreateBotFromProposal,
  onSwitchProposalChoice,
  onDismissProposal,
  onSetLearningFeedback,
}) => {
  const { theme } = useTheme();
  const [draft, setDraft] = useState("");
  const [expandedThinking, setExpandedThinking] = useState<
    Record<string, boolean>
  >({});

  const toggleThinking = (msgId: string) => {
    setExpandedThinking((prev) => ({
      ...prev,
      [msgId]: !(prev[msgId] ?? defaultExpandThinking),
    }));
  };

  const activeConv =
    state.conversations.find((c) => c.id === state.selectedConversationId) ??
    state.conversations[0];
  const activeCw =
    state.coworkers.find(
      (c) => c.id === (activeConv?.coworkerId ?? state.selectedCoworkerId)
    ) ?? state.coworkers[0];

  const messages = activeConv
    ? state.messagesByConversation[activeConv.id] ?? []
    : [];
  const pendingApprovals = activeConv
    ? pendingApprovalsForConversation(state, activeConv.id)
    : [];
  const pendingSpawns = activeConv
    ? pendingSpawnProposalsForConversation(state, activeConv.id)
    : [];

  const meta = avatarMetaFor(activeCw.outfitId);
  const activeConvId = activeConv?.id ?? state.selectedConversationId;
  const modelLabel = effectiveModelLabelForConversation(state, activeConvId);
  const activePlacement = botDevicePlacement(state, activeCw.id);
  const activeDeviceLabel =
    activePlacement.isCloudVm || activePlacement.isCurrentDevice
      ? activePlacement.label
      : `${activePlacement.label} · ${deviceTransportShortLabel(activePlacement.transport)}`;

  const handleSend = () => {
    const clean = draft.trim();
    if (!clean || state.thinking) return;
    setDraft("");
    onSendMessage(clean);
  };

  return (
    <KeyboardAvoidingView
      style={[styles.screen, { backgroundColor: theme.canvas }]}
      behavior={Platform.OS === "ios" ? "padding" : undefined}
    >
      <ScrollView
        style={styles.threadScroll}
        contentContainerStyle={styles.threadContent}
        keyboardShouldPersistTaps="handled"
        showsVerticalScrollIndicator={false}
      >
        {/* Minimal Bot intro */}
        <View style={styles.introRow}>
          <Avatar
            outfitId={activeCw.outfitId}
            size={54}
            ringColor={meta.accentHex}
          />
          <View style={styles.introText}>
            <View style={styles.introNameRow}>
              <Text style={[styles.introName, { color: theme.ink }]}>
                {activeCw.name}
              </Text>
              <Pressable
                onPress={onOpenDevices}
                style={[
                  styles.routingPill,
                  {
                    backgroundColor: theme.sunk,
                    borderColor: theme.line,
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 5,
                  },
                ]}
              >
                <View
                  style={{
                    width: 6,
                    height: 6,
                    borderRadius: 999,
                    backgroundColor: activePlacement.online
                      ? theme.okInk
                      : theme.muted,
                  }}
                />
                <Text style={[styles.routingPillText, { color: theme.soft }]}>
                  {activeDeviceLabel}
                </Text>
              </Pressable>
              <View
                style={[
                  styles.routingPill,
                  {
                    backgroundColor: state.eignaOnlyMode
                      ? theme.okBg
                      : theme.sunk,
                    borderColor: state.eignaOnlyMode ? theme.okInk : theme.line,
                  },
                ]}
              >
                <Text
                  style={[
                    styles.routingPillText,
                    { color: state.eignaOnlyMode ? theme.okInk : theme.soft },
                  ]}
                >
                  {state.eignaOnlyMode
                    ? "Private · Eigna"
                    : "Hybrid · Private in Eigna"}
                </Text>
              </View>
            </View>
            <Text style={[styles.introSummary, { color: theme.soft }]}>
              {activeCw.summary}
            </Text>
          </View>
        </View>

        {/* Messages */}
        <View style={styles.messagesWrap}>
          {messages.map((msg) => {
            if (msg.role === "user") {
              return (
                <View key={msg.id} style={styles.userRow}>
                  <View
                    style={[
                      styles.userBubble,
                      { backgroundColor: theme.sunk },
                    ]}
                  >
                    <Text style={[styles.messageText, { color: theme.ink }]}>
                      {msg.content}
                    </Text>
                  </View>
                </View>
              );
            }

            const isHelpful = state.helpfulMessageIds.includes(msg.id);
            const receipt = msg.routingReceipt
              ? compactReceiptLabel(msg.routingReceipt)
              : (msg.engineLabel ?? null);
            const isRedacted = Boolean(receipt && receipt.includes("Redacted"));
            const reasoning = msg.reasoningContent?.trim() || "";
            const isThinkingOpen =
              expandedThinking[msg.id] ?? defaultExpandThinking;
            const learningObs = activeConv
              ? observationForMessage(state, activeConv.id, msg.id)
              : undefined;
            const obsChip = learningObs
              ? learningObs.skipped
                ? { label: "Skipped", bg: theme.sunk, ink: theme.muted }
                : learningObs.accepted
                  ? { label: "Useful · v(n+1)", bg: theme.okBg, ink: theme.okInk }
                  : learningObs.synced
                    ? { label: "Synced · v(n+1)", bg: theme.infoBg, ink: theme.infoInk }
                    : { label: "Queued for v(n+1)", bg: theme.infoBg, ink: theme.infoInk }
              : null;

            return (
              <View key={msg.id} style={styles.assistantBlock}>
                <View style={styles.metaRow}>
                  {receipt ? (
                    <View
                      style={[
                        styles.receiptPill,
                        {
                          backgroundColor: isRedacted ? theme.warnBg : theme.okBg,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.receiptText,
                          { color: isRedacted ? theme.warnInk : theme.okInk },
                        ]}
                      >
                        {receipt}
                      </Text>
                    </View>
                  ) : null}
                  {obsChip ? (
                    <View
                      style={[
                        styles.receiptPill,
                        { backgroundColor: obsChip.bg },
                      ]}
                    >
                      <Text
                        style={[styles.receiptText, { color: obsChip.ink }]}
                      >
                        {obsChip.label}
                      </Text>
                    </View>
                  ) : null}
                  <Text style={[styles.timestamp, { color: theme.muted }]}>
                    {msg.timestamp}
                  </Text>
                </View>

                {reasoning.length > 0 ? (
                  <View style={styles.thinkingWrap}>
                    <Pressable
                      accessibilityRole="button"
                      onPress={() => toggleThinking(msg.id)}
                      style={[
                        styles.thinkingToggle,
                        {
                          backgroundColor: theme.sunk,
                          borderColor: theme.line,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.thinkingToggleText,
                          { color: theme.soft },
                        ]}
                      >
                        {isThinkingOpen ? "▾ Thinking" : "▸ Thinking"}
                      </Text>
                    </Pressable>
                    {isThinkingOpen ? (
                      <View
                        style={[
                          styles.thinkingTraceBox,
                          {
                            backgroundColor: theme.sunk,
                            borderLeftColor: theme.lineStrong,
                          },
                        ]}
                      >
                        <Text
                          style={[
                            styles.thinkingTraceText,
                            { color: theme.soft },
                          ]}
                        >
                          {reasoning}
                        </Text>
                      </View>
                    ) : null}
                  </View>
                ) : null}

                <Text style={[styles.assistantText, { color: theme.ink }]}>
                  {msg.content}
                </Text>

                <View style={styles.msgActions}>
                  <Pressable
                    onPress={() => onToggleHelpful(msg.id)}
                    style={[
                      styles.msgActionBtn,
                      isHelpful ? { backgroundColor: theme.okBg } : null,
                    ]}
                  >
                    <Text
                      style={[
                        styles.msgActionText,
                        { color: isHelpful ? theme.okInk : theme.muted },
                      ]}
                    >
                      {isHelpful ? "✓ Helpful" : "Helpful"}
                    </Text>
                  </Pressable>
                  {learningObs ? (
                    <>
                      <Pressable
                        onPress={() =>
                          onSetLearningFeedback(
                            learningObs.id,
                            !(learningObs.accepted && !learningObs.skipped),
                            false
                          )
                        }
                        style={[
                          styles.msgActionBtn,
                          {
                            backgroundColor:
                              learningObs.accepted && !learningObs.skipped
                                ? theme.okBg
                                : theme.sunk,
                          },
                        ]}
                      >
                        <Text
                          style={[
                            styles.msgActionText,
                            {
                              color:
                                learningObs.accepted && !learningObs.skipped
                                  ? theme.okInk
                                  : theme.soft,
                            },
                          ]}
                        >
                          {learningObs.accepted && !learningObs.skipped
                            ? "✓ Useful for v(n+1)"
                            : "Useful for v(n+1)"}
                        </Text>
                      </Pressable>
                      <Pressable
                        onPress={() =>
                          onSetLearningFeedback(
                            learningObs.id,
                            false,
                            !learningObs.skipped
                          )
                        }
                        style={[
                          styles.msgActionBtn,
                          learningObs.skipped
                            ? { backgroundColor: theme.sunk }
                            : null,
                        ]}
                      >
                        <Text
                          style={[
                            styles.msgActionText,
                            {
                              color: learningObs.skipped
                                ? theme.ink
                                : theme.muted,
                            },
                          ]}
                        >
                          {learningObs.skipped ? "Skipped" : "Skip learning"}
                        </Text>
                      </Pressable>
                    </>
                  ) : null}
                </View>
              </View>
            );
          })}

          {state.thinking ? (
            <View
              style={[
                styles.thinkingCard,
                { backgroundColor: theme.sunk, borderColor: theme.line },
              ]}
            >
              <Text style={[styles.thinkingLabel, { color: theme.soft }]}>
                Thinking...
              </Text>
              <Text style={[styles.thinkingEngine, { color: theme.muted }]}>
                {modelLabel}
              </Text>
            </View>
          ) : null}

          {/* Inline Bot-Spawns-Bot proposals directly inside the conversation */}
          {pendingSpawns.map((proposal) => {
            const decision = effectiveSpawnDecision(proposal);
            const isReuse = decision.action === "reuse_existing_model";
            const isHarness = decision.action === "use_harness_model";
            const badgeKind = isHarness ? decision.harnessKind : "eigna";
            const subChipLabel = isHarness
              ? decision.autoConnectId
                ? "Auto-connects local CLI"
                : "External harness · Ready now"
              : isReuse
                ? "$0 extra training"
                : "Own weights · Dedicated specialist";
            return (
              <View
                key={proposal.id}
                style={[
                  styles.spawnCard,
                  {
                    backgroundColor: theme.surface1,
                    borderColor: theme.lineStrong,
                  },
                ]}
              >
                <View style={styles.spawnHeader}>
                  <View style={styles.spawnIdentity}>
                    <Avatar outfitId={proposal.outfitId} size={34} />
                    <View style={styles.spawnIdentityText}>
                      <Text style={[styles.spawnName, { color: theme.ink }]}>
                        {proposal.proposedName}
                      </Text>
                      <Text style={[styles.spawnRole, { color: theme.muted }]}>
                        {proposal.proposedRole}
                      </Text>
                    </View>
                  </View>
                  <Pressable
                    onPress={() => onDismissProposal(proposal.id)}
                    style={styles.dismissBtn}
                  >
                    <Text style={[styles.dismissText, { color: theme.muted }]}>
                      ×
                    </Text>
                  </Pressable>
                </View>

                <View style={styles.spawnBadges}>
                  <View
                    style={[
                      styles.receiptPill,
                      styles.spawnBadgePill,
                      {
                        backgroundColor:
                          isReuse || isHarness ? theme.okBg : theme.infoBg,
                      },
                    ]}
                  >
                    <HarnessBrandIcon kind={badgeKind} size={14} />
                    <Text
                      style={[
                        styles.receiptText,
                        {
                          color:
                            isReuse || isHarness ? theme.okInk : theme.infoInk,
                        },
                      ]}
                    >
                      {spawnDecisionBadgeLabel(decision)}
                    </Text>
                  </View>
                  <View
                    style={[styles.receiptPill, { backgroundColor: theme.sunk }]}
                  >
                    <Text style={[styles.receiptText, { color: theme.soft }]}>
                      {subChipLabel}
                    </Text>
                  </View>
                </View>

                <Text style={[styles.spawnReason, { color: theme.soft }]}>
                  {decision.reason}
                </Text>

                <View style={styles.approvalActions}>
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => onCreateBotFromProposal(proposal.id)}
                    style={[
                      styles.approveBtn,
                      { backgroundColor: theme.accent },
                    ]}
                  >
                    <Text
                      style={[styles.approveBtnText, { color: theme.accentInk }]}
                    >
                      Create Bot
                    </Text>
                  </Pressable>
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => onSwitchProposalChoice(proposal.id)}
                    style={[
                      styles.holdBtn,
                      {
                        backgroundColor: theme.surface2,
                        borderColor: theme.lineStrong,
                      },
                    ]}
                  >
                    <Text style={[styles.holdBtnText, { color: theme.ink }]}>
                      Switch choice
                    </Text>
                  </Pressable>
                </View>
              </View>
            );
          })}

          {/* Inline approval cards directly inside the conversation */}
          {pendingApprovals.map((item) => (
            <View
              key={item.id}
              style={[
                styles.approvalCard,
                { backgroundColor: theme.warnBg, borderColor: theme.warnInk },
              ]}
            >
              <View style={styles.approvalTop}>
                <View style={styles.approvalTitleWrap}>
                  <View
                    style={[
                      styles.approvalDot,
                      { backgroundColor: theme.amberDot },
                    ]}
                  />
                  <Text style={[styles.approvalTitle, { color: theme.ink }]}>
                    {item.title}
                  </Text>
                </View>
                <View
                  style={[
                    styles.approvalBadge,
                    { backgroundColor: theme.raised },
                  ]}
                >
                  <Text
                    style={[styles.approvalBadgeText, { color: theme.warnInk }]}
                  >
                    Approval needed
                  </Text>
                </View>
              </View>

              <Text style={[styles.approvalDetail, { color: theme.soft }]}>
                {item.detail}
              </Text>

              <View style={styles.approvalActions}>
                <Pressable
                  accessibilityRole="button"
                  onPress={() => onDecideApproval(item.id, true)}
                  style={[
                    styles.approveBtn,
                    { backgroundColor: theme.accent },
                  ]}
                >
                  <Text
                    style={[styles.approveBtnText, { color: theme.accentInk }]}
                  >
                    Approve
                  </Text>
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  onPress={() => onDecideApproval(item.id, false)}
                  style={[
                    styles.holdBtn,
                    {
                      backgroundColor: theme.raised,
                      borderColor: theme.lineStrong,
                    },
                  ]}
                >
                  <Text style={[styles.holdBtnText, { color: theme.ink }]}>
                    Hold
                  </Text>
                </Pressable>
              </View>
            </View>
          ))}
        </View>
      </ScrollView>

      {/* Bottom Composer + Optional Warming Fallback */}
      <View style={styles.composerWrap}>
        {state.warmingModelId ? (
          <View
            style={[
              styles.warmingBanner,
              { backgroundColor: theme.warnBg, borderColor: theme.warnInk },
            ]}
          >
            <Text style={[styles.warmingText, { color: theme.warnInk }]}>
              Model warming up. Switch to Eigna Base now?
            </Text>
            <Pressable
              onPress={onSwitchToBaseModel}
              style={[styles.warmingBtn, { backgroundColor: theme.accent }]}
            >
              <Text style={[styles.warmingBtnText, { color: theme.accentInk }]}>
                Use {DEFAULT_EIGNA_MODEL_ID}
              </Text>
            </Pressable>
          </View>
        ) : null}

        <View style={styles.composerUtilityRow}>
          <Pressable
            accessibilityRole="button"
            onPress={() => {
              const clean = draft.trim();
              if (!clean) {
                setDraft("Create a ");
                return;
              }
              setDraft("");
              onTriggerSpawnFromText(clean);
            }}
            style={[
              styles.spawnActionChip,
              { backgroundColor: theme.surface2, borderColor: theme.line },
            ]}
          >
            <Text style={[styles.spawnActionText, { color: theme.soft }]}>
              Spawn Bot
            </Text>
          </Pressable>
        </View>

        <Composer
          value={draft}
          onChangeText={setDraft}
          onSubmit={handleSend}
          placeholder={`Message ${activeCw.name}...`}
          disabled={state.thinking}
        />
      </View>

      <ModelPickerSheet
        visible={pickerOpen}
        state={state}
        coworkerId={activeCw.id}
        conversationId={activeConvId}
        onClose={onClosePicker}
        onSelectChoice={(choice) => onSelectModelChoice(activeConvId, choice)}
        onSelectReasoningEffort={(effort) =>
          onSelectReasoningEffort(activeCw.id, effort)
        }
        onOpenHarnesses={onOpenHarnesses}
      />
    </KeyboardAvoidingView>
  );
};

const styles = StyleSheet.create({
  screen: {
    flex: 1,
  },
  threadScroll: {
    flex: 1,
  },
  threadContent: {
    paddingHorizontal: 16,
    paddingTop: 18,
    paddingBottom: 24,
    gap: 18,
    maxWidth: 640,
    width: "100%",
    alignSelf: "center",
  },
  introRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 12,
  },
  introText: {
    flex: 1,
    minWidth: 0,
    gap: 2,
  },
  introName: {
    fontFamily: FONTS.semibold,
    fontSize: 17,
  },
  introSummary: {
    fontFamily: FONTS.regular,
    fontSize: 13,
    lineHeight: 18,
  },
  messagesWrap: {
    gap: 16,
  },
  userRow: {
    width: "100%",
    alignItems: "flex-end",
  },
  userBubble: {
    maxWidth: "84%",
    paddingHorizontal: 14,
    paddingVertical: 11,
    borderRadius: RADII.lg,
  },
  messageText: {
    fontFamily: FONTS.regular,
    fontSize: 14,
    lineHeight: 20,
  },
  assistantBlock: {
    gap: 8,
  },
  metaRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  receiptPill: {
    paddingHorizontal: 10,
    paddingVertical: 3,
    borderRadius: 999,
  },
  receiptText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  timestamp: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  assistantText: {
    fontFamily: FONTS.regular,
    fontSize: 14.5,
    lineHeight: 22,
  },
  thinkingWrap: {
    gap: 6,
    alignItems: "flex-start",
  },
  thinkingToggle: {
    paddingHorizontal: 10,
    paddingVertical: 4,
    borderRadius: RADII.sm,
    borderWidth: 1,
  },
  thinkingToggleText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  thinkingTraceBox: {
    width: "100%",
    paddingHorizontal: 12,
    paddingVertical: 9,
    borderRadius: RADII.sm,
    borderLeftWidth: 2,
  },
  thinkingTraceText: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 18,
  },
  msgActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  msgActionBtn: {
    paddingHorizontal: 8,
    paddingVertical: 4,
    borderRadius: 6,
  },
  msgActionText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  thinkingCard: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 14,
    paddingVertical: 11,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  thinkingLabel: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  thinkingEngine: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  approvalCard: {
    padding: 14,
    borderRadius: RADII.lg,
    borderWidth: 1,
    gap: 9,
  },
  approvalTop: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
    flexWrap: "wrap",
  },
  approvalTitleWrap: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    flexShrink: 1,
  },
  approvalDot: {
    width: 8,
    height: 8,
    borderRadius: 4,
  },
  approvalTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 14,
  },
  approvalBadge: {
    paddingHorizontal: 9,
    paddingVertical: 3,
    borderRadius: 999,
  },
  approvalBadgeText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  approvalDetail: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
  },
  approvalActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    paddingTop: 2,
  },
  approveBtn: {
    paddingHorizontal: 16,
    paddingVertical: 8,
    borderRadius: 999,
  },
  approveBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  holdBtn: {
    paddingHorizontal: 16,
    paddingVertical: 8,
    borderRadius: 999,
    borderWidth: 1,
  },
  holdBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  composerWrap: {
    paddingHorizontal: 14,
    paddingTop: 8,
    paddingBottom: 14,
    gap: 8,
    maxWidth: 640,
    width: "100%",
    alignSelf: "center",
  },
  warmingBanner: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    paddingHorizontal: 12,
    paddingVertical: 9,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  warmingText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
    flex: 1,
  },
  warmingBtn: {
    paddingHorizontal: 11,
    paddingVertical: 6,
    borderRadius: 999,
  },
  warmingBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  introNameRow: {
    flexDirection: "row",
    alignItems: "center",
    flexWrap: "wrap",
    gap: 8,
  },
  routingPill: {
    paddingHorizontal: 9,
    paddingVertical: 2,
    borderRadius: 999,
    borderWidth: 1,
  },
  routingPillText: {
    fontFamily: FONTS.medium,
    fontSize: 11,
  },
  spawnCard: {
    padding: 14,
    borderRadius: RADII.lg,
    borderWidth: 1,
    gap: 10,
  },
  spawnHeader: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
  },
  spawnIdentity: {
    flexDirection: "row",
    alignItems: "center",
    gap: 10,
    flex: 1,
    minWidth: 0,
  },
  spawnIdentityText: {
    flex: 1,
    minWidth: 0,
  },
  spawnName: {
    fontFamily: FONTS.semibold,
    fontSize: 14,
  },
  spawnRole: {
    fontFamily: FONTS.regular,
    fontSize: 12,
  },
  dismissBtn: {
    paddingHorizontal: 6,
    paddingVertical: 2,
  },
  dismissText: {
    fontFamily: FONTS.medium,
    fontSize: 16,
  },
  spawnBadges: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 6,
  },
  spawnBadgePill: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
  },
  spawnReason: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
  },
  composerUtilityRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  spawnActionChip: {
    paddingHorizontal: 11,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
  },
  spawnActionText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
});
