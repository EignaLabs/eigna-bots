import PhotosUI
import SwiftUI
import UIKit

public struct ChatDetailView: View {
    @Bindable var store: AppStore
    public let botId: String
    @Environment(\.eignaPalette) private var palette

    @State private var draftText = ""
    @State private var selectedPhotoItems: [PhotosPickerItem] = []
    @State private var pendingAttachments: [ChatImageAttachment] = []
    @State private var showInspectorSheet = false

    public init(store: AppStore, botId: String) {
        self.store = store
        self.botId = botId
    }

    private var bot: BotProfile {
        store.bots.first(where: { $0.id == botId }) ?? BotProfile(id: botId, name: "Eigna Bot", role: "Assistant")
    }

    private var messages: [ChatMessage] {
        store.messagesByBot[botId] ?? []
    }

    public var body: some View {
        ZStack {
            palette.bg.swiftUIColor.ignoresSafeArea()

            VStack(spacing: 0) {
                // Compact Bot context strip
                HStack(spacing: 8) {
                    StatusPill(bot.modelId, bg: palette.elevated.swiftUIColor, fg: palette.ink.swiftUIColor, icon: "cpu")
                    StatusPill(bot.reasoningEffort.label, bg: palette.surface.swiftUIColor, fg: palette.muted.swiftUIColor)
                    let subCount = store.subBots(for: bot.id).count
                    if subCount > 0 {
                        Button {
                            showInspectorSheet = true
                        } label: {
                            StatusPill(
                                "\(subCount) Sub-\(subCount == 1 ? "Bot" : "Bots")",
                                bg: palette.infoBg.swiftUIColor,
                                fg: palette.infoInk.swiftUIColor
                            )
                        }
                        .buttonStyle(.plain)
                    }
                    Spacer()
                    Button {
                        store.showVMFullscreenForBotId = bot.id
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: "arrow.up.left.and.arrow.down.right")
                                .font(.caption2.weight(.bold))
                            Text("VM Screen")
                                .font(.caption2.weight(.semibold))
                                .lineLimit(1)
                        }
                        .fixedSize(horizontal: true, vertical: false)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(palette.elevated.swiftUIColor, in: Capsule())
                        .overlay(Capsule().stroke(palette.border.swiftUIColor, lineWidth: 1))
                        .foregroundStyle(palette.ink.swiftUIColor)
                    }
                    Button {
                        showInspectorSheet = true
                    } label: {
                        Image(systemName: "slider.horizontal.3")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                            .frame(width: 28, height: 28)
                            .background(palette.surface.swiftUIColor, in: Circle())
                            .overlay(Circle().stroke(palette.border.swiftUIColor, lineWidth: 1))
                    }
                    .accessibilityLabel("Open Bot Inspector")
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
                .background(palette.bg.swiftUIColor)
                .overlay(alignment: .bottom) {
                    Divider().overlay(palette.border.swiftUIColor)
                }

                // Messages ScrollView
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 14) {
                            if messages.isEmpty {
                                emptyThreadCard
                            } else {
                                ForEach(messages) { message in
                                    messageBubble(message)
                                        .id(message.id)
                                }
                            }
                        }
                        .padding(.horizontal, 14)
                        .padding(.vertical, 16)
                    }
                    .onChange(of: messages.count) { _, _ in
                        if let lastId = messages.last?.id {
                            withAnimation(.easeOut(duration: 0.2)) {
                                proxy.scrollTo(lastId, anchor: .bottom)
                            }
                        }
                    }
                }

                // Pending image attachments strip
                if !pendingAttachments.isEmpty {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(pendingAttachments) { att in
                                ZStack(alignment: .topTrailing) {
                                    RoundedRectangle(cornerRadius: 10)
                                        .fill(palette.elevated.swiftUIColor)
                                        .frame(width: 58, height: 58)
                                        .overlay(
                                            Image(systemName: "photo.fill")
                                                .foregroundStyle(palette.muted.swiftUIColor)
                                        )
                                    Button {
                                        pendingAttachments.removeAll { $0.id == att.id }
                                    } label: {
                                        Image(systemName: "xmark.circle.fill")
                                            .font(.caption)
                                            .foregroundStyle(palette.ink.swiftUIColor)
                                    }
                                    .offset(x: 4, y: -4)
                                }
                            }
                        }
                        .padding(.horizontal, 14)
                        .padding(.vertical, 8)
                    }
                    .background(palette.surface.swiftUIColor)
                }

                // Composer bar
                let pickerFg = palette.muted.swiftUIColor
                let pickerBg = palette.elevated.swiftUIColor
                HStack(alignment: .bottom, spacing: 10) {
                    PhotosPicker(
                        selection: $selectedPhotoItems,
                        maxSelectionCount: 4,
                        matching: .images
                    ) {
                        Image(systemName: "photo.badge.plus")
                            .font(.body.weight(.semibold))
                            .foregroundStyle(pickerFg)
                            .frame(width: 36, height: 36)
                            .background(pickerBg, in: Circle())
                    }
                    .onChange(of: selectedPhotoItems) { _, items in
                        Task { await loadSelectedPhotos(items) }
                    }

                    TextField("Message \(bot.name)...", text: $draftText, axis: .vertical)
                        .lineLimit(1...5)
                        .font(.subheadline)
                        .foregroundStyle(palette.ink.swiftUIColor)
                        .padding(.horizontal, 13)
                        .padding(.vertical, 9)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 18))
                        .overlay(RoundedRectangle(cornerRadius: 18).stroke(palette.border.swiftUIColor, lineWidth: 1))

                    Button {
                        let text = draftText
                        let attachments = pendingAttachments
                        draftText = ""
                        pendingAttachments = []
                        selectedPhotoItems = []
                        Task {
                            await store.sendChatMessage(botId: bot.id, text: text, attachments: attachments)
                        }
                    } label: {
                        Image(systemName: "arrow.up")
                            .font(.subheadline.weight(.bold))
                            .foregroundStyle(palette.accentInk.swiftUIColor)
                            .frame(width: 36, height: 36)
                            .background(palette.accent.swiftUIColor, in: Circle())
                    }
                    .disabled(draftText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && pendingAttachments.isEmpty)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .background(palette.surface.swiftUIColor)
                .overlay(alignment: .top) {
                    Divider().overlay(palette.border.swiftUIColor)
                }
            }
        }
        .navigationTitle(bot.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    showInspectorSheet = true
                } label: {
                    HStack(spacing: 4) {
                        Circle()
                            .fill(palette.okInk.swiftUIColor)
                            .frame(width: 7, height: 7)
                        Text("Inspect")
                            .font(.caption.weight(.semibold))
                    }
                    .foregroundStyle(palette.ink.swiftUIColor)
                }
            }
        }
        .sheet(isPresented: $showInspectorSheet) {
            BotInspectorSheet(store: store, bot: bot)
                .environment(\.eignaPalette, palette)
        }
    }

    private var emptyThreadCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            EignaMarkView(height: 24, color: palette.ink.swiftUIColor)
            Text(bot.name)
                .font(.headline)
                .foregroundStyle(palette.ink.swiftUIColor)
            Text(bot.role)
                .font(.subheadline)
                .foregroundStyle(palette.muted.swiftUIColor)
            HStack(spacing: 8) {
                StatusPill("Encrypted eigna://", bg: palette.elevated.swiftUIColor, fg: palette.muted.swiftUIColor, icon: "lock.fill")
                StatusPill(bot.runtimeMode == .cloud ? "Cloud VM Ready" : "Local", bg: palette.okBg.swiftUIColor, fg: palette.okInk.swiftUIColor)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    private func messageBubble(_ message: ChatMessage) -> some View {
        let isUser = message.role == "user"
        let cleaned = isUser
            ? SanitizedTurnOutput(content: message.content, reasoningContent: message.reasoningContent)
            : AssistantTurnSanitizer.sanitize(rawContent: message.content, existingReasoning: message.reasoningContent)
        return HStack {
            if isUser { Spacer(minLength: 42) }
            VStack(alignment: .leading, spacing: 8) {
                if !isUser {
                    HStack(spacing: 6) {
                        Text(message.senderBotName ?? bot.name)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        if let badge = message.modelBadge {
                            Text(badge)
                                .font(.caption2.weight(.medium))
                                .foregroundStyle(palette.muted.swiftUIColor)
                                .padding(.horizontal, 6)
                                .padding(.vertical, 2)
                                .background(palette.elevated.swiftUIColor, in: Capsule())
                        }
                        Spacer()
                        Text(message.timestamp)
                            .font(.caption2)
                            .foregroundStyle(palette.muted.swiftUIColor)
                    }
                }

                if !isUser, let reasoning = cleaned.reasoningContent, !reasoning.isEmpty {
                    DisclosureGroup("Thinking") {
                        Text(reasoning)
                            .font(.caption)
                            .foregroundStyle(palette.muted.swiftUIColor)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.top, 4)
                    }
                    .font(.caption.weight(.medium))
                    .foregroundStyle(palette.muted.swiftUIColor)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                }

                if message.isStreaming && cleaned.content.isEmpty {
                    HStack(spacing: 6) {
                        ProgressView().scaleEffect(0.75)
                        Text("Streaming response...")
                            .font(.caption)
                            .foregroundStyle(palette.muted.swiftUIColor)
                    }
                } else if !cleaned.content.isEmpty {
                    MarkdownMessageView(
                        text: cleaned.content,
                        textColor: isUser ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor
                    )
                }

                if isUser {
                    Text(message.timestamp)
                        .font(.caption2)
                        .foregroundStyle(palette.accentInk.swiftUIColor.opacity(0.68))
                        .frame(maxWidth: .infinity, alignment: .trailing)
                }
            }
            .padding(13)
            .background(
                isUser ? palette.accent.swiftUIColor : palette.surface.swiftUIColor,
                in: RoundedRectangle(cornerRadius: 16)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 16)
                    .stroke(isUser ? Color.clear : palette.border.swiftUIColor, lineWidth: 1)
            )
            if !isUser { Spacer(minLength: 18) }
        }
    }

    private func loadSelectedPhotos(_ items: [PhotosPickerItem]) async {
        var loaded: [ChatImageAttachment] = []
        for item in items.prefix(4) {
            if let data = try? await item.loadTransferable(type: Data.self) {
                let b64 = data.base64EncodedString()
                loaded.append(ChatImageAttachment(dataUri: "data:image/jpeg;base64,\(b64)", mimeType: "image/jpeg"))
            }
        }
        pendingAttachments = loaded
    }
}

