import PhotosUI
import SwiftUI
import UIKit
import UniformTypeIdentifiers

public enum ClipboardAssetKind: String, Equatable, Sendable {
    case image
    case video
    case audio
    case document
}

public struct PendingClipboardFile: Identifiable, Equatable, Sendable {
    public let id: String
    public let filename: String
    public let kind: ClipboardAssetKind
    public let byteCount: Int
    public let badge: String

    public init(id: String = UUID().uuidString, filename: String, kind: ClipboardAssetKind, byteCount: Int, badge: String) {
        self.id = id
        self.filename = filename
        self.kind = kind
        self.byteCount = byteCount
        self.badge = badge
    }
}

public enum ClipboardAssetClassifier {
    public static func classify(filename: String, mimeType: String? = nil) -> ClipboardAssetKind {
        let ext = (filename as NSString).pathExtension.lowercased()
        let mime = (mimeType ?? "").lowercased()
        if ["png", "jpg", "jpeg", "webp", "gif", "bmp", "heic", "heif", "tif", "tiff"].contains(ext) || mime.hasPrefix("image/") {
            return .image
        }
        if ["mp4", "mov", "m4v", "webm", "mkv", "avi"].contains(ext) || mime.hasPrefix("video/") {
            return .video
        }
        if ["mp3", "wav", "m4a", "ogg", "flac", "aac", "opus", "aiff"].contains(ext) || mime.hasPrefix("audio/") {
            return .audio
        }
        return .document
    }

    public static func badgeLabel(filename: String, fallback: String = "FILE") -> String {
        let ext = (filename as NSString).pathExtension.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !ext.isEmpty else { return fallback }
        return String(ext.uppercased().prefix(6))
    }

    public static func formatByteSize(_ bytes: Int) -> String {
        if bytes < 1024 {
            return "\(max(0, bytes)) B"
        }
        let kb = Double(bytes) / 1024.0
        if kb < 1024.0 {
            return kb >= 100.0 ? String(format: "%.0f KB", kb) : String(format: "%.1f KB", kb)
        }
        let mb = kb / 1024.0
        return String(format: "%.1f MB", mb)
    }
}

public struct ChatWebLink: Identifiable, Equatable, Sendable {
    public let id: String
    public let label: String
    public let url: URL

    public init(label: String, url: URL) {
        self.id = url.absoluteString
        self.label = label
        self.url = url
    }
}

public enum ChatLinkExtractor {
    /// Extracts clean `https://` and `http://` Markdown links `[label](url)` from a chat message,
    /// rejecting unsafe schemes (`javascript:`, `data:`, `vbscript:`) and malformed URLs.
    public static func extractWebLinks(from text: String) -> [ChatWebLink] {
        var links: [ChatWebLink] = []
        var seen: Set<String> = []
        var searchStart = text.startIndex

        while let openBracket = text[searchStart...].firstIndex(of: "[") {
            let afterOpen = text.index(after: openBracket)
            guard let midRange = text[afterOpen...].range(of: "](") else {
                searchStart = afterOpen
                continue
            }
            let rawLabel = String(text[afterOpen..<midRange.lowerBound])
                .replacingOccurrences(of: "[blocked]", with: "")
                .replacingOccurrences(of: "[BLOCKED]", with: "")
                .trimmingCharacters(in: .whitespacesAndNewlines)
            let afterMid = midRange.upperBound
            guard let closeParen = text[afterMid...].firstIndex(of: ")") else {
                searchStart = afterOpen
                continue
            }
            let rawUrl = String(text[afterMid..<closeParen])
                .trimmingCharacters(in: .whitespacesAndNewlines)
            searchStart = text.index(after: closeParen)

            guard !rawLabel.isEmpty,
                  let validated = validateOpenableWebURL(rawUrl),
                  seen.insert(validated.absoluteString).inserted
            else { continue }
            links.append(ChatWebLink(label: rawLabel, url: validated))
        }
        return links
    }

    public static func validateOpenableWebURL(_ raw: String) -> URL? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty,
              trimmed.rangeOfCharacter(from: .whitespacesAndNewlines) == nil,
              trimmed.rangeOfCharacter(from: .controlCharacters) == nil,
              let url = URL(string: trimmed),
              let scheme = url.scheme?.lowercased(),
              (scheme == "https" || scheme == "http"),
              let host = url.host,
              !host.isEmpty
        else { return nil }
        return url
    }
}

public struct ChatDetailView: View {
    @Bindable var store: AppStore
    public let botId: String
    @Environment(\.eignaPalette) private var palette
    @Environment(\.openURL) private var openURL

    @State private var draftText = ""
    @State private var selectedPhotoItems: [PhotosPickerItem] = []
    @State private var pendingAttachments: [ChatImageAttachment] = []
    @State private var pendingClipboardFiles: [PendingClipboardFile] = []
    @State private var showInspectorSheet = false
    @State private var activeCanvasArtifact: CanvasArtifact? = nil
    @State private var canvasRevision: Int = 1
    @State private var copiedConversation = false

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

