import React from "react";
import {
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { Avatar } from "./Avatar";
import { HarnessAvatarBadge } from "./HarnessBrandIcon";
import {
  AppRoute,
  AppState,
  DRAWER_NAV_ITEMS,
  effectiveModelLabelForConversation,
  onlineDeviceCount,
  pendingApprovalsForConversation,
  profileLabelForState,
  resolvedHarnessKindForConversation,
} from "../lib/appState";
import { effectiveDeviceName } from "../lib/devices";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface DrawerProps {
  state: AppState;
  onClose: () => void;
  onNavigate: (route: AppRoute) => void;
  onOpenDevices: () => void;
  onSelectConversation: (conversationId: string) => void;
  onNewConversation: () => void;
  onSearchChange: (q: string) => void;
  onToggleCompanySwitcher: () => void;
  onToggleUserMenu: () => void;
  onSwitchOrg: (orgSlug: string) => void;
  onSignOut: () => void;
  onToggleTheme: () => void;
}

/**
 * Slide-out mobile drawer matching the desktop GPUI left sidebar 1:1.
 * Unread replies show a blue dot; pending approvals show an amber dot + count.
 * Approvals live directly inside each conversation thread.
 */
export const Drawer: React.FC<DrawerProps> = ({
  state,
  onClose,
  onNavigate,
  onOpenDevices,
  onSelectConversation,
  onNewConversation,
  onSearchChange,
  onToggleCompanySwitcher,
  onToggleUserMenu,
  onSwitchOrg,
  onSignOut,
  onToggleTheme,
}) => {
  const { theme } = useTheme();
  const insets = useSafeAreaInsets();

  if (!state.drawerOpen) return null;

  const query = state.searchQuery.trim().toLowerCase();
  const filteredConvs = state.conversations.filter((conv) => {
    if (!query) return true;
    const cw = state.coworkers.find((c) => c.id === conv.coworkerId);
    return (
      conv.title.toLowerCase().includes(query) ||
      conv.preview.toLowerCase().includes(query) ||
      (cw?.name.toLowerCase().includes(query) ?? false)
    );
  });

  const profile = profileLabelForState(state);
  const memberships = state.account?.memberships ?? [];
  const canSwitchOrg = memberships.length > 1;
  const activeOrgName = state.account?.orgName ?? "Workspace";

  return (
    <View style={styles.overlayRoot}>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel="Close navigation drawer"
        style={[styles.backdrop, { backgroundColor: theme.backdrop }]}
        onPress={onClose}
      />
      <View
        style={[
          styles.drawerPanel,
          {
            backgroundColor: theme.rail,
            borderRightColor: theme.line,
            paddingTop: Math.max(insets.top + 10, 16),
            paddingBottom: Math.max(insets.bottom + 12, 16),
          },
        ]}
      >
        {/* Brand header + unmistakable New chat action */}
        <View style={styles.headerRow}>
          <Pressable
            onPress={() => onNavigate("home")}
            style={styles.brandBtn}
          >
            <Text style={[styles.brandTitle, { color: theme.ink }]}>
              Eigna Bots
            </Text>
          </Pressable>
          <View style={styles.headerActions}>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="New chat"
              onPress={onNewConversation}
              style={[
                styles.newChatPill,
                { backgroundColor: theme.surface, borderColor: theme.line },
              ]}
            >
              <Text style={[styles.newChatText, { color: theme.ink }]}>
                New chat
              </Text>
            </Pressable>
            <Pressable
              accessibilityLabel="Close menu"
              onPress={onClose}
              style={[styles.iconBtn, { backgroundColor: theme.surface, borderColor: theme.line }]}
            >
              <Text style={[styles.iconBtnText, { color: theme.soft }]}>×</Text>
            </Pressable>
          </View>
        </View>

        {/* Search input */}
        <View
          style={[
            styles.searchBox,
            { backgroundColor: theme.surface, borderColor: theme.line },
          ]}
        >
          <TextInput
            value={state.searchQuery}
            onChangeText={onSearchChange}
            placeholder="Search"
            placeholderTextColor={theme.muted}
            style={[styles.searchInput, { color: theme.ink }]}
          />
          {state.searchQuery.length > 0 ? (
            <Pressable onPress={() => onSearchChange("")}>
              <Text style={[styles.clearText, { color: theme.soft }]}>×</Text>
            </Pressable>
          ) : null}
        </View>

        {/* Scrollable Conversations + Navigation */}
        <ScrollView
          style={styles.scrollArea}
          contentContainerStyle={styles.scrollContent}
          showsVerticalScrollIndicator={false}
        >
          {/* Conversations with blue unread dot & amber approval count */}
          <View style={styles.convList}>
            {filteredConvs.length === 0 ? (
              <Text style={[styles.emptyChats, { color: theme.muted }]}>
                No chats
              </Text>
            ) : (
              filteredConvs.map((conv) => {
                const cw = state.coworkers.find((c) => c.id === conv.coworkerId);
                const selected =
                  state.route === "chat" && state.selectedConversationId === conv.id;
                const pendingCount = pendingApprovalsForConversation(
                  state,
                  conv.id
                ).length;
                const harnessKind = resolvedHarnessKindForConversation(
                  state,
                  conv.id
                );
                const activeModel = effectiveModelLabelForConversation(
                  state,
                  conv.id
                );

                return (
                  <Pressable
                    key={conv.id}
                    onPress={() => onSelectConversation(conv.id)}
                    style={[
                      styles.convRow,
                      selected
                        ? { backgroundColor: theme.surface, borderColor: theme.line }
                        : { backgroundColor: "transparent", borderColor: "transparent" },
                    ]}
                  >
                    <View style={styles.avatarWrap}>
                      <Avatar outfitId={cw?.outfitId ?? "b01"} size={34} />
                      <HarnessAvatarBadge
                        kind={harnessKind}
                        ringColor={selected ? theme.surface : theme.rail}
                      />
                    </View>
                    <View style={styles.convBody}>
                      <View style={styles.convMetaRow}>
                        <Text
                          numberOfLines={1}
                          style={[styles.convCwName, { color: theme.soft }]}
                        >
                          {cw?.name ?? "Bot"}
                        </Text>
                        <View style={styles.convRightMeta}>
                          {pendingCount > 0 ? (
                            <View
                              style={[
                                styles.amberBadge,
                                { backgroundColor: theme.warnBg },
                              ]}
                            >
                              <View
                                style={[
                                  styles.dotSmall,
                                  { backgroundColor: theme.amberDot },
                                ]}
                              />
                              <Text
                                style={[
                                  styles.amberBadgeText,
                                  { color: theme.warnInk },
                                ]}
                              >
                                {pendingCount}
                              </Text>
                            </View>
                          ) : conv.hasUnread ? (
                            <View
                              style={[
                                styles.unreadDot,
                                { backgroundColor: theme.unreadDot },
                              ]}
                            />
                          ) : null}
                          <Text style={[styles.convTime, { color: theme.muted }]}>
                            {conv.updatedAt}
                          </Text>
                        </View>
                      </View>
                      <Text
                        numberOfLines={1}
                        style={[
                          styles.convTitle,
                          {
                            color: theme.ink,
                            fontFamily:
                              conv.hasUnread || pendingCount > 0
                                ? FONTS.semibold
                                : FONTS.medium,
                          },
                        ]}
                      >
                        {conv.title}
                      </Text>
                      <Text
                        numberOfLines={1}
                        style={[styles.convModel, { color: theme.muted }]}
                      >
                        {activeModel}
                      </Text>
                    </View>
                  </Pressable>
                );
              })
            )}
          </View>

          <View style={[styles.divider, { backgroundColor: theme.line }]} />

          {/* Navigation links (Bots, Routines, Models) */}
          <View style={styles.navList}>
            {DRAWER_NAV_ITEMS.map((item) => {
              const active = state.route === item.route;
              let badge: string | null = null;
              if (item.route === "routines" && state.routines.length > 0) {
                badge = String(state.routines.length);
              } else if (item.route === "models" && state.models.length > 0) {
                badge = String(state.models.length);
              }

              return (
                <Pressable
                  key={item.route}
                  onPress={() => onNavigate(item.route)}
                  style={[
                    styles.navRow,
                    active
                      ? { backgroundColor: theme.raised, borderColor: theme.line }
                      : { backgroundColor: "transparent", borderColor: "transparent" },
                  ]}
                >
                  <Text
                    style={[
                      styles.navLabel,
                      {
                        color: active ? theme.ink : theme.soft,
                        fontFamily: active ? FONTS.medium : FONTS.regular,
                      },
                    ]}
                  >
                    {item.label}
                  </Text>
                  {badge ? (
                    <Text style={[styles.navBadge, { color: theme.muted }]}>
                      {badge}
                    </Text>
                  ) : null}
                </Pressable>
              );
            })}
          </View>
        </ScrollView>

        {/* Bottom footer: Org switcher + upward User dropdown (Settings, Theme, Sign out) */}
        <View style={styles.footer}>
          {/* Company switcher */}
          {state.account ? (
            <View style={styles.companyBlock}>
              <Pressable
                onPress={canSwitchOrg ? onToggleCompanySwitcher : undefined}
                style={[
                  styles.companyPill,
                  {
                    backgroundColor: theme.surface,
                    borderColor: state.companySwitcherOpen
                      ? theme.lineStrong
                      : theme.line,
                  },
                ]}
              >
                <Text
                  numberOfLines={1}
                  style={[styles.companyName, { color: theme.ink }]}
                >
                  {activeOrgName}
                </Text>
                <Text style={[styles.companyAction, { color: theme.muted }]}>
                  {canSwitchOrg ? "Switch ▾" : "HQ"}
                </Text>
              </Pressable>

              {canSwitchOrg && state.companySwitcherOpen ? (
                <View
                  style={[
                    styles.orgMenu,
                    { backgroundColor: theme.raised, borderColor: theme.lineStrong },
                  ]}
                >
                  {memberships.map((m) => {
                    const isCur = m.orgId === state.account?.orgId;
                    return (
                      <Pressable
                        key={m.orgId}
                        onPress={() => onSwitchOrg(m.orgSlug)}
                        style={[
                          styles.orgOption,
                          isCur ? { backgroundColor: theme.okBg } : null,
                        ]}
                      >
                        <Text
                          numberOfLines={1}
                          style={[
                            styles.orgOptionText,
                            { color: isCur ? theme.okInk : theme.ink },
                          ]}
                        >
                          {m.orgDisplayName}
                        </Text>
                        {isCur ? (
                          <Text style={[styles.orgActive, { color: theme.okInk }]}>
                            Active
                          </Text>
                        ) : null}
                      </Pressable>
                    );
                  })}
                </View>
              ) : null}
            </View>
          ) : null}

          {/* Upward mini dropdown menu floating cleanly above the User row */}
          {state.userMenuOpen ? (
            <View
              style={[
                styles.userMenuCard,
                {
                  backgroundColor: theme.raised,
                  borderColor: theme.lineStrong,
                },
              ]}
            >
              <Pressable
                accessibilityRole="button"
                onPress={() => onNavigate("settings")}
                style={styles.userMenuItem}
              >
                <Text style={[styles.userMenuItemText, { color: theme.ink }]}>
                  Settings
                </Text>
              </Pressable>
              <Pressable
                accessibilityRole="button"
                onPress={onOpenDevices}
                style={styles.userMenuItem}
              >
                <View style={{ flexDirection: "row", alignItems: "center", gap: 6, flex: 1 }}>
                  <View
                    style={{
                      width: 6.5,
                      height: 6.5,
                      borderRadius: 999,
                      backgroundColor: theme.okInk,
                    }}
                  />
                  <Text
                    numberOfLines={1}
                    style={[styles.userMenuItemText, { color: theme.ink }]}
                  >
                    {`Devices · ${onlineDeviceCount(state)} online`}
                  </Text>
                </View>
                <Text
                  numberOfLines={1}
                  style={[styles.userMenuHint, { color: theme.muted, maxWidth: 92 }]}
                >
                  {effectiveDeviceName(state.currentDevice)}
                </Text>
              </Pressable>
              <Pressable
                accessibilityRole="button"
                onPress={() => {
                  onToggleTheme();
                  onToggleUserMenu();
                }}
                style={styles.userMenuItem}
              >
                <Text style={[styles.userMenuItemText, { color: theme.ink }]}>
                  {state.themeMode === "light" ? "Switch to Dark" : "Switch to Light"}
                </Text>
                <Text style={[styles.userMenuHint, { color: theme.muted }]}>
                  {state.themeMode === "light" ? "Light" : "Dark"}
                </Text>
              </Pressable>
              {state.account ? (
                <>
                  <View
                    style={[
                      styles.userMenuDivider,
                      { backgroundColor: theme.hairlineSubtle },
                    ]}
                  />
                  <Pressable
                    accessibilityRole="button"
                    onPress={onSignOut}
                    style={styles.userMenuItem}
                  >
                    <Text
                      style={[styles.userMenuItemText, { color: theme.dangerInk }]}
                    >
                      Sign out
                    </Text>
                  </Pressable>
                </>
              ) : null}
            </View>
          ) : null}

          {/* Clean full-width User row with green signed-in indicator dot + chevron */}
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Account menu"
            onPress={onToggleUserMenu}
            style={[
              styles.profileTrigger,
              state.userMenuOpen
                ? { backgroundColor: theme.surface3, borderColor: theme.line }
                : { backgroundColor: "transparent", borderColor: "transparent" },
            ]}
          >
            <View
              style={[
                styles.initialsCircle,
                {
                  backgroundColor: state.account ? theme.okBg : theme.sunk,
                  borderColor: state.account ? theme.okInk : theme.line,
                },
              ]}
            >
              <Text
                style={[
                  styles.initialsText,
                  { color: state.account ? theme.okInk : theme.soft },
                ]}
              >
                {profile.initials}
              </Text>
              {state.account ? (
                <View
                  style={[
                    styles.signedInDot,
                    {
                      backgroundColor: theme.okInk,
                      borderColor: theme.rail,
                    },
                  ]}
                />
              ) : null}
            </View>
            <View style={styles.profileTextWrap}>
              <Text
                numberOfLines={1}
                style={[styles.profileName, { color: theme.ink }]}
              >
                {profile.title}
              </Text>
              {profile.subtitle ? (
                <Text
                  numberOfLines={1}
                  style={[styles.profileSub, { color: theme.muted }]}
                >
                  {profile.subtitle}
                </Text>
              ) : null}
            </View>
            <Text style={[styles.profileChevron, { color: theme.muted }]}>
              {state.userMenuOpen ? "⌄" : "⌃"}
            </Text>
          </Pressable>
        </View>
      </View>
    </View>
  );
};

const styles = StyleSheet.create({
  overlayRoot: {
    ...StyleSheet.absoluteFillObject,
    zIndex: 40,
    flexDirection: "row",
  },
  backdrop: {
    ...StyleSheet.absoluteFillObject,
  },
  drawerPanel: {
    width: 296,
    maxWidth: "84%",
    height: "100%",
    borderRightWidth: 1,
    paddingHorizontal: 12,
    justifyContent: "space-between",
    zIndex: 41,
  },
  headerRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 6,
    marginBottom: 10,
  },
  brandBtn: {
    paddingVertical: 4,
  },
  brandTitle: {
    fontFamily: FONTS.semibold,
    fontSize: 16,
  },
  headerActions: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
  },
  newChatPill: {
    height: 30,
    paddingHorizontal: 10,
    borderRadius: 999,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  newChatText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  iconBtn: {
    width: 30,
    height: 30,
    borderRadius: 9,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  iconBtnText: {
    fontFamily: FONTS.medium,
    fontSize: 17,
    lineHeight: 20,
  },
  searchBox: {
    flexDirection: "row",
    alignItems: "center",
    paddingHorizontal: 12,
    height: 36,
    borderRadius: RADII.md,
    borderWidth: 1,
    marginBottom: 10,
  },
  searchInput: {
    flex: 1,
    fontFamily: FONTS.regular,
    fontSize: 13,
    paddingVertical: 0,
  },
  clearText: {
    fontSize: 16,
    paddingLeft: 8,
  },
  scrollArea: {
    flex: 1,
  },
  scrollContent: {
    paddingBottom: 12,
  },
  convList: {
    gap: 3,
  },
  emptyChats: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    paddingHorizontal: 10,
    paddingVertical: 10,
  },
  convRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 10,
    paddingHorizontal: 9,
    paddingVertical: 8,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  avatarWrap: {
    position: "relative",
    width: 34,
    height: 34,
    flexShrink: 0,
  },
  convBody: {
    flex: 1,
    minWidth: 0,
    gap: 1,
  },
  convModel: {
    fontFamily: FONTS.regular,
    fontSize: 10.5,
  },
  convMetaRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 6,
  },
  convCwName: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
    flex: 1,
    minWidth: 0,
  },
  convRightMeta: {
    flexDirection: "row",
    alignItems: "center",
    gap: 5,
    flexShrink: 0,
  },
  unreadDot: {
    width: 8,
    height: 8,
    borderRadius: 4,
  },
  dotSmall: {
    width: 6,
    height: 6,
    borderRadius: 3,
  },
  amberBadge: {
    flexDirection: "row",
    alignItems: "center",
    gap: 4,
    paddingHorizontal: 6,
    paddingVertical: 1.5,
    borderRadius: 999,
  },
  amberBadgeText: {
    fontFamily: FONTS.semibold,
    fontSize: 10.5,
  },
  convTime: {
    fontFamily: FONTS.regular,
    fontSize: 11,
  },
  convTitle: {
    fontSize: 12.5,
  },
  divider: {
    height: 1,
    marginVertical: 10,
  },
  navList: {
    gap: 2,
  },
  navRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 11,
    paddingVertical: 8,
    borderRadius: 9,
    borderWidth: 1,
  },
  navLabel: {
    fontSize: 13.5,
  },
  navBadge: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  footer: {
    gap: 8,
    paddingTop: 8,
  },
  companyBlock: {
    gap: 6,
  },
  companyPill: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 10,
    paddingVertical: 7,
    borderRadius: 10,
    borderWidth: 1,
    gap: 8,
  },
  companyName: {
    fontFamily: FONTS.medium,
    fontSize: 12,
    flex: 1,
    minWidth: 0,
  },
  companyAction: {
    fontFamily: FONTS.regular,
    fontSize: 11.5,
  },
  orgMenu: {
    borderRadius: 10,
    borderWidth: 1,
    padding: 5,
    gap: 3,
  },
  orgOption: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 8,
    paddingVertical: 6,
    borderRadius: 7,
  },
  orgOptionText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
    flex: 1,
  },
  orgActive: {
    fontFamily: FONTS.medium,
    fontSize: 10.5,
  },
  userMenuCard: {
    borderRadius: 12,
    borderWidth: 1,
    padding: 6,
    gap: 2,
  },
  userMenuItem: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 10,
    paddingVertical: 8,
    borderRadius: 8,
  },
  userMenuItemText: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  userMenuHint: {
    fontFamily: FONTS.regular,
    fontSize: 11,
  },
  userMenuDivider: {
    height: 1,
    marginVertical: 3,
  },
  profileTrigger: {
    flexDirection: "row",
    alignItems: "center",
    gap: 9,
    paddingHorizontal: 8,
    paddingVertical: 7,
    borderRadius: 10,
    borderWidth: 1,
  },
  initialsCircle: {
    width: 30,
    height: 30,
    borderRadius: 15,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
    position: "relative",
  },
  signedInDot: {
    position: "absolute",
    right: -1,
    bottom: -1,
    width: 9,
    height: 9,
    borderRadius: 4.5,
    borderWidth: 1.5,
  },
  initialsText: {
    fontFamily: FONTS.semibold,
    fontSize: 11.5,
  },
  profileTextWrap: {
    flex: 1,
    minWidth: 0,
  },
  profileName: {
    fontFamily: FONTS.medium,
    fontSize: 12.5,
  },
  profileSub: {
    fontFamily: FONTS.regular,
    fontSize: 11,
  },
  profileChevron: {
    fontFamily: FONTS.regular,
    fontSize: 13,
    paddingHorizontal: 2,
  },
});
