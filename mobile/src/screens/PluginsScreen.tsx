import React, { useState } from "react";
import {
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import { PluginBrandIcon } from "../components/PluginBrandIcon";
import { AppState } from "../lib/appState";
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
  onSetCategoryFilter: (cat: string) => void;
  onLoadMore: () => void;
  onTestMarketsMcp: (url: string) => void;
}

/**
 * Plugins directory with real company brand SVG icons for all 13 bundled services.
 */
export const PluginsScreen: React.FC<PluginsScreenProps> = ({
  state,
  embedded = false,
  onTogglePlugin,
  onSetCategoryFilter,
  onLoadMore,
  onTestMarketsMcp,
}) => {
  const { theme } = useTheme();
  const [marketsUrl, setMarketsUrl] = useState("http://127.0.0.1:8765/mcp");

  const filtered = state.plugins.filter((p) => {
    if (!state.pluginCategoryFilter) return true;
    return p.category === state.pluginCategoryFilter;
  });
  const connectedCount = state.plugins.filter((p) => Boolean(p.connected)).length;
  const totalCount = state.plugins.length;
  const hasMore = false;
  void onLoadMore;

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

      {/* Markets MCP featured card with Eigna SVG mark */}
      <View
        style={[
          styles.featuredCard,
          { backgroundColor: theme.surface, borderColor: theme.lineStrong },
        ]}
      >
        <View style={styles.rowTop}>
          <View style={styles.rowLeft}>
            <PluginBrandIcon slug="eigna" name="Markets MCP" size={38} />
            <View style={styles.rowCopy}>
              <Text style={[styles.pluginName, { color: theme.ink }]}>
                Markets MCP
              </Text>
              <Text style={[styles.pluginDesc, { color: theme.soft }]}>
                Forecasts, risk checks, and trade drafts.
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
              { backgroundColor: theme.surface, borderColor: theme.line },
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
                </View>
                <Text
                  numberOfLines={2}
                  style={[styles.pluginDesc, { color: theme.soft }]}
                >
                  {app.description}
                </Text>
              </View>
            </View>

            <Pressable
              accessibilityRole="button"
              onPress={() => onTogglePlugin(app.slug)}
              style={[
                styles.togglePill,
                {
                  backgroundColor: app.connected ? theme.okBg : theme.sunk,
                  borderColor: app.connected ? theme.okInk : theme.lineStrong,
                },
              ]}
            >
              <Text
                style={[
                  styles.toggleText,
                  { color: app.connected ? theme.okInk : theme.soft },
                ]}
              >
                {app.connected
                  ? `Connected · ${app.toolCount ?? 1} ${
                      (app.toolCount ?? 1) === 1 ? "tool" : "tools"
                    }`
                  : "Configure on Desktop"}
              </Text>
            </Pressable>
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
    height: 36,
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
});
