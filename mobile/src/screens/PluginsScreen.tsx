import React, { useState } from "react";
import {
  ActivityIndicator,
  Modal,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import { PluginBrandIcon } from "../components/PluginBrandIcon";
import { AppState, PluginApp } from "../lib/appState";
import {
  oauthProviderCtaLabel,
  oauthProviderDisplay,
  PluginOAuthNotConfiguredError,
} from "../lib/gatewayApi";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

const FILTER_CHIPS: ReadonlyArray<{ label: string; value: string }> = [
  { label: "All", value: "" },
  { label: "Communication", value: "communication" },
  { label: "Developer", value: "developer" },
  { label: "Finance", value: "finance" },
];

interface PluginsScreenProps {
  state: AppState;
  embedded?: boolean;
  onTogglePlugin: (slug: string) => void;
  onConnectPluginOAuth?: (slug: string) => Promise<void>;
  onConnectPluginManual?: (slug: string, manualValue: string) => Promise<void>;
  onDisconnectPlugin?: (slug: string) => void;
  onSetCategoryFilter: (cat: string) => void;
  onLoadMore: () => void;
  onTestMarketsMcp: (url: string) => void;
}

/**
 * Plugins directory with 1-click browser OAuth connect for Gmail, GitHub, Slack, Linear,
 * and Stripe, plus a discreet collapsed Advanced manual fallback.
 */
export const PluginsScreen: React.FC<PluginsScreenProps> = ({
  state,
  embedded = false,
  onTogglePlugin,
  onConnectPluginOAuth,
  onConnectPluginManual,
  onDisconnectPlugin,
  onSetCategoryFilter,
  onLoadMore,
  onTestMarketsMcp,
}) => {
  const { theme } = useTheme();
  const [marketsUrl, setMarketsUrl] = useState("http://127.0.0.1:8765/mcp");
  const [connectModalPlugin, setConnectModalPlugin] = useState<PluginApp | null>(null);
  const [connecting, setConnecting] = useState(false);
  const [connectError, setConnectError] = useState<string | null>(null);
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const [manualInput, setManualInput] = useState("");

  const filtered = state.plugins.filter((p) => {
    if (!state.pluginCategoryFilter) return true;
    return p.category === state.pluginCategoryFilter;
  });
  const connectedCount = state.plugins.filter((p) => Boolean(p.connected)).length;
  const totalCount = state.plugins.length;
  const hasMore = false;
  void onLoadMore;

  const openConnectModal = (plugin: PluginApp) => {
    setConnectModalPlugin(plugin);
    setConnecting(false);
    setConnectError(null);
    setAdvancedOpen(false);
    setManualInput("");
  };

  const closeConnectModal = () => {
    setConnectModalPlugin(null);
    setConnecting(false);
    setConnectError(null);
    setAdvancedOpen(false);
    setManualInput("");
  };

  const handleOneClickOAuth = async () => {
    if (!connectModalPlugin || connecting) return;
    if (!onConnectPluginOAuth) {
      setAdvancedOpen(true);
      setConnectError("Sign in with your Eigna account first to connect plugins.");
      return;
    }
    setConnecting(true);
    setConnectError(null);
    try {
      await onConnectPluginOAuth(connectModalPlugin.slug);
      closeConnectModal();
    } catch (err) {
      if (err instanceof PluginOAuthNotConfiguredError) {
        setAdvancedOpen(true);
        setConnectError(err.message);
      } else {
        setConnectError(
          err instanceof Error ? err.message : "Could not complete browser sign-in."
        );
      }
    } finally {
      setConnecting(false);
    }
  };

  const handleManualConnect = async () => {
    if (!connectModalPlugin || connecting) return;
    const trimmed = manualInput.trim();
    if (!trimmed) {
      setConnectError("Paste a token or Client ID first.");
      return;
    }
    setConnecting(true);
    setConnectError(null);
    try {
      await onConnectPluginManual?.(connectModalPlugin.slug, trimmed);
      closeConnectModal();
    } catch (err) {
      setConnectError(
        err instanceof Error ? err.message : "Could not connect manually."
      );
    } finally {
      setConnecting(false);
    }
  };

  const body = (
    <>
      <View style={styles.headerBlock}>
        <Text
          style={[
            embedded ? styles.embeddedTitle : styles.title,
            { color: theme.ink },
          ]}
        >
          Plugins
        </Text>
        <Text style={[styles.subtitle, { color: theme.soft }]}>
          {totalCount} built-in · {connectedCount} connected
        </Text>
      </View>

      {/* Edel Markets MCP featured card with Eigna SVG mark */}
      <View
        style={[
          styles.featuredCard,
          { backgroundColor: theme.surface, borderColor: theme.lineStrong },
        ]}
      >
        <View style={styles.rowTop}>
          <View style={styles.rowLeft}>
            <PluginBrandIcon slug="eigna" name="Edel Markets MCP" size={38} />
            <View style={styles.rowCopy}>
              <View style={styles.nameRow}>
                <Text style={[styles.pluginName, { color: theme.ink }]}>
                  Edel Markets MCP
                </Text>
                <View style={[styles.statusBadge, { backgroundColor: theme.infoBg }]}>
                  <Text style={[styles.statusBadgeText, { color: theme.infoInk }]}>
                    Finance & Trading
                  </Text>
                </View>
              </View>
              <Text style={[styles.pluginDesc, { color: theme.soft }]}>
                Finance & Trading MCP for forecasts, risk checks, and gated trade drafts.
              </Text>
            </View>
          </View>
          <View style={[styles.statusBadge, { backgroundColor: theme.okBg }]}>
            <Text style={[styles.statusBadgeText, { color: theme.okInk }]}>
              Ready
            </Text>
          </View>
        </View>
        <View style={styles.endpointRow}>
          <TextInput
            value={marketsUrl}
            onChangeText={setMarketsUrl}
            placeholder="http://127.0.0.1:8765/mcp"
            placeholderTextColor={theme.muted}
            style={[
              styles.endpointInput,
              {
                backgroundColor: theme.sunk,
                borderColor: theme.line,
                color: theme.ink,
              },
            ]}
          />
          <Pressable
            onPress={() => onTestMarketsMcp(marketsUrl)}
            style={[styles.testBtn, { backgroundColor: theme.accent }]}
          >
            <Text style={[styles.testBtnText, { color: theme.accentInk }]}>
              Test
            </Text>
          </Pressable>
        </View>
      </View>

      {/* Category filters */}
      <View style={styles.filterRow}>
        {FILTER_CHIPS.map((chip) => {
          const active = state.pluginCategoryFilter === chip.value;
          return (
            <Pressable
              key={chip.label}
              onPress={() => onSetCategoryFilter(chip.value)}
              style={[
                styles.filterPill,
                {
                  backgroundColor: active ? theme.accent : theme.sunk,
                  borderColor: active ? theme.accent : theme.line,
                },
              ]}
            >
              <Text
                style={[
                  styles.filterText,
                  { color: active ? theme.accentInk : theme.soft },
                ]}
              >
                {chip.label}
              </Text>
            </Pressable>
          );
        })}
      </View>

      {/* Plugin cards */}
      <View style={styles.list}>
        {filtered.map((app) => (
          <View
            key={app.slug}
            style={[
              styles.pluginCard,
              {
                backgroundColor: theme.surface,
                borderColor: app.connected ? theme.lineStrong : theme.line,
              },
            ]}
          >
            <View style={styles.rowLeft}>
              <PluginBrandIcon slug={app.slug} name={app.name} size={38} />
              <View style={styles.rowCopy}>
                <View style={styles.nameRow}>
                  <Text style={[styles.pluginName, { color: theme.ink }]}>
                    {app.name}
                  </Text>
                  <View
                    style={[styles.catBadge, { backgroundColor: theme.sunk }]}
                  >
                    <Text style={[styles.catText, { color: theme.soft }]}>
                      {app.category}
                    </Text>
                  </View>
                  {app.connected ? (
                    <View
                      style={[
                        styles.catBadge,
                        {
                          backgroundColor: app.enabled ? theme.okBg : theme.sunk,
                        },
                      ]}
                    >
                      <Text
                        style={[
                          styles.catText,
                          {
                            color: app.enabled ? theme.okInk : theme.muted,
                            fontFamily: FONTS.medium,
                          },
                        ]}
                      >
                        {app.enabled ? "Connected" : "Paused"}
                      </Text>
                    </View>
                  ) : null}
                </View>
                <Text
                  numberOfLines={2}
                  style={[styles.pluginDesc, { color: theme.soft }]}
                >
                  {app.description}
                </Text>
                {app.connected && app.accountLabel ? (
                  <Text style={[styles.accountMeta, { color: theme.muted }]}>
                    Signed in as {app.accountLabel}
                  </Text>
                ) : null}
              </View>
            </View>

            {app.connected ? (
              <View style={styles.connectedActions}>
                <Pressable
                  accessibilityRole="button"
                  onPress={() => onTogglePlugin(app.slug)}
                  style={[
                    styles.togglePill,
                    {
                      backgroundColor: app.enabled ? theme.okBg : theme.sunk,
                      borderColor: app.enabled ? theme.okInk : theme.lineStrong,
                    },
                  ]}
                >
                  <Text
                    style={[
                      styles.toggleText,
                      { color: app.enabled ? theme.okInk : theme.soft },
                    ]}
                  >
                    {app.enabled ? "Disable" : "Enable"}
                  </Text>
                </Pressable>
                {onDisconnectPlugin ? (
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => onDisconnectPlugin(app.slug)}
                    style={[
                      styles.togglePill,
                      {
                        backgroundColor: theme.dangerBg,
                        borderColor: theme.dangerBg,
                      },
                    ]}
                  >
                    <Text style={[styles.toggleText, { color: theme.dangerInk }]}>
                      Disconnect
                    </Text>
                  </Pressable>
                ) : null}
              </View>
            ) : (
              <Pressable
                accessibilityRole="button"
                onPress={() => openConnectModal(app)}
                style={[
                  styles.togglePill,
                  {
                    backgroundColor: theme.accent,
                    borderColor: theme.accent,
                  },
                ]}
              >
                <Text style={[styles.toggleText, { color: theme.accentInk }]}>
                  Connect
                </Text>
              </Pressable>
            )}
          </View>
        ))}
      </View>

      {hasMore ? (
        <Pressable
          onPress={onLoadMore}
          style={[
            styles.loadMoreBtn,
            { backgroundColor: theme.surface, borderColor: theme.lineStrong },
          ]}
        >
          <Text style={[styles.loadMoreText, { color: theme.ink }]}>
            Load more plugins
          </Text>
        </Pressable>
      ) : null}

      {/* 1-Click Browser OAuth Connect Modal */}
      <Modal
        visible={Boolean(connectModalPlugin)}
        transparent
        animationType="fade"
        onRequestClose={closeConnectModal}
      >
        <View style={[styles.modalBackdrop, { backgroundColor: theme.backdrop }]}>
          <Pressable
            style={StyleSheet.absoluteFill}
            onPress={closeConnectModal}
          />
          {connectModalPlugin ? (
            <View
              style={[
                styles.modalCard,
                {
                  backgroundColor: theme.surface,
                  borderColor: theme.lineStrong,
                },
              ]}
            >
              <View style={styles.rowTop}>
                <View style={styles.rowLeft}>
                  <PluginBrandIcon
                    slug={connectModalPlugin.slug}
                    name={connectModalPlugin.name}
                    size={40}
                  />
                  <View style={styles.rowCopy}>
                    <Text style={[styles.modalTitle, { color: theme.ink }]}>
                      Connect {connectModalPlugin.name}
                    </Text>
                    <Text style={[styles.pluginDesc, { color: theme.soft }]}>
                      Browser sign-in · Sealed in PQ Vault
                    </Text>
                  </View>
                </View>
                <Pressable
                  accessibilityRole="button"
                  onPress={closeConnectModal}
                  style={[styles.closePill, { backgroundColor: theme.sunk }]}
                >
                  <Text style={[styles.catText, { color: theme.soft }]}>
                    Close
                  </Text>
                </Pressable>
              </View>

              {connectModalPlugin.slug === "gmail" ? (
                <View
                  style={[
                    styles.infoBanner,
                    { backgroundColor: theme.okBg, borderColor: theme.line },
                  ]}
                >
                  <Text style={[styles.infoBannerText, { color: theme.okInk }]}>
                    Safe scopes: read inbox and create drafts. Sending always asks for your explicit approval.
                  </Text>
                </View>
              ) : null}

              <Pressable
                accessibilityRole="button"
                disabled={connecting}
                onPress={() => {
                  void handleOneClickOAuth();
                }}
                style={[
                  styles.oauthCtaBtn,
                  {
                    backgroundColor: theme.accent,
                    opacity: connecting ? 0.75 : 1,
                  },
                ]}
              >
                {connecting ? (
                  <ActivityIndicator color={theme.accentInk} size="small" />
                ) : null}
                <Text
                  style={[styles.oauthCtaText, { color: theme.accentInk }]}
                >
                  {connecting
                    ? `Waiting for ${oauthProviderDisplay(connectModalPlugin.slug)} sign-in...`
                    : oauthProviderCtaLabel(connectModalPlugin.slug)}
                </Text>
              </Pressable>

              <Text style={[styles.oauthCaption, { color: theme.muted }]}>
                Opens your browser to sign in securely. Credentials are sealed in your PQ Vault.
              </Text>

              {connectError ? (
                <View
                  style={[
                    styles.infoBanner,
                    { backgroundColor: theme.dangerBg, borderColor: theme.dangerBg },
                  ]}
                >
                  <Text style={[styles.infoBannerText, { color: theme.dangerInk }]}>
                    {connectError}
                  </Text>
                </View>
              ) : null}

              <View
                style={[
                  styles.advancedSection,
                  { borderTopColor: theme.hairlineSubtle },
                ]}
              >
                <Pressable
                  accessibilityRole="button"
                  onPress={() => setAdvancedOpen((prev) => !prev)}
                  style={styles.advancedToggle}
                >
                  <Text style={[styles.advancedToggleText, { color: theme.muted }]}>
                    {advancedOpen
                      ? "Advanced: connect manually ▴"
                      : "Advanced: connect manually ▾"}
                  </Text>
                </Pressable>

                {advancedOpen ? (
                  <View
                    style={[
                      styles.advancedCard,
                      {
                        backgroundColor: theme.surface2,
                        borderColor: theme.line,
                      },
                    ]}
                  >
                    <Text style={[styles.catText, { color: theme.ink }]}>
                      {connectModalPlugin.slug === "gmail"
                        ? "Custom Google OAuth Client ID"
                        : `${connectModalPlugin.name} API Token`}
                    </Text>
                    <TextInput
                      value={manualInput}
                      onChangeText={setManualInput}
                      secureTextEntry={connectModalPlugin.slug !== "gmail"}
                      autoCapitalize="none"
                      autoCorrect={false}
                      placeholder={
                        connectModalPlugin.slug === "gmail"
                          ? "123456.apps.googleusercontent.com"
                          : "Paste API token"
                      }
                      placeholderTextColor={theme.muted}
                      style={[
                        styles.endpointInput,
                        {
                          backgroundColor: theme.canvas,
                          borderColor: theme.line,
                          color: theme.ink,
                        },
                      ]}
                    />
                    <Pressable
                      accessibilityRole="button"
                      disabled={connecting}
                      onPress={() => {
                        void handleManualConnect();
                      }}
                      style={[
                        styles.manualBtn,
                        {
                          backgroundColor: theme.sunk,
                          borderColor: theme.lineStrong,
                        },
                      ]}
                    >
                      <Text style={[styles.toggleText, { color: theme.ink }]}>
                        Connect manually
                      </Text>
                    </Pressable>
                  </View>
                ) : null}
              </View>
            </View>
          ) : null}
        </View>
      </Modal>
    </>
  );

  if (embedded) {
    return <View style={styles.embeddedWrap}>{body}</View>;
  }

  return (
    <ScrollView
      style={[styles.screen, { backgroundColor: theme.canvas }]}
      contentContainerStyle={styles.content}
      showsVerticalScrollIndicator={false}
    >
      {body}
    </ScrollView>
  );
};

