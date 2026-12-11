import SwiftUI

public struct RootTabView: View {
    @Bindable var store: AppStore
    @Environment(\.eignaPalette) private var palette

    public init(store: AppStore) {
        self.store = store
    }

    public var body: some View {
        TabView(selection: $store.selectedTab) {
            ChatListView(store: store)
                .tabItem {
                    Label(store.t("nav.chats"), systemImage: "bubble.left.and.bubble.right.fill")
                }
                .tag(AppTab.chats)

            ModelsView(store: store)
                .tabItem {
                    Label(store.t("nav.models"), systemImage: "cpu.fill")
                }
                .tag(AppTab.models)

            PluginsView(store: store)
                .tabItem {
                    Label(store.t("nav.plugins"), systemImage: "puzzlepiece.extension.fill")
                }
                .tag(AppTab.plugins)

            ApprovalsView(store: store)
                .tabItem {
                    Label(store.t("nav.needsYou"), systemImage: "hand.raised.fill")
                }
                .badge(store.pendingApprovalCount)
                .tag(AppTab.needsYou)

            SettingsView(store: store)
                .tabItem {
                    Label(store.t("nav.settings"), systemImage: "gearshape.fill")
                }
                .tag(AppTab.settings)
        }
        .sheet(isPresented: $store.showBotForgeSheet) {
            BotForgeSheet(store: store)
                .environment(\.eignaPalette, palette)
        }
        .fullScreenCover(isPresented: $store.showOnboardingSheet) {
            OnboardingSheetView(store: store)
                .environment(\.eignaPalette, palette)
        }
        .sheet(isPresented: $store.showWhatsNewModal) {
            if let spotlight = WhatsNewStore.activeSpotlight(for: WhatsNewStore.currentAppVersion) {
                WhatsNewModalView(spotlight: spotlight, language: store.language) {
                    store.dismissWhatsNew()
                }
                .environment(\.eignaPalette, palette)
                .presentationDetents([.large])
            }
        }
        .sheet(
            isPresented: Binding(
                get: { store.channelPairingBotId != nil },
                set: { if !$0 { store.channelPairingBotId = nil } }
            )
        ) {
            if let botId = store.channelPairingBotId {
                ChannelPairingSheet(store: store, botId: botId)
                    .environment(\.eignaPalette, palette)
                    .presentationDetents([.large])
            }
        }
        .fullScreenCover(
            isPresented: Binding(
                get: { store.showVMFullscreenForBotId != nil },
                set: { if !$0 { store.showVMFullscreenForBotId = nil } }
            )
        ) {
            if let botId = store.showVMFullscreenForBotId {
                CloudVMFullscreenView(store: store, botId: botId)
                    .environment(\.eignaPalette, palette)
            }
        }
        .sheet(
            isPresented: Binding(
                get: { store.safariURL != nil },
                set: { if !$0 { store.safariURL = nil } }
            )
        ) {
            if let url = store.safariURL {
                SafariSheetView(url: url)
                    .ignoresSafeArea()
            }
        }
    }
}

public struct BotForgeSheet: View {
    @Bindable var store: AppStore
    @Environment(\.eignaPalette) private var palette
    @Environment(\.dismiss) private var dismiss

    @State private var name = ""
    @State private var role = ""
    @State private var modelId = "eigna-base"
    @State private var runtimeMode: BotRuntimeMode = .cloud
    @State private var voiceId = "eigna-aria"

    public init(store: AppStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                palette.bg.swiftUIColor.ignoresSafeArea()
                ScrollView {
                    VStack(alignment: .leading, spacing: 18) {
                        Button {
                            name = "Secretary Bot"
                            role = "Founder & CEO Second Brain — joined cross-harness memory, call notes, Telegram/LinkedIn relationship map, and daily tasks"
                        } label: {
                            HStack(spacing: 10) {
                                Image(systemName: "sparkles")
                                    .foregroundStyle(palette.okInk.swiftUIColor)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Founder / CEO · Secretary Bot")
                                        .font(.subheadline.weight(.semibold))
                                        .foregroundStyle(palette.ink.swiftUIColor)
                                    Text("Tap to apply template · Joined cross-harness memory")
                                        .font(.caption)
                                        .foregroundStyle(palette.muted.swiftUIColor)
                                }
                                Spacer()
                                StatusPill("Template", bg: palette.okBg.swiftUIColor, fg: palette.okInk.swiftUIColor)
                            }
                            .padding(12)
                            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                            .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.accent.swiftUIColor.opacity(0.4), lineWidth: 1))
                        }

                        fieldSection("Bot name") {
                            TextField("e.g. Revenue Ops Bot", text: $name)
                                .padding(12)
                                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                                .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
                        }

                        fieldSection("Role & instructions") {
                            TextField("Summarize Stripe revenue and inbox updates", text: $role, axis: .vertical)
                                .lineLimit(2...4)
                                .padding(12)
                                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                                .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
                        }

                        fieldSection("Model") {
                            let choices = store.models.isEmpty
                                ? [EignaModelItem(id: "eigna-base", name: "Eigna Base", kind: "base", status: .ready, version: "v3", tier: .base)]
                                : store.models
                            VStack(spacing: 8) {
                                ForEach(choices) { model in
                                    Button {
                                        modelId = model.id
                                    } label: {
                                        HStack {
                                            EignaMarkView(height: 16, color: palette.ink.swiftUIColor)
                                            VStack(alignment: .leading, spacing: 2) {
                                                Text(model.name)
                                                    .font(.subheadline.weight(.semibold))
                                                    .foregroundStyle(palette.ink.swiftUIColor)
                                                Text("\(model.kind.capitalized) · \(model.version)")
                                                    .font(.caption)
                                                    .foregroundStyle(palette.muted.swiftUIColor)
                                            }
                                            Spacer()
                                            Image(systemName: modelId == model.id ? "checkmark.circle.fill" : "circle")
                                                .foregroundStyle(modelId == model.id ? palette.accent.swiftUIColor : palette.muted.swiftUIColor)
                                        }
                                        .padding(12)
                                        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                                        .overlay(RoundedRectangle(cornerRadius: 12).stroke(modelId == model.id ? palette.accent.swiftUIColor : palette.border.swiftUIColor, lineWidth: 1))
                                    }
                                }
                            }
                        }

                        fieldSection("Execution runtime") {
                            Picker("Runtime", selection: $runtimeMode) {
                                Text("Eigna Cloud microVM").tag(BotRuntimeMode.cloud)
                                Text("Local Device").tag(BotRuntimeMode.local)
                            }
                            .pickerStyle(.segmented)
                        }

                        fieldSection("Bot voice") {
                            Picker("Voice", selection: $voiceId) {
                                ForEach(store.voices) { voice in
                                    Text(voice.name).tag(voice.id)
                                }
                            }
                            .pickerStyle(.segmented)
                        }
                    }
                    .padding(18)
                }
            }
            .navigationTitle("Create Bot")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Create") {
                        store.createBot(
                            name: name,
                            role: role,
                            modelId: modelId,
                            runtimeMode: runtimeMode,
                            voiceId: voiceId
                        )
                        dismiss()
                    }
                    .fontWeight(.semibold)
                    .disabled(name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
            .onAppear {
                if let pre = store.forgePreselectedModelId {
                    modelId = pre
                    store.forgePreselectedModelId = nil
                }
            }
        }
    }

    private func fieldSection<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.muted.swiftUIColor)
                .textCase(.uppercase)
            content()
        }
    }
}
