import SwiftUI

public struct ChatListView: View {
    @Bindable var store: AppStore
    @Environment(\.eignaPalette) private var palette
    @State private var path: [String] = []
    @State private var searchText = ""
    @State private var renamingBot: BotProfile?
    @State private var renameDraft = ""

    private func t(_ key: String) -> String {
        I18nStore.shared.t(key, lang: store.language)
    }

    public init(store: AppStore) {
        self.store = store
    }

    private var visibleBots: [BotProfile] {
        store.topLevelBots.filter { bot in
            if !store.isOrchestratorVisibleInSidebar && (bot.isOrchestrator || bot.id == "cw-general") {
                return false
            }
            if searchText.trimmingCharacters(in: .whitespaces).isEmpty { return true }
            let q = searchText.lowercased()
            let subMatch = store.subBots(for: bot.id).contains {
                $0.name.lowercased().contains(q) || $0.role.lowercased().contains(q)
            }
            return bot.name.lowercased().contains(q) || bot.role.lowercased().contains(q) || subMatch
        }
    }

    private var pinnedBots: [BotProfile] {
        visibleBots.filter(\.pinned)
    }

    private var otherBots: [BotProfile] {
        visibleBots.filter { !$0.pinned }
    }

    public var body: some View {
        NavigationStack(path: $path) {
            ZStack(alignment: .bottomTrailing) {
                palette.bg.swiftUIColor.ignoresSafeArea()

                ScrollView {
                    VStack(alignment: .leading, spacing: 18) {
                        // Search & Orchestrator toggle bar
                        HStack(spacing: 10) {
                            HStack(spacing: 8) {
                                Image(systemName: "magnifyingglass")
                                    .font(.subheadline)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                                TextField("Search Bots & Groups", text: $searchText)
                                    .font(.subheadline)
                                    .foregroundStyle(palette.ink.swiftUIColor)
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                            .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))

                            Button {
                                withAnimation(.spring(response: 0.25)) {
                                    store.hideOrchestrator.toggle()
                                }
                            } label: {
                                Image(systemName: store.hideOrchestrator ? "eye.slash" : "circle.hexagongrid")
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(store.hideOrchestrator ? palette.muted.swiftUIColor : palette.ink.swiftUIColor)
                                    .frame(width: 40, height: 40)
                                    .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                                    .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
                            }
                            .accessibilityLabel(store.hideOrchestrator ? "Show Orchestrator Bot" : "Hide Orchestrator Bot")
                        }

                        if !pinnedBots.isEmpty {
                            sectionHeader("Pinned Bots")
                            VStack(spacing: 8) {
                                ForEach(pinnedBots) { bot in
                                    botRow(bot)
                                }
                            }
                        }

                        if !store.groups.isEmpty {
                            sectionHeader("Groups")
                            VStack(spacing: 8) {
                                ForEach(store.groups) { group in
                                    groupRow(group)
                                }
                            }
                        }

                        if !otherBots.isEmpty {
                            sectionHeader("All Bots")
                            VStack(spacing: 8) {
                                ForEach(otherBots) { bot in
                                    botRow(bot)
                                }
                            }
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.top, 10)
                    .padding(.bottom, 84)
                }

                // Floating New Bot Forge CTA
                Button {
                    store.showBotForgeSheet = true
                } label: {
                    Image(systemName: "plus")
                        .font(.title3.weight(.semibold))
                        .foregroundStyle(palette.accentInk.swiftUIColor)
                        .frame(width: 54, height: 54)
                        .background(palette.accent.swiftUIColor, in: Circle())
                        .shadow(color: .black.opacity(0.32), radius: 12, y: 6)
                }
                .padding(.trailing, 20)
                .padding(.bottom, 18)
                .accessibilityLabel("Create Bot")
            }
            .navigationTitle("Chats")
            .navigationBarTitleDisplayMode(.large)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    if let account = store.account {
                        Menu {
                            ForEach(account.memberships) { membership in
                                Button {
                                    Task { await store.switchOrg(to: membership) }
                                } label: {
                                    if membership.orgId == account.orgId {
                                        Label(membership.orgDisplayName, systemImage: "checkmark")
                                    } else {
                                        Text(membership.orgDisplayName)
                                    }
                                }
                            }
                        } label: {
                            HStack(spacing: 6) {
                                OrgLogoBadge(
                                    logoUrl: account.activeOrgLogoUrl,
                                    size: 18,
                                    tint: palette.ink.swiftUIColor,
                                    background: palette.elevated.swiftUIColor,
                                    border: palette.border.swiftUIColor
                                )
                                Text(account.orgName)
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                Image(systemName: "chevron.down")
                                    .font(.system(size: 9, weight: .bold))
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(palette.surface.swiftUIColor, in: Capsule())
                            .overlay(Capsule().stroke(palette.border.swiftUIColor, lineWidth: 1))
                        }
                    }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        store.showBotForgeSheet = true
                    } label: {
                        Image(systemName: "square.and.pencil")
                            .foregroundStyle(palette.ink.swiftUIColor)
                    }
                }
            }
            .navigationDestination(for: String.self) { botId in
                ChatDetailView(store: store, botId: botId)
            }
            .onAppear {
                if let preselected = store.selectedBotId, path.isEmpty {
                    path = [preselected]
                }
            }
            .onChange(of: store.selectedBotId) { _, newId in
                if let newId, path.last != newId {
                    path = [newId]
                }
            }
            .alert(
                t("botMenu.renameTitle"),
                isPresented: Binding(
                    get: { renamingBot != nil },
                    set: { if !$0 { renamingBot = nil } }
                ),
                presenting: renamingBot
            ) { bot in
                TextField(t("botMenu.renamePlaceholder"), text: $renameDraft)
                Button(t("botMenu.rename")) {
                    store.renameBot(botId: bot.id, newName: renameDraft)
                    renamingBot = nil
                }
                Button("Cancel", role: .cancel) {
                    renamingBot = nil
                }
            }
        }
    }

    private func sectionHeader(_ title: String) -> some View {
        Text(title)
            .font(.caption.weight(.semibold))
            .textCase(.uppercase)
            .tracking(0.6)
            .foregroundStyle(palette.muted.swiftUIColor)
    }

    private func botRow(_ bot: BotProfile) -> some View {
        NavigationLink(value: bot.id) {
            HStack(spacing: 12) {
                ZStack {
                    RoundedRectangle(cornerRadius: 12)
                        .fill(palette.elevated.swiftUIColor)
                        .frame(width: 44, height: 44)
                        .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
                    Image(systemName: bot.avatarSymbol)
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundStyle(palette.ink.swiftUIColor)
                }

                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        Text(bot.name)
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                            .lineLimit(1)
                        let subCount = store.subBots(for: bot.id).count
                        if subCount > 0 {
                            StatusPill(
                                "\(subCount) sub-\(subCount == 1 ? "bot" : "bots")",
                                bg: palette.infoBg.swiftUIColor,
                                fg: palette.infoInk.swiftUIColor
                            )
                        }
                        if bot.isRemoteComputerBot {
                            StatusPill(
                                "Computer · \(bot.remoteComputerName ?? "Desktop")",
                                bg: palette.infoBg.swiftUIColor,
                                fg: palette.infoInk.swiftUIColor
                            )
                        } else if bot.runtimeMode == .cloud {
                            StatusPill("Cloud", bg: palette.elevated.swiftUIColor, fg: palette.muted.swiftUIColor)
                        }
                    }
                    Text(lastPreview(for: bot))
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                        .lineLimit(1)
                }

                Spacer(minLength: 8)

                VStack(alignment: .trailing, spacing: 5) {
                    if bot.unreadCount > 0 {
                        Text("\(bot.unreadCount)")
                            .font(.caption2.weight(.bold))
                            .foregroundStyle(palette.accentInk.swiftUIColor)
                            .padding(.horizontal, 7)
                            .padding(.vertical, 2)
                            .background(palette.accent.swiftUIColor, in: Capsule())
                    }
                    Image(systemName: "chevron.right")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(palette.muted.swiftUIColor)
                }
            }
            .padding(12)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .contextMenu {
            Button {
                store.toggleBotPin(botId: bot.id)
            } label: {
                Label(
                    t(bot.pinned ? "botMenu.unpin" : "botMenu.pin"),
                    systemImage: bot.pinned ? "pin.slash" : "pin"
                )
            }
            Button {
                renameDraft = bot.name
                renamingBot = bot
            } label: {
                Label(t("botMenu.rename"), systemImage: "pencil")
            }
            if !bot.isOrchestrator && bot.id != "cw-general" {
                Divider()
                Button(role: .destructive) {
                    store.deleteBot(botId: bot.id)
                } label: {
                    Label(t("botMenu.delete"), systemImage: "trash")
                }
            }
        }
    }

    private func groupRow(_ group: BotGroup) -> some View {
        let primaryBotId = group.memberBotIds.first ?? store.bots.first?.id ?? "cw-general"
        return NavigationLink(value: primaryBotId) {
            HStack(spacing: 12) {
                ZStack {
                    RoundedRectangle(cornerRadius: 12)
                        .fill(palette.elevated.swiftUIColor)
                        .frame(width: 44, height: 44)
                        .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
                    Image(systemName: "person.2.fill")
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(palette.ink.swiftUIColor)
                }
                VStack(alignment: .leading, spacing: 3) {
                    Text(group.name)
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(palette.ink.swiftUIColor)
                    Text("\(group.memberBotIds.count) Bots · No VM · Shared routines & thread")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                }
                Spacer()
                if group.unreadCount > 0 {
                    Text("\(group.unreadCount)")
                        .font(.caption2.weight(.bold))
                        .foregroundStyle(palette.accentInk.swiftUIColor)
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2)
                        .background(palette.accent.swiftUIColor, in: Capsule())
                }
            }
            .padding(12)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
        }
        .buttonStyle(.plain)
    }

    private func lastPreview(for bot: BotProfile) -> String {
        if let last = store.messagesByBot[bot.id]?.last {
            let text = AssistantTurnSanitizer.sanitize(
                rawContent: last.content,
                existingReasoning: last.reasoningContent
            ).content
            let flat = text.replacingOccurrences(of: "\n", with: " ").trimmingCharacters(in: .whitespacesAndNewlines)
            if !flat.isEmpty {
                return flat
            }
        }
        return bot.role
    }
}