const styles = StyleSheet.create({
  screen: {
    flex: 1,
  },
  embeddedWrap: {
    gap: 14,
  },
  content: {
    paddingHorizontal: 18,
    paddingTop: 18,
    paddingBottom: 34,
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
  embeddedTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 16,
  },
  subtitle: {
    fontFamily: FONTS.regular,
    fontSize: 13,
  },
  featuredCard: {
    borderRadius: RADII.lg,
    borderWidth: 1,
    padding: 14,
    gap: 11,
  },
  rowTop: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
  },
  rowLeft: {
    flexDirection: "row",
    alignItems: "center",
    gap: 11,
    flex: 1,
    minWidth: 0,
  },
  rowCopy: {
    flex: 1,
    minWidth: 0,
    gap: 2,
  },
  nameRow: {
    flexDirection: "row",
    alignItems: "center",
    flexWrap: "wrap",
    gap: 6,
  },
  pluginName: {
    fontFamily: FONTS.semibold,
    fontSize: 14,
  },
  catBadge: {
    paddingHorizontal: 8,
    paddingVertical: 1.5,
    borderRadius: 999,
  },
  catText: {
    fontFamily: FONTS.regular,
    fontSize: 11,
  },
  pluginDesc: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 17,
  },
  accountMeta: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  statusBadge: {
    paddingHorizontal: 9,
    paddingVertical: 3,
    borderRadius: 999,
    flexShrink: 0,
  },
  statusBadgeText: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  endpointRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  endpointInput: {
    flex: 1,
    height: 38,
    borderRadius: 9,
    borderWidth: 1,
    paddingHorizontal: 10,
    fontFamily: FONTS.regular,
    fontSize: 12.5,
  },
  testBtn: {
    paddingHorizontal: 14,
    paddingVertical: 8,
    borderRadius: 999,
  },
  testBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  filterRow: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 7,
  },
  filterPill: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  filterText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  list: {
    gap: 8,
  },
  pluginCard: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 10,
    padding: 13,
    borderRadius: RADII.lg,
    borderWidth: 1,
  },
  connectedActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    flexShrink: 0,
  },
  togglePill: {
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
    flexShrink: 0,
  },
  toggleText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  loadMoreBtn: {
    alignSelf: "center",
    paddingHorizontal: 18,
    paddingVertical: 9,
    borderRadius: 999,
    borderWidth: 1,
  },
  loadMoreText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  modalBackdrop: {
    flex: 1,
    alignItems: "center",
    justifyContent: "center",
    padding: 20,
  },
  modalCard: {
    width: "100%",
    maxWidth: 440,
    borderRadius: 18,
    borderWidth: 1,
    padding: 18,
    gap: 14,
  },
  modalTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 16,
  },
  closePill: {
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: 999,
  },
  infoBanner: {
    borderRadius: 10,
    borderWidth: 1,
    paddingHorizontal: 12,
    paddingVertical: 9,
  },
  infoBannerText: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 16.5,
  },
  oauthCtaBtn: {
    width: "100%",
    paddingVertical: 12,
    paddingHorizontal: 16,
    borderRadius: 12,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
    gap: 8,
  },
  oauthCtaText: {
    fontFamily: FONTS.semibold,
    fontSize: 14,
  },
  oauthCaption: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    lineHeight: 17,
    textAlign: "center",
  },
  advancedSection: {
    borderTopWidth: 1,
    paddingTop: 10,
    gap: 10,
  },
  advancedToggle: {
    paddingVertical: 4,
  },
  advancedToggleText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  advancedCard: {
    borderRadius: 12,
    borderWidth: 1,
    padding: 12,
    gap: 8,
  },
  manualBtn: {
    alignSelf: "flex-end",
    paddingHorizontal: 14,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
  },
});