    private func copyFullConversation() {
        let sections: [String] = messages.compactMap { msg in
            let isUser = msg.role == "user"
            let cleaned = isUser
                ? msg.content.trimmingCharacters(in: .whitespacesAndNewlines)
                : CanvasArtifactParser.extract(
                    from: AssistantTurnSanitizer.sanitize(
                        rawContent: msg.content,
                        existingReasoning: msg.reasoningContent
                    ).content
                ).displayText.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !cleaned.isEmpty else { return nil }
            let speaker = isUser ? "You" : (msg.senderBotName ?? bot.name)
            return "\(speaker):\n\(cleaned)"
        }
        guard !sections.isEmpty else { return }
        UIPasteboard.general.string = sections.joined(separator: "\n\n")
        copiedConversation = true
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(2))
            copiedConversation = false
        }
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
                            Color.clear
                                .frame(height: 1)
                                .id("chat-bottom-anchor")
                        }
                        .padding(.horizontal, 14)
                        .padding(.vertical, 16)
                    }
                    .onAppear {
                        scrollToBottom(proxy: proxy, animated: false)
                    }
                    .onChange(of: botId) { _, _ in
                        scrollToBottom(proxy: proxy, animated: false)
                    }
                    .onChange(of: messages.count) { _, _ in
                        scrollToBottom(proxy: proxy, animated: true)
                    }
                }

                // Pending attachments strip (images + pasted videos, audio, and documents)
                if !pendingAttachments.isEmpty || !pendingClipboardFiles.isEmpty {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(pendingAttachments) { att in
                                ZStack(alignment: .topTrailing) {
                                    if let uiImage = decodeAttachmentImage(att.dataUri) {
                                        Image(uiImage: uiImage)
                                            .resizable()
                                            .scaledToFill()
                                            .frame(width: 58, height: 58)
                                            .clipShape(RoundedRectangle(cornerRadius: 10))
                                            .overlay(
                                                RoundedRectangle(cornerRadius: 10)
                                                    .stroke(palette.border.swiftUIColor, lineWidth: 1)
                                            )
                                    } else {
                                        RoundedRectangle(cornerRadius: 10)
                                            .fill(palette.elevated.swiftUIColor)
                                            .frame(width: 58, height: 58)
                                            .overlay(
                                                Image(systemName: "photo.fill")
                                                    .foregroundStyle(palette.muted.swiftUIColor)
                                            )
                                    }
                                    Button {
                                        pendingAttachments.removeAll { $0.id == att.id }
                                    } label: {
                                        Image(systemName: "xmark.circle.fill")
                                            .font(.caption)
                                            .foregroundStyle(palette.ink.swiftUIColor)
                                            .background(Circle().fill(palette.surface.swiftUIColor))
                                    }
                                    .offset(x: 4, y: -4)
                                }
                            }

                            ForEach(pendingClipboardFiles) { file in
                                HStack(spacing: 8) {
                                    ZStack {
                                        RoundedRectangle(cornerRadius: 8)
                                            .fill(file.kind == .video ? Color.black.opacity(0.85) : palette.elevated.swiftUIColor)
                                            .frame(width: 40, height: 40)
                                        switch file.kind {
                                        case .video:
                                            Image(systemName: "play.fill")
                                                .font(.caption.weight(.bold))
                                                .foregroundStyle(.white)
                                        case .audio:
                                            Image(systemName: "waveform")
                                                .font(.subheadline.weight(.semibold))
                                                .foregroundStyle(palette.accent.swiftUIColor)
                                        case .document, .image:
                                            Text(file.badge)
                                                .font(.system(size: 9, weight: .bold))
                                                .foregroundStyle(palette.accent.swiftUIColor)
                                        }
                                    }
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(file.filename)
                                            .font(.caption.weight(.medium))
                                            .foregroundStyle(palette.ink.swiftUIColor)
                                            .lineLimit(1)
                                        Text("\(file.badge) · \(ClipboardAssetClassifier.formatByteSize(file.byteCount))")
                                            .font(.caption2)
                                            .foregroundStyle(palette.muted.swiftUIColor)
                                    }
                                    .frame(maxWidth: 130, alignment: .leading)
                                    Button {
                                        pendingClipboardFiles.removeAll { $0.id == file.id }
                                    } label: {
                                        Image(systemName: "xmark.circle.fill")
                                            .font(.caption)
                                            .foregroundStyle(palette.muted.swiftUIColor)
                                    }
                                }
                                .padding(.horizontal, 8)
                                .padding(.vertical, 6)
                                .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                                .overlay(
                                    RoundedRectangle(cornerRadius: 12)
                                        .stroke(palette.border.swiftUIColor, lineWidth: 1)
                                )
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
                HStack(alignment: .bottom, spacing: 8) {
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

                    Button {
                        pasteFromClipboard()
                    } label: {
                        Image(systemName: "doc.on.clipboard")
                            .font(.body.weight(.semibold))
                            .foregroundStyle(pickerFg)
                            .frame(width: 36, height: 36)
                            .background(pickerBg, in: Circle())
                    }
                    .accessibilityLabel("Paste from clipboard")

                    TextField("Message \(bot.name)...", text: $draftText, axis: .vertical)
                        .lineLimit(1...5)
                        .font(.subheadline)
                        .foregroundStyle(palette.ink.swiftUIColor)
                        .padding(.horizontal, 13)
                        .padding(.vertical, 9)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 18))
                        .overlay(RoundedRectangle(cornerRadius: 18).stroke(palette.border.swiftUIColor, lineWidth: 1))

                    Button {
                        let baseText = draftText.trimmingCharacters(in: .whitespacesAndNewlines)
                        let fileNotes = pendingClipboardFiles.map { file in
                            "[Attached file: \(file.filename) (\(ClipboardAssetClassifier.formatByteSize(file.byteCount)))]"
                        }
                        let combinedText = ([baseText] + fileNotes)
                            .filter { !$0.isEmpty }
                            .joined(separator: "\n\n")
                        let attachments = pendingAttachments
                        draftText = ""
                        pendingAttachments = []
                        pendingClipboardFiles = []
                        selectedPhotoItems = []
                        Task {
                            await store.sendChatMessage(botId: bot.id, text: combinedText, attachments: attachments)
                        }
                    } label: {
                        Image(systemName: "arrow.up")
                            .font(.subheadline.weight(.bold))
                            .foregroundStyle(palette.accentInk.swiftUIColor)
                            .frame(width: 36, height: 36)
                            .background(palette.accent.swiftUIColor, in: Circle())
                    }
                    .disabled(
                        draftText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                            && pendingAttachments.isEmpty
                            && pendingClipboardFiles.isEmpty
                    )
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
                HStack(spacing: 12) {
                    if !messages.isEmpty {
                        Menu {
                            Button {
                                copyFullConversation()
                            } label: {
                                Label(
                                    copiedConversation ? "Copied conversation" : "Copy conversation",
                                    systemImage: copiedConversation ? "checkmark" : "doc.on.doc"
                                )
                            }
                        } label: {
                            Image(systemName: copiedConversation ? "checkmark.circle.fill" : "ellipsis.circle")
                                .font(.body)
                                .foregroundStyle(copiedConversation ? palette.okInk.swiftUIColor : palette.ink.swiftUIColor)
                        }
                        .accessibilityLabel("Chat actions")
                    }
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
        }
        .sheet(isPresented: $showInspectorSheet) {
            BotInspectorSheet(store: store, bot: bot)
                .environment(\.eignaPalette, palette)
        }
        .sheet(item: $activeCanvasArtifact) { artifact in
            InteractiveCanvasSheet(
                artifact: artifact,
                revision: canvasRevision,
                language: store.language,
                onRequestChange: { prompt in
                    Task {
                        await store.sendChatMessage(botId: bot.id, text: prompt, attachments: [])
                    }
                }
            )
            .environment(\.eignaPalette, palette)
        }
        .onChange(of: messages.last?.content) { _, newContent in
            guard activeCanvasArtifact != nil,
                  let last = messages.last,
                  last.role == "assistant",
                  !last.isStreaming,
                  let raw = newContent else { return }
            let cleaned = AssistantTurnSanitizer.sanitize(rawContent: raw, existingReasoning: last.reasoningContent)
            if let nextArtifact = CanvasArtifactParser.extract(from: cleaned.content).primaryArtifact {
                activeCanvasArtifact = nextArtifact
                canvasRevision += 1
            }
        }
    }

    private func scrollToBottom(proxy: ScrollViewProxy, animated: Bool) {
        guard !messages.isEmpty else { return }
        DispatchQueue.main.async {
            if animated {
                withAnimation(.easeOut(duration: 0.2)) {
                    proxy.scrollTo("chat-bottom-anchor", anchor: .bottom)
                }
            } else {
                proxy.scrollTo("chat-bottom-anchor", anchor: .bottom)
            }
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
                            .textSelection(.enabled)
                    }
                    .font(.caption.weight(.medium))
                    .foregroundStyle(palette.muted.swiftUIColor)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                }

                let extracted = isUser
                    ? ExtractedChatArtifacts(displayText: cleaned.content, candles: [], documents: [])
                    : CanvasArtifactParser.extract(from: cleaned.content)

                if message.isStreaming && extracted.displayText.isEmpty && extracted.candles.isEmpty {
                    HStack(spacing: 6) {
                        ProgressView().scaleEffect(0.75)
                        Text("Streaming response...")
                            .font(.caption)
                            .foregroundStyle(palette.muted.swiftUIColor)
                    }
                } else if !extracted.displayText.isEmpty {
                    MarkdownMessageView(
                        text: extracted.displayText,
                        textColor: isUser ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor
                    )
                }

                if !isUser && !extracted.candles.isEmpty {
                    VStack(spacing: 10) {
                        ForEach(Array(extracted.candles.enumerated()), id: \.offset) { _, spec in
                            CandlestickChartView(
                                spec: spec,
                                language: store.language,
                                onOpenCanvas: {
                                    canvasRevision = 1
                                    activeCanvasArtifact = .candles(spec)
                                }
                            )
                        }
                    }
                }

                if !isUser && !extracted.documents.isEmpty {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(extracted.documents) { doc in
                                Button {
                                    canvasRevision = 1
                                    activeCanvasArtifact = doc
                                } label: {
                                    HStack(spacing: 6) {
                                        Image(systemName: "arrow.up.left.and.arrow.down.right")
                                            .font(.caption2.weight(.semibold))
                                        Text(doc.title)
                                            .font(.caption.weight(.medium))
                                            .lineLimit(1)
                                        Text(store.t("canvas.openInCanvas"))
                                            .font(.caption2.weight(.semibold))
                                            .foregroundStyle(palette.infoInk.swiftUIColor)
                                    }
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 6)
                                    .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                }

                let webLinks = isUser ? [] : ChatLinkExtractor.extractWebLinks(from: cleaned.content)
                if !webLinks.isEmpty {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(webLinks) { link in
                                Button {
                                    openURL(link.url)
                                } label: {
                                    HStack(spacing: 5) {
                                        Image(systemName: "arrow.up.right.square")
                                            .font(.caption2.weight(.semibold))
                                            .foregroundStyle(palette.muted.swiftUIColor)
                                        Text(link.label)
                                            .font(.caption.weight(.medium))
                                            .lineLimit(1)
                                    }
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 6)
                                    .background(palette.elevated.swiftUIColor, in: Capsule())
                                    .overlay(Capsule().stroke(palette.border.swiftUIColor, lineWidth: 1))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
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

    private func decodeAttachmentImage(_ dataUri: String) -> UIImage? {
        guard let comma = dataUri.firstIndex(of: ",") else { return nil }
        let b64 = String(dataUri[dataUri.index(after: comma)...])
        guard let data = Data(base64Encoded: b64) else { return nil }
        return UIImage(data: data)
    }

    private func pasteFromClipboard() {
        let pb = UIPasteboard.general
        if pb.hasImages, let image = pb.image, let jpegData = image.jpegData(compressionQuality: 0.85) {
            let uri = "data:image/jpeg;base64,\(jpegData.base64EncodedString())"
            pendingAttachments.append(ChatImageAttachment(dataUri: uri, mimeType: "image/jpeg"))
            return
        }

        let utiCandidates: [(String, String, ClipboardAssetKind, String)] = [
            (UTType.mpeg4Movie.identifier, "clipboard-video.mp4", .video, "MP4"),
            (UTType.quickTimeMovie.identifier, "clipboard-video.mov", .video, "MOV"),
            (UTType.movie.identifier, "clipboard-video.mp4", .video, "VIDEO"),
            (UTType.mp3.identifier, "clipboard-audio.mp3", .audio, "MP3"),
            (UTType.wav.identifier, "clipboard-audio.wav", .audio, "WAV"),
            (UTType.audio.identifier, "clipboard-audio.m4a", .audio, "AUDIO"),
            (UTType.pdf.identifier, "clipboard-document.pdf", .document, "PDF"),
        ]
        for (uti, defaultName, kind, badge) in utiCandidates {
            if let data = pb.data(forPasteboardType: uti), !data.isEmpty {
                pendingClipboardFiles.append(
                    PendingClipboardFile(
                        filename: defaultName,
                        kind: kind,
                        byteCount: data.count,
                        badge: badge
                    )
                )
                return
            }
        }

        if let url = pb.url, url.isFileURL {
            let filename = url.lastPathComponent.isEmpty ? "clipboard-file" : url.lastPathComponent
            let kind = ClipboardAssetClassifier.classify(filename: filename)
            let size = (try? FileManager.default.attributesOfItem(atPath: url.path)[.size] as? Int) ?? 0
            if kind == .image, let data = try? Data(contentsOf: url), !data.isEmpty {
                let uri = "data:image/jpeg;base64,\(data.base64EncodedString())"
                pendingAttachments.append(ChatImageAttachment(dataUri: uri, mimeType: "image/jpeg"))
            } else {
                pendingClipboardFiles.append(
                    PendingClipboardFile(
                        filename: filename,
                        kind: kind,
                        byteCount: size,
                        badge: ClipboardAssetClassifier.badgeLabel(filename: filename)
                    )
                )
            }
            return
        }

        if let text = pb.string?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty {
            if draftText.isEmpty {
                draftText = text
            } else {
                draftText += "\n" + text
            }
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
    case secondBrain = "Brain"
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
    @State private var secondBrainTaskDraft = ""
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
                            case .secondBrain: secondBrainTab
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
    private var secondBrainTab: some View {
        VStack(alignment: .leading, spacing: 14) {
            // Tasks & Follow-Ups
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("Second-Brain Follow-Ups")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(palette.muted.swiftUIColor)
                    Spacer()
                    Text("\(store.secondBrain.tasks.filter { !$0.done }.count) open")
                        .font(.caption2.monospaced())
                        .foregroundStyle(palette.muted.swiftUIColor)
                }

                HStack(spacing: 8) {
                    TextField("Quick-add follow-up or idea...", text: $secondBrainTaskDraft)
                        .textFieldStyle(.roundedBorder)
                        .font(.subheadline)
                    Button("Add") {
                        store.addSecondBrainTask(title: secondBrainTaskDraft)
                        secondBrainTaskDraft = ""
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(secondBrainTaskDraft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }

                if store.secondBrain.tasks.isEmpty {
                    Text("No follow-ups yet. Add one above or scan Telegram & calls on Desktop.")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                } else {
                    ForEach(store.secondBrain.tasks) { task in
                        Button {
                            store.toggleSecondBrainTask(id: task.id)
                        } label: {
                            HStack(spacing: 10) {
                                Image(systemName: task.done ? "checkmark.circle.fill" : "circle")
                                    .foregroundStyle(task.done ? Color.green : palette.muted.swiftUIColor)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(task.title)
                                        .font(.subheadline)
                                        .strikethrough(task.done)
                                        .foregroundStyle(task.done ? palette.muted.swiftUIColor : palette.ink.swiftUIColor)
                                    HStack(spacing: 6) {
                                        if let who = task.contactName {
                                            Text(who)
                                                .font(.caption2)
                                                .foregroundStyle(palette.muted.swiftUIColor)
                                        }
                                        Text(task.source)
                                            .font(.caption2.monospaced())
                                            .foregroundStyle(palette.muted.swiftUIColor)
                                    }
                                }
                                Spacer()
                            }
                            .padding(10)
                            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            // Contacts & Relationship Map Summary
            VStack(alignment: .leading, spacing: 8) {
                Text("Contacts & Relationship Map (\(store.secondBrain.contacts.count))")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(palette.muted.swiftUIColor)
                if store.secondBrain.contacts.isEmpty {
                    Text("Pair Telegram and import LinkedIn Connections.csv on Desktop to populate your contact graph.")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                } else {
                    ForEach(store.secondBrain.contacts) { contact in
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text(contact.name)
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                if contact.careerChanged {
                                    Text("NEW ROLE")
                                        .font(.caption2.weight(.semibold))
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(Color.orange.opacity(0.18), in: Capsule())
                                        .foregroundStyle(Color.orange)
                                }
                                Spacer()
                                Text(contact.category.label)
                                    .font(.caption2)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                            if let company = contact.company {
                                Text("\(contact.role ?? "Contact") @ \(company)")
                                    .font(.caption)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                            if !contact.summary.isEmpty {
                                Text(contact.summary)
                                    .font(.caption)
                                    .foregroundStyle(palette.ink.swiftUIColor)
                            }
                        }
                        .padding(10)
                        .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    }
                }
            }

            // Call Notes Summary (Granola-Style)
            if !store.secondBrain.callNotes.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    Text("Call Notes (Granola-Style)")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(palette.muted.swiftUIColor)
                    ForEach(store.secondBrain.callNotes) { note in
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text(note.title)
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                Spacer()
                                Text(note.appSource)
                                    .font(.caption2)
                                    .foregroundStyle(Color.green)
                            }
                            ForEach(note.keyPoints.prefix(3), id: \.self) { point in
                                Text("• \(point)")
                                    .font(.caption)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                        }
                        .padding(10)
                        .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    }
                }
            }
        }
    }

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
                Divider()
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Auto-approve")
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Text("Skip tool permission prompts")
                            .font(.caption)
                            .foregroundStyle(palette.muted.swiftUIColor)
                            .lineLimit(1)
                    }
                    Spacer()
                    let isAutoApprove = store.bots.first(where: { $0.id == bot.id })?.autoApprovePermissions
                        ?? bot.autoApprovePermissions
                    Button {
                        store.setBotAutoApprovePermissions(botId: bot.id, enabled: !isAutoApprove)
                    } label: {
                        HStack(spacing: 5) {
                            if isAutoApprove {
                                Circle()
                                    .fill(palette.accent.swiftUIColor)
                                    .frame(width: 6, height: 6)
                            }
                            Text(isAutoApprove ? "Auto" : "Ask")
                                .font(.caption.weight(.semibold))
                        }
                        .padding(.horizontal, 10)
                        .padding(.vertical, 5)
                        .background(
                            isAutoApprove ? palette.infoBg.swiftUIColor : palette.bg.swiftUIColor,
                            in: Capsule()
                        )
                        .overlay(
                            Capsule().stroke(
                                isAutoApprove ? palette.accent.swiftUIColor.opacity(0.45) : palette.border.swiftUIColor,
                                lineWidth: 1
                            )
                        )
                        .foregroundStyle(isAutoApprove ? palette.ink.swiftUIColor : palette.muted.swiftUIColor)
                    }
                    .buttonStyle(.plain)
                }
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

// MARK: - Inline Candlestick Chart & Interactive Change-Request Canvas (v0.21.0)

public struct CandlestickChartView: View {
    public let spec: CandleChartSpec
    public let language: AppLanguage
    public var plotHeight: CGFloat = 152
    public var interactive: Bool = false
    public var selectedIndex: Int? = nil
    public var showBidAsk: Bool = true
    public var showSpreadGuard: Bool = true
    public var showForecast: Bool = true
    public var onSelectCandle: ((Int) -> Void)? = nil
    public var onOpenCanvas: (() -> Void)? = nil

    @Environment(\.eignaPalette) private var palette
    @Environment(\.colorScheme) private var colorScheme

    private var bullColor: Color { colorScheme == .dark ? Color(red: 0.133, green: 0.773, blue: 0.369) : Color(red: 0.086, green: 0.639, blue: 0.290) }
    private var bearColor: Color { colorScheme == .dark ? Color(red: 0.937, green: 0.267, blue: 0.267) : Color(red: 0.863, green: 0.149, blue: 0.149) }
    private var wellColor: Color { colorScheme == .dark ? Color(red: 0.043, green: 0.055, blue: 0.075) : palette.bg.swiftUIColor }

    private func t(_ key: String) -> String {
        I18nStore.shared.t(key, lang: language)
    }

    public var body: some View {
        let bounds = spec.priceBounds(showBidAsk: showBidAsk, showForecast: showForecast)
        let midPrice = (bounds.min + bounds.max) * 0.5

        VStack(alignment: .leading, spacing: 8) {
            if onOpenCanvas != nil {
                HStack(alignment: .center, spacing: 6) {
                    Text(spec.symbol)
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(palette.ink.swiftUIColor)
                    Text(spec.timeframe)
                        .font(.system(.caption2, design: .monospaced))
                        .foregroundStyle(palette.muted.swiftUIColor)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 6))
                    Text(CanvasArtifactParser.formatPrice(spec.lastClose))
                        .font(.system(.subheadline, design: .monospaced).weight(.semibold))
                        .foregroundStyle(palette.ink.swiftUIColor)
                    if let pct = spec.changePct {
                        let up = pct >= 0
                        Text(String(format: "%+.2f%%", pct))
                            .font(.system(.caption2, design: .monospaced).weight(.semibold))
                            .foregroundStyle(up ? bullColor : bearColor)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background((up ? bullColor : bearColor).opacity(0.14), in: RoundedRectangle(cornerRadius: 6))
                    }
                    Spacer(minLength: 4)
                    if let openAction = onOpenCanvas {
                        Button(action: openAction) {
                            HStack(spacing: 4) {
                                Image(systemName: "arrow.up.left.and.arrow.down.right")
                                    .font(.caption2.weight(.semibold))
                                Text(t("canvas.openInCanvas"))
                                    .font(.caption2.weight(.semibold))
                            }
                            .padding(.horizontal, 9)
                            .padding(.vertical, 5)
                            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 8))
                            .overlay(RoundedRectangle(cornerRadius: 8).stroke(palette.border.swiftUIColor, lineWidth: 1))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            if spec.effectiveSpreadPct != nil || spec.bid != nil || spec.ask != nil {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        if let sp = spec.effectiveSpreadPct {
                            let inGuard = spec.isWithinSpreadGuard ?? true
                            Text(String(format: "Spread %.2f%%", sp))
                                .font(.system(.caption2, design: .monospaced).weight(.medium))
                                .foregroundStyle(inGuard ? bullColor : palette.warnInk.swiftUIColor)
                                .padding(.horizontal, 7)
                                .padding(.vertical, 3)
                                .background((inGuard ? bullColor : palette.warnInk.swiftUIColor).opacity(0.14), in: Capsule())
                        }
                        if let bid = spec.bid {
                            Text("Bid \(CanvasArtifactParser.formatPrice(bid))")
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundStyle(palette.muted.swiftUIColor)
                                .padding(.horizontal, 7)
                                .padding(.vertical, 3)
                                .background(palette.elevated.swiftUIColor, in: Capsule())
                        }
                        if let ask = spec.ask {
                            Text("Ask \(CanvasArtifactParser.formatPrice(ask))")
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundStyle(palette.muted.swiftUIColor)
                                .padding(.horizontal, 7)
                                .padding(.vertical, 3)
                                .background(palette.elevated.swiftUIColor, in: Capsule())
                        }
                    }
                }
            }

            HStack(spacing: 4) {
                GeometryReader { geo in
                    let w = max(geo.size.width, 40)
                    let h = max(geo.size.height, 40)
                    let forecastWidth: CGFloat = (showForecast && spec.hasForecast) ? 34 : 0
                    let plotW = max(w - forecastWidth, 24)
                    let padY: CGFloat = 8
                    let usableH = max(h - padY * 2, 16)
                    let span = max(bounds.max - bounds.min, 1e-9)

                    let yFor: (Double) -> CGFloat = { price in
                        let frac = min(max((bounds.max - price) / span, 0), 1)
                        return padY + CGFloat(frac) * usableH
                    }

                    Canvas { ctx, size in
                        // Subtle horizontal gridlines
                        let gridColor = colorScheme == .dark ? Color.white.opacity(0.08) : Color.black.opacity(0.08)
                        for gy in [padY, size.height * 0.5, size.height - padY] {
                            var p = Path()
                            p.move(to: CGPoint(x: 0, y: gy))
                            p.addLine(to: CGPoint(x: size.width, y: gy))
                            ctx.stroke(p, with: .color(gridColor), lineWidth: 1)
                        }

                        // Spread Guard band
                        if showSpreadGuard {
                            let mid = spec.effectiveMid
                            if mid > 1e-9 {
                                let half = mid * (spec.guardMaxPct / 200.0)
                                let topY = yFor(mid + half)
                                let botY = yFor(mid - half)
                                let rect = CGRect(x: 0, y: topY, width: plotW, height: max(botY - topY, 3))
                                ctx.fill(Path(rect), with: .color(Color.gray.opacity(0.12)))
                            }
                        }

                        // Bid & Ask hairlines
                        if showBidAsk {
                            if let ask = spec.ask {
                                let ay = yFor(ask)
                                var p = Path()
                                p.move(to: CGPoint(x: 0, y: ay))
                                p.addLine(to: CGPoint(x: plotW, y: ay))
                                ctx.stroke(p, with: .color(bearColor.opacity(0.65)), style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
                            }
                            if let bid = spec.bid {
                                let by = yFor(bid)
                                var p = Path()
                                p.move(to: CGPoint(x: 0, y: by))
                                p.addLine(to: CGPoint(x: plotW, y: by))
                                ctx.stroke(p, with: .color(bullColor.opacity(0.65)), style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
                            }
                        }

                        // Candles
                        let count = max(spec.candles.count, 1)
                        let step = plotW / CGFloat(count)
                        let bodyW = min(max(step * 0.62, 3), 12)
                        for (idx, bar) in spec.candles.enumerated() {
                            let cx = (CGFloat(idx) + 0.5) * step
                            let color = bar.isBullish ? bullColor : bearColor
                            if interactive && selectedIndex == idx {
                                let selRect = CGRect(x: cx - step * 0.45, y: 2, width: step * 0.9, height: size.height - 4)
                                ctx.fill(Path(roundedRect: selRect, cornerRadius: 4), with: .color(bullColor.opacity(0.14)))
                                ctx.stroke(Path(roundedRect: selRect, cornerRadius: 4), with: .color(bullColor.opacity(0.65)), lineWidth: 1)
                            }
                            let yHigh = yFor(bar.high)
                            let yLow = yFor(bar.low)
                            var wick = Path()
                            wick.move(to: CGPoint(x: cx, y: yHigh))
                            wick.addLine(to: CGPoint(x: cx, y: max(yLow, yHigh + 2)))
                            ctx.stroke(wick, with: .color(color), lineWidth: 1.5)

                            let yOpen = yFor(bar.open)
                            let yClose = yFor(bar.close)
                            let bodyTop = min(yOpen, yClose)
                            let bodyH = max(abs(yClose - yOpen), 2.5)
                            let bodyRect = CGRect(x: cx - bodyW * 0.5, y: bodyTop, width: bodyW, height: bodyH)
                            ctx.fill(Path(roundedRect: bodyRect, cornerRadius: 2), with: .color(color))
                        }

                        // Forecast cone on right rail
                        if showForecast && spec.hasForecast && forecastWidth > 0 {
                            let p90 = spec.forecastP90 ?? spec.forecastP50 ?? spec.lastClose
                            let p10 = spec.forecastP10 ?? spec.forecastP50 ?? spec.lastClose
                            let p50 = spec.forecastP50 ?? ((p10 + p90) * 0.5)
                            let topY = yFor(max(p90, p10))
                            let botY = yFor(min(p90, p10))
                            let midY = yFor(p50)
                            let fRect = CGRect(x: plotW + 4, y: topY, width: forecastWidth - 8, height: max(botY - topY, 4))
                            ctx.fill(Path(roundedRect: fRect, cornerRadius: 4), with: .color(bullColor.opacity(0.16)))
                            ctx.stroke(Path(roundedRect: fRect, cornerRadius: 4), with: .color(bullColor.opacity(0.45)), lineWidth: 1)
                            var midPath = Path()
                            midPath.move(to: CGPoint(x: plotW + 4, y: midY))
                            midPath.addLine(to: CGPoint(x: plotW + forecastWidth - 4, y: midY))
                            ctx.stroke(midPath, with: .color(bullColor), lineWidth: 2)
                        }
                    }
                    .contentShape(Rectangle())
                    .gesture(
                        DragGesture(minimumDistance: 0)
                            .onEnded { value in
                                guard interactive, !spec.candles.isEmpty else { return }
                                let clampedX = min(max(value.location.x, 0), plotW - 1)
                                let idx = Int((clampedX / plotW) * CGFloat(spec.candles.count))
                                if spec.candles.indices.contains(idx) {
                                    onSelectCandle?(idx)
                                }
                            }
                    )
                }
                .frame(height: plotHeight)

                VStack(alignment: .trailing) {
                    Text(CanvasArtifactParser.formatPrice(bounds.max))
                    Spacer()
                    Text(CanvasArtifactParser.formatPrice(midPrice))
                    Spacer()
                    Text(CanvasArtifactParser.formatPrice(bounds.min))
                }
                .font(.system(size: 9.5, design: .monospaced))
                .foregroundStyle(palette.muted.swiftUIColor)
                .frame(width: 52, height: plotHeight)
            }
            .padding(8)
            .background(wellColor, in: RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

            HStack {
                Text(spec.candles.first?.label ?? "")
                Spacer()
                Text(spec.candles.indices.contains(spec.candles.count / 2) ? spec.candles[spec.candles.count / 2].label : "")
                Spacer()
                Text(spec.candles.last?.label ?? "")
            }
            .font(.system(size: 9.5, design: .monospaced))
            .foregroundStyle(palette.muted.swiftUIColor)
            .padding(.trailing, 54)
        }
        .padding(11)
        .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }
}

public struct InteractiveCanvasSheet: View {
    public let artifact: CanvasArtifact
    public let revision: Int
    public let language: AppLanguage
    public let onRequestChange: (String) -> Void

    @Environment(\.eignaPalette) private var palette
    @Environment(\.dismiss) private var dismiss

    @State private var selectedCandle: Int? = nil
    @State private var selectedLine: Int? = nil
    @State private var showBidAsk = true
    @State private var showSpreadGuard = true
    @State private var showForecast = true
    @State private var changeInstruction = ""

    private func t(_ key: String) -> String {
        I18nStore.shared.t(key, lang: language)
    }

    private func submitChange(_ instruction: String) {
        let trimmed = instruction.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        let prompt = CanvasArtifactParser.buildChangePrompt(
            artifact: artifact,
            selectedCandle: selectedCandle,
            selectedLine: selectedLine,
            showBidAsk: showBidAsk,
            showSpreadGuard: showSpreadGuard,
            showForecast: showForecast,
            instruction: trimmed
        )
        changeInstruction = ""
        onRequestChange(prompt)
    }

    public var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        switch artifact {
                        case .candles(let spec):
                            // Overlay toggle chips
                            ScrollView(.horizontal, showsIndicators: false) {
                                HStack(spacing: 8) {
                                    overlayToggle(t("canvas.spreadGuard"), isOn: $showSpreadGuard)
                                    overlayToggle(t("canvas.forecast"), isOn: $showForecast)
                                    overlayToggle(t("canvas.bidAsk"), isOn: $showBidAsk)
                                }
                            }

                            CandlestickChartView(
                                spec: spec,
                                language: language,
                                plotHeight: 230,
                                interactive: true,
                                selectedIndex: selectedCandle,
                                showBidAsk: showBidAsk,
                                showSpreadGuard: showSpreadGuard,
                                showForecast: showForecast,
                                onSelectCandle: { idx in
                                    selectedCandle = (selectedCandle == idx) ? nil : idx
                                }
                            )

                            if let bar = selectedCandle.flatMap({ spec.candles.indices.contains($0) ? spec.candles[$0] : nil }) ?? spec.candles.last {
                                HStack(spacing: 8) {
                                    Text(bar.label)
                                        .font(.system(.caption, design: .monospaced).weight(.semibold))
                                        .foregroundStyle(palette.ink.swiftUIColor)
                                    Text("O \(CanvasArtifactParser.formatPrice(bar.open)) · H \(CanvasArtifactParser.formatPrice(bar.high)) · L \(CanvasArtifactParser.formatPrice(bar.low)) · C \(CanvasArtifactParser.formatPrice(bar.close))")
                                        .font(.system(.caption, design: .monospaced))
                                        .foregroundStyle(palette.muted.swiftUIColor)
                                        .lineLimit(1)
                                        .minimumScaleFactor(0.8)
                                    Spacer(minLength: 0)
                                }
                                .padding(10)
                                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                                .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))
                            }

                        case .document(_, let lang, let body):
                            HStack {
                                if let lang {
                                    StatusPill(lang, bg: palette.elevated.swiftUIColor, fg: palette.muted.swiftUIColor)
                                }
                                Spacer()
                                Button {
                                    UIPasteboard.general.string = body
                                } label: {
                                    Text(t("canvas.copy"))
                                        .font(.caption.weight(.semibold))
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 5)
                                        .background(palette.elevated.swiftUIColor, in: Capsule())
                                        .foregroundStyle(palette.ink.swiftUIColor)
                                }
                            }

                            let lines = body.components(separatedBy: .newlines)
                            VStack(alignment: .leading, spacing: 2) {
                                ForEach(Array(lines.prefix(160).enumerated()), id: \.offset) { idx, line in
                                    let focused = selectedLine == idx
                                    Button {
                                        selectedLine = focused ? nil : idx
                                    } label: {
                                        HStack(alignment: .top, spacing: 8) {
                                            Text(String(format: "%2d", idx + 1))
                                                .font(.system(.caption2, design: .monospaced))
                                                .foregroundStyle(palette.muted.swiftUIColor)
                                                .frame(width: 24, alignment: .trailing)
                                            Text(line.isEmpty ? " " : line)
                                                .font(.system(.caption, design: .monospaced))
                                                .foregroundStyle(focused ? palette.infoInk.swiftUIColor : palette.ink.swiftUIColor)
                                                .frame(maxWidth: .infinity, alignment: .leading)
                                        }
                                        .padding(.horizontal, 8)
                                        .padding(.vertical, 3)
                                        .background(focused ? palette.infoBg.swiftUIColor : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                            .padding(10)
                            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                            .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
                        }

                        // Quick 1-click change chips
                        let chips: [(String, String)] = artifact.isCandles
                            ? [
                                (t("canvas.chipTightenSpread"), "Tighten spread toward 1.8% inside the 1.0%–5.0% Spread Guard."),
                                (t("canvas.chipWidenOffHours"), "Widen off-hours spread and risk buffer while staying within the guard."),
                                (t("canvas.chipAdjustSkew"), "Adjust inventory skew based on recent momentum and mid reference."),
                                (t("canvas.chipSwitchTimeframe"), "Switch timeframe to 1h candles and refresh the forecast cone."),
                            ]
                            : [
                                (t("canvas.chipSimplify"), "Simplify this configuration while preserving all essential fields."),
                                (t("canvas.chipAddRiskChecks"), "Add explicit spread guard and risk limit checks."),
                                (t("canvas.chipExplainDiff"), "Summarize the key parameters and highlight any risk edge cases."),
                            ]

                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 8) {
                                ForEach(chips, id: \.0) { label, promptText in
                                    Button {
                                        submitChange(promptText)
                                    } label: {
                                        Text(label)
                                            .font(.caption.weight(.medium))
                                            .padding(.horizontal, 11)
                                            .padding(.vertical, 6)
                                            .background(palette.surface.swiftUIColor, in: Capsule())
                                            .overlay(Capsule().stroke(palette.border.swiftUIColor, lineWidth: 1))
                                            .foregroundStyle(palette.ink.swiftUIColor)
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }
                    }
                    .padding(16)
                }

                // Change-request input bar
                HStack(spacing: 10) {
                    TextField(t("canvas.askPlaceholder"), text: $changeInstruction)
                        .font(.subheadline)
                        .foregroundStyle(palette.ink.swiftUIColor)
                        .padding(.horizontal, 13)
                        .padding(.vertical, 9)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                        .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
                        .onSubmit {
                            submitChange(changeInstruction)
                        }

                    Button {
                        submitChange(changeInstruction)
                    } label: {
                        Text(t("canvas.requestChange"))
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                            .foregroundStyle(palette.accentInk.swiftUIColor)
                    }
                    .disabled(changeInstruction.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
                .padding(12)
                .background(palette.surface.swiftUIColor)
                .overlay(alignment: .top) {
                    Divider().overlay(palette.border.swiftUIColor)
                }
            }
            .background(palette.bg.swiftUIColor.ignoresSafeArea())
            .navigationTitle("\(artifact.title) · v\(max(revision, 1))")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button(t("common.close")) { dismiss() }
                }
            }
        }
    }

    private func overlayToggle(_ title: String, isOn: Binding<Bool>) -> some View {
        Button {
            isOn.wrappedValue.toggle()
        } label: {
            Text(title)
                .font(.caption.weight(.semibold))
                .padding(.horizontal, 11)
                .padding(.vertical, 6)
                .background(
                    isOn.wrappedValue ? palette.accent.swiftUIColor : palette.surface.swiftUIColor,
                    in: Capsule()
                )
                .overlay(Capsule().stroke(isOn.wrappedValue ? palette.accent.swiftUIColor : palette.border.swiftUIColor, lineWidth: 1))
                .foregroundStyle(isOn.wrappedValue ? palette.accentInk.swiftUIColor : palette.muted.swiftUIColor)
        }
        .buttonStyle(.plain)
    }
}