// MARK: - Bot Inspector Sheet (Cloud VM, 24/7 Routines, Duplex Voice & Cloning, Skills & Config)

private enum InspectorTab: String, CaseIterable, Identifiable {
    case cloudVM = "Cloud VM"
    case subBots = "Sub-Bots"
    case routines = "Routines"
    case voice = "Voice"
    case skills = "Skills"
    var id: String { rawValue }
}

public struct BotInspectorSheet: View {
    @Bindable var store: AppStore
    public let bot: BotProfile
    @Environment(\.eignaPalette) private var palette
    @Environment(\.dismiss) private var dismiss

    @State private var selectedTab: InspectorTab = .cloudVM
    @State private var terminalCommand = ""
    @State private var routineTitle = ""
    @State private var routineInstruction = ""
    @State private var routineCron = "30 8 * * 1-5"
    @State private var routine247 = true
    @State private var cloneVoiceName = ""
    @State private var duplexPrompt = ""
    @State private var inlineTapRingPoint: CGPoint?
    @State private var inlineTapRingTask: Task<Void, Never>?

    public init(store: AppStore, bot: BotProfile) {
        self.store = store
        self.bot = bot
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                palette.bg.swiftUIColor.ignoresSafeArea()
                VStack(spacing: 0) {
                    Picker("Inspector Section", selection: $selectedTab) {
                        ForEach(InspectorTab.allCases) { tab in
                            Text(tab.rawValue).tag(tab)
                        }
                    }
                    .pickerStyle(.segmented)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 10)

                    ScrollView {
                        VStack(alignment: .leading, spacing: 14) {
                            switch selectedTab {
                            case .cloudVM: cloudVMTab
                            case .subBots: subBotsTab
                            case .routines: routinesTab
                            case .voice: voiceTab
                            case .skills: skillsTab
                            }
                        }
                        .padding(16)
                    }
                }
            }
            .navigationTitle(bot.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .task {
                await store.refreshVMScreen(botId: bot.id)
                await store.refreshVMFiles(botId: bot.id)
            }
        }
    }

    // MARK: Sub-Bots Tab
    private var subBotsTab: some View {
        let subBots = store.subBots(for: bot.id)
        let vmKind = bot.runtimeMode == .cloud ? "Cloud VM" : "Local VM"
        let bannerText = store.t(
            "botPanel.subBots.sharedVmBanner",
            args: ["bot": bot.name, "vm": vmKind]
        )

        return VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Label(store.t("botPanel.subBots.title"), systemImage: "cpu.fill")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(palette.ink.swiftUIColor)
                    StatusPill("\(subBots.count)", bg: palette.elevated.swiftUIColor, fg: palette.muted.swiftUIColor)
                    Spacer()
                    StatusPill(
                        store.t("botPanel.subBots.sharedVmChip"),
                        bg: palette.infoBg.swiftUIColor,
                        fg: palette.infoInk.swiftUIColor
                    )
                }
                Text(bannerText)
                    .font(.caption)
                    .foregroundStyle(palette.muted.swiftUIColor)
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))

            if subBots.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    Text(store.t("botPanel.subBots.emptyTitle"))
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(palette.ink.swiftUIColor)
                    Text(store.t("botPanel.subBots.emptyBody"))
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                }
                .padding(14)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
            } else {
                ForEach(subBots) { sub in
                    let isWorking = sub.status == "working"
                    let isError = sub.status == "error"
                    let statusLabel = isWorking
                        ? store.t("botPanel.subBots.working")
                        : (isError ? store.t("botPanel.subBots.error") : store.t("botPanel.subBots.idle"))
                    let statusBg = isWorking
                        ? palette.warnBg.swiftUIColor
                        : (isError ? palette.dangerBg.swiftUIColor : palette.okBg.swiftUIColor)
                    let statusFg = isWorking
                        ? palette.warnInk.swiftUIColor
                        : (isError ? palette.dangerInk.swiftUIColor : palette.okInk.swiftUIColor)

                    VStack(alignment: .leading, spacing: 8) {
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(sub.name)
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                Text(sub.role)
                                    .font(.caption)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                            Spacer()
                            StatusPill(statusLabel, bg: statusBg, fg: statusFg)
                        }
                        HStack(spacing: 6) {
                            StatusPill(sub.modelId, bg: palette.elevated.swiftUIColor, fg: palette.muted.swiftUIColor)
                            StatusPill(
                                store.t("botPanel.subBots.sharedVmChip"),
                                bg: palette.infoBg.swiftUIColor,
                                fg: palette.infoInk.swiftUIColor
                            )
                        }
                        if !sub.systemPrompt.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                            Text(sub.systemPrompt)
                                .font(.caption)
                                .foregroundStyle(palette.muted.swiftUIColor)
                                .lineLimit(3)
                        }
                    }
                    .padding(14)
                    .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                    .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
                }
            }
        }
    }

    // MARK: Cloud VM Tab
    private var cloudVMTab: some View {
        let vm = store.cloudVMs[bot.id]
        let screen = store.vmScreens[bot.id]
        let takingOver = store.vmTakeoverActive[bot.id] ?? false

        return VStack(alignment: .leading, spacing: 14) {
            // Live VM preview card with prominent ⤢ Fullscreen CTA
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    StatusPill(
                        vm?.isAwake == true ? "Awake · \(vm?.region ?? "eu")" : "Sleeping",
                        bg: vm?.isAwake == true ? palette.okBg.swiftUIColor : palette.elevated.swiftUIColor,
                        fg: vm?.isAwake == true ? palette.okInk.swiftUIColor : palette.muted.swiftUIColor,
                        icon: "server.rack"
                    )
                    Spacer()
                    Button {
                        dismiss()
                        store.showVMFullscreenForBotId = bot.id
                    } label: {
                        Label("⤢ Fullscreen", systemImage: "arrow.up.left.and.arrow.down.right")
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(palette.accent.swiftUIColor, in: Capsule())
                            .foregroundStyle(palette.accentInk.swiftUIColor)
                    }
                }

                GeometryReader { geo in
                    let vmW = Double(screen?.width ?? CloudVMPointerMath.defaultScreenWidth)
                    let vmH = Double(screen?.height ?? CloudVMPointerMath.defaultScreenHeight)
                    ZStack {
                        RoundedRectangle(cornerRadius: 12)
                            .fill(Color.black)

                        if let b64 = screen?.imageB64, let data = Data(base64Encoded: b64), let uiImg = UIImage(data: data) {
                            Image(uiImage: uiImg)
                                .resizable()
                                .aspectRatio(contentMode: .fit)
                                .frame(width: geo.size.width, height: geo.size.height)
                                .clipShape(RoundedRectangle(cornerRadius: 12))
                        } else {
                            VStack(spacing: 6) {
                                Image(systemName: "display")
                                    .font(.title2)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                                Text("Tap Wake or Fullscreen to view Cloud microVM")
                                    .font(.caption)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                        }

                        if let ring = inlineTapRingPoint {
                            Circle()
                                .stroke(Color(red: 0.063, green: 0.725, blue: 0.506), lineWidth: 2.5)
                                .background(Circle().fill(Color(red: 0.063, green: 0.725, blue: 0.506).opacity(0.22)))
                                .frame(width: 22, height: 22)
                                .position(ring)
                                .allowsHitTesting(false)
                        }
                    }
                    .contentShape(Rectangle())
                    .gesture(
                        SpatialTapGesture()
                            .onEnded { value in
                                let loc = value.location
                                guard vm?.isAwake == true,
                                      let mapped = CloudVMPointerMath.scaleCloudVMPointerContain(
                                        localX: Double(loc.x),
                                        localY: Double(loc.y),
                                        renderedWidth: Double(geo.size.width),
                                        renderedHeight: Double(geo.size.height),
                                        vmWidth: vmW,
                                        vmHeight: vmH
                                      ) else {
                                    return
                                }
                                store.vmTakeoverActive[bot.id] = true
                                inlineTapRingPoint = loc
                                inlineTapRingTask?.cancel()
                                inlineTapRingTask = Task {
                                    try? await Task.sleep(for: .milliseconds(450))
                                    if !Task.isCancelled { inlineTapRingPoint = nil }
                                }
                                Task { await store.sendVMTap(botId: bot.id, point: mapped) }
                            }
                    )
                }
                .aspectRatio(16.0 / 10.0, contentMode: .fit)
                .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))

                // Action toolbar: Take over, Channels (QR), Open Zed, Wake/Pause
                HStack(spacing: 8) {
                    Button {
                        store.vmTakeoverActive[bot.id] = !takingOver
                    } label: {
                        Label(takingOver ? "Give back" : "Take over", systemImage: takingOver ? "hand.raised.slash" : "hand.tap")
                            .font(.caption.weight(.semibold))
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 9)
                            .background(takingOver ? palette.warnBg.swiftUIColor : palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                            .foregroundStyle(takingOver ? palette.warnInk.swiftUIColor : palette.ink.swiftUIColor)
                    }

                    Button {
                        dismiss()
                        store.openChannelPairing(botId: bot.id, channel: "whatsapp")
                    } label: {
                        Label("Channels", systemImage: "qrcode")
                            .font(.caption.weight(.semibold))
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 9)
                            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                            .foregroundStyle(palette.ink.swiftUIColor)
                    }

                    Button {
                        Task { await store.openZedInVM(botId: bot.id) }
                    } label: {
                        Label("Open Zed", systemImage: "macwindow")
                            .font(.caption.weight(.semibold))
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 9)
                            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                            .foregroundStyle(palette.ink.swiftUIColor)
                    }

                    Button {
                        Task { await store.toggleVMPower(botId: bot.id) }
                    } label: {
                        Image(systemName: vm?.isAwake == true ? "pause.fill" : "play.fill")
                            .font(.caption.weight(.bold))
                            .frame(width: 38, height: 34)
                            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                            .foregroundStyle(palette.ink.swiftUIColor)
                    }
                }
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))

            // Terminal Card
            VStack(alignment: .leading, spacing: 8) {
                Text("Terminal")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(palette.muted.swiftUIColor)
                    .textCase(.uppercase)
                Text(store.vmTerminalLog[bot.id] ?? "$ ready (/workspace)")
                    .font(.system(.caption2, design: .monospaced))
                    .foregroundStyle(palette.ink.swiftUIColor)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(10)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))

                HStack(spacing: 8) {
                    TextField("Run command in microVM...", text: $terminalCommand)
                        .font(.system(.caption, design: .monospaced))
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .padding(9)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                    Button("Run") {
                        let cmd = terminalCommand
                        terminalCommand = ""
                        Task { await store.runVMTerminal(botId: bot.id, command: cmd) }
                    }
                    .font(.caption.weight(.semibold))
                    .padding(.horizontal, 12)
                    .padding(.vertical, 9)
                    .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .foregroundStyle(palette.accentInk.swiftUIColor)
                }
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))

            // Files & Vault Summary
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("Workspace Files")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(palette.muted.swiftUIColor)
                        .textCase(.uppercase)
                    Spacer()
                    Button("Wipe", role: .destructive) {
                        Task { await store.wipeVMFiles(botId: bot.id) }
                    }
                    .font(.caption.weight(.semibold))
                }
                let entries = store.vmFiles[bot.id] ?? []
                if entries.isEmpty {
                    Text("No files in /workspace yet.")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                } else {
                    ForEach(entries) { entry in
                        HStack {
                            Image(systemName: entry.isDir ? "folder.fill" : "doc.text")
                                .font(.caption)
                                .foregroundStyle(palette.muted.swiftUIColor)
                            Text(entry.name)
                                .font(.caption)
                                .foregroundStyle(palette.ink.swiftUIColor)
                            Spacer()
                            Text("\(entry.size) B")
                                .font(.caption2)
                                .foregroundStyle(palette.muted.swiftUIColor)
                        }
                    }
                }
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
        }
    }

    // MARK: 24/7 Routines Tab (B19)
    private var routinesTab: some View {
        let botRoutines = store.routines.filter { $0.botId == bot.id }
        return VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 10) {
                Text("New 24/7 Cloud Routine")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(palette.ink.swiftUIColor)
                TextField("Title (e.g. Morning Inbox Brief)", text: $routineTitle)
                    .padding(10)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))
                TextField("Instruction for \(bot.name)...", text: $routineInstruction, axis: .vertical)
                    .lineLimit(2...4)
                    .padding(10)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                HStack(spacing: 6) {
                    ForEach([("30m", "*/30 * * * *"), ("Hourly", "0 * * * *"), ("Daily 9:00", "0 9 * * *"), ("Weekdays", "30 8 * * 1-5")], id: \.0) { preset in
                        Button(preset.0) { routineCron = preset.1 }
                            .font(.caption2.weight(.semibold))
                            .padding(.horizontal, 9)
                            .padding(.vertical, 6)
                            .background(routineCron == preset.1 ? palette.accent.swiftUIColor : palette.elevated.swiftUIColor, in: Capsule())
                            .foregroundStyle(routineCron == preset.1 ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor)
                    }
                }

                Toggle(isOn: $routine247) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("24/7 Cloud execution")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Text("Runs server-side on Eigna Cloud while your phone is offline.")
                            .font(.caption2)
                            .foregroundStyle(palette.muted.swiftUIColor)
                    }
                }

                Button {
                    let t = routineTitle.trimmingCharacters(in: .whitespacesAndNewlines)
                    let inst = routineInstruction.trimmingCharacters(in: .whitespacesAndNewlines)
                    guard !t.isEmpty, !inst.isEmpty else { return }
                    routineTitle = ""
                    routineInstruction = ""
                    Task {
                        await store.createRoutine(bot: bot, title: t, instruction: inst, cron: routineCron, run247: routine247)
                    }
                } label: {
                    Text("Schedule Routine")
                        .font(.caption.weight(.semibold))
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                        .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        .foregroundStyle(palette.accentInk.swiftUIColor)
                }
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))

            ForEach(botRoutines) { routine in
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Text(routine.title)
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Spacer()
                        StatusPill(
                            routine.runWhenOffline ? "24/7 Cloud" : "Local",
                            bg: routine.runWhenOffline ? palette.okBg.swiftUIColor : palette.elevated.swiftUIColor,
                            fg: routine.runWhenOffline ? palette.okInk.swiftUIColor : palette.muted.swiftUIColor
                        )
                    }
                    Text("\(routine.cadenceLabel) · \(routine.timezone)")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                    if let preview = routine.lastOutputPreview {
                        Text(preview)
                            .font(.caption)
                            .foregroundStyle(palette.ink.swiftUIColor)
                            .padding(8)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 8))
                    }
                    HStack(spacing: 8) {
                        Button("Run now") {
                            Task { await store.runRoutineNow(routine) }
                        }
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(palette.elevated.swiftUIColor, in: Capsule())
                        .foregroundStyle(palette.ink.swiftUIColor)

                        Button(routine.runWhenOffline ? "24/7 On" : "Enable 24/7") {
                            Task { await store.toggleRoutine247(routine) }
                        }
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(palette.elevated.swiftUIColor, in: Capsule())
                        .foregroundStyle(palette.ink.swiftUIColor)

                        Spacer()
                        Button(role: .destructive) {
                            Task { await store.deleteRoutine(routine) }
                        } label: {
                            Image(systemName: "trash")
                                .font(.caption)
                        }
                    }
                }
                .padding(14)
                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
            }
        }
    }

    // MARK: Voice Tab (Duplex Voice + Voice Cloning)
    private var voiceTab: some View {
        VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text("Duplex Voice")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(palette.ink.swiftUIColor)
                    Spacer()
                    StatusPill("kata-voice-duplex-v1", bg: palette.elevated.swiftUIColor, fg: palette.muted.swiftUIColor)
                }

                ForEach(store.voices) { voice in
                    HStack {
                        Image(systemName: "waveform")
                            .foregroundStyle(palette.ink.swiftUIColor)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(voice.name)
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(palette.ink.swiftUIColor)
                            Text("\(voice.description) · \(voice.language)")
                                .font(.caption2)
                                .foregroundStyle(palette.muted.swiftUIColor)
                        }
                        Spacer()
                        if bot.voiceId == voice.id {
                            StatusPill("Active", bg: palette.okBg.swiftUIColor, fg: palette.okInk.swiftUIColor)
                        }
                    }
                    .padding(10)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                }

                HStack(spacing: 8) {
                    TextField("Say something to \(bot.name)...", text: $duplexPrompt)
                        .padding(9)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                    Button("Speak") {
                        let prompt = duplexPrompt
                        duplexPrompt = ""
                        Task {
                            guard !prompt.isEmpty else { return }
                            if let res = try? await store.api.runDuplexVoiceTurn(
                                auth: store.authCredentials,
                                botName: bot.name,
                                voiceId: bot.voiceId,
                                messages: [ChatMessage(role: "user", content: prompt)]
                            ) {
                                store.voiceController.playBase64Audio(res.audioB64)
                                store.showToast("Duplex reply ready")
                            }
                        }
                    }
                    .font(.caption.weight(.semibold))
                    .padding(.horizontal, 12)
                    .padding(.vertical, 9)
                    .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .foregroundStyle(palette.accentInk.swiftUIColor)
                }
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))

            // Voice Cloning Card
            VStack(alignment: .leading, spacing: 10) {
                Text("Clone Owner Voice")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(palette.ink.swiftUIColor)
                TextField("Voice label (e.g. Oscar Studio)", text: $cloneVoiceName)
                    .padding(10)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                HStack(spacing: 10) {
                    Button {
                        if store.voiceController.isRecording {
                            _ = store.voiceController.stopRecordingSample()
                        } else {
                            store.voiceController.startRecordingSample()
                        }
                    } label: {
                        Label(
                            store.voiceController.isRecording ? "Stop Recording" : "Record 6s Sample",
                            systemImage: store.voiceController.isRecording ? "stop.circle.fill" : "mic.fill"
                        )
                        .font(.caption.weight(.semibold))
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                        .background(store.voiceController.isRecording ? palette.dangerBg.swiftUIColor : palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        .foregroundStyle(store.voiceController.isRecording ? palette.dangerInk.swiftUIColor : palette.ink.swiftUIColor)
                    }

                    Button("Clone") {
                        guard let b64 = store.voiceController.lastRecordingBase64, !cloneVoiceName.isEmpty else { return }
                        Task {
                            if let profile = try? await store.api.cloneVoice(auth: store.authCredentials, name: cloneVoiceName, audioBase64: b64) {
                                store.voices.append(profile)
                                store.showToast("Cloned voice \(profile.name)")
                            }
                        }
                    }
                    .font(.caption.weight(.semibold))
                    .padding(.horizontal, 14)
                    .padding(.vertical, 10)
                    .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .foregroundStyle(palette.accentInk.swiftUIColor)
                    .disabled(store.voiceController.lastRecordingBase64 == nil || cloneVoiceName.isEmpty)
                }

                if let status = store.voiceController.statusMessage {
                    Text(status)
                        .font(.caption2)
                        .foregroundStyle(palette.muted.swiftUIColor)
                }
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
        }
    }

    // MARK: Skills & Config Tab
    private var skillsTab: some View {
        VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 8) {
                Text("Bot Configuration")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(palette.muted.swiftUIColor)
                    .textCase(.uppercase)
                infoRow("Model", bot.modelId)
                infoRow("Runtime", bot.runtimeMode == .cloud ? "Isolated Eigna Cloud microVM" : "Local Device")
                infoRow("Voice", bot.voiceId)
                infoRow("Reasoning", bot.reasoningEffort.label)
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))

            VStack(alignment: .leading, spacing: 8) {
                Text("Active Skills")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(palette.muted.swiftUIColor)
                    .textCase(.uppercase)
                if bot.skills.isEmpty {
                    Text("Inherits workspace skills.")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                } else {
                    ForEach(bot.skills, id: \.self) { skill in
                        HStack {
                            Image(systemName: "wand.and.stars")
                                .font(.caption)
                                .foregroundStyle(palette.muted.swiftUIColor)
                            Text("/\(skill)")
                                .font(.system(.caption, design: .monospaced))
                                .foregroundStyle(palette.ink.swiftUIColor)
                            Spacer()
                        }
                        .padding(8)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 8))
                    }
                }
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
        }
    }

    private func infoRow(_ label: String, _ value: String) -> some View {
        HStack {
            Text(label)
                .font(.caption)
                .foregroundStyle(palette.muted.swiftUIColor)
            Spacer()
            Text(value)
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.ink.swiftUIColor)
        }
    }
}
