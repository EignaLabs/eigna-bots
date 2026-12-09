import CoreImage
import CoreImage.CIFilterBuiltins
import SwiftUI
import UIKit

/// Pure native CoreImage QR renderer with nearest-neighbor crisp scaling for instant phone scanning.
public enum NativeQRCodeRenderer {
    private static let context = CIContext()

    public static func renderUIImage(from payload: String, scale: CGFloat = 10.0) -> UIImage? {
        let trimmed = payload.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, let data = trimmed.data(using: .utf8) else { return nil }
        let filter = CIFilter.qrCodeGenerator()
        filter.message = data
        filter.correctionLevel = "M"
        guard let output = filter.outputImage else { return nil }
        let clampedScale = max(2.0, min(20.0, scale))
        let transformed = output.transformed(by: CGAffineTransform(scaleX: clampedScale, y: clampedScale))
        guard let cgImage = context.createCGImage(transformed, from: transformed.extent) else {
            return nil
        }
        return UIImage(cgImage: cgImage)
    }
}

/// OpenClaw-style Native QR Channel Pairing sheet for WhatsApp, Signal, and Telegram.
public struct ChannelPairingSheet: View {
    @Bindable var store: AppStore
    public let botId: String
    @Environment(\.eignaPalette) private var palette
    @Environment(\.dismiss) private var dismiss

    public init(store: AppStore, botId: String) {
        self.store = store
        self.botId = botId
    }

    private var selectedChannel: String {
        store.channelPairingSelectedChannel
    }

    private var botName: String {
        store.bots.first(where: { $0.id == botId })?.name ?? "Cloud Bot"
    }

    private var channels: [ChannelState] {
        store.vmChannelsByBot[botId] ?? []
    }

    private var current: ChannelState {
        channels.first(where: { $0.channel.lowercased() == selectedChannel.lowercased() })
            ?? ChannelState(channel: selectedChannel)
    }

    private var isQRChannel: Bool {
        selectedChannel == "whatsapp" || selectedChannel == "signal"
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                palette.bg.swiftUIColor.ignoresSafeArea()
                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        // Channel selector pills
                        channelSelector

                        if let err = store.channelPairingError ?? current.lastError, !err.isEmpty {
                            Text(err)
                                .font(.caption)
                                .foregroundStyle(palette.dangerInk.swiftUIColor)
                                .padding(12)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .background(palette.dangerBg.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                        }

                        // Device pairing card
                        devicePairingCard

                        // OpenClaw-style Pairing Security & Sender Approvals
                        securityPanelCard
                    }
                    .padding(16)
                }
            }
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .principal) {
                    VStack(spacing: 1) {
                        Text("Channel Pairing")
                            .font(.headline)
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Text(botName)
                            .font(.caption2.weight(.medium))
                            .foregroundStyle(palette.muted.swiftUIColor)
                    }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") {
                        store.channelPairingBotId = nil
                        dismiss()
                    }
                    .fontWeight(.semibold)
                }
            }
            .task(id: "\(botId)-\(selectedChannel)-\(current.status)") {
                while current.status == "awaiting_scan" && !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(3))
                    if Task.isCancelled { break }
                    await store.refreshChannels(botId: botId)
                }
            }
        }
    }

    private var channelSelector: some View {
        HStack(spacing: 8) {
            channelPill(slug: "whatsapp", title: "WhatsApp", subtitle: "QR Device", icon: "message.fill")
            channelPill(slug: "signal", title: "Signal", subtitle: "QR Device", icon: "lock.bubble.fill")
            channelPill(slug: "telegram", title: "Telegram", subtitle: "Bot Pair", icon: "paperplane.fill")
        }
    }

    private func channelPill(slug: String, title: String, subtitle: String, icon: String) -> some View {
        let active = selectedChannel == slug
        let status = channels.first(where: { $0.channel.lowercased() == slug })?.status ?? "disconnected"
        let dotColor: Color = switch status {
        case "connected": palette.okInk.swiftUIColor
        case "awaiting_scan": palette.warnInk.swiftUIColor
        case "error": palette.dangerInk.swiftUIColor
        default: palette.muted.swiftUIColor.opacity(0.5)
        }

        return Button {
            store.channelPairingSelectedChannel = slug
            store.channelPairingError = nil
        } label: {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Image(systemName: icon)
                        .font(.caption.weight(.semibold))
                    Spacer(minLength: 2)
                    Circle()
                        .fill(dotColor)
                        .frame(width: 7, height: 7)
                }
                Text(title)
                    .font(.caption.weight(.semibold))
                    .lineLimit(1)
                Text(subtitle)
                    .font(.caption2)
                    .foregroundStyle(active ? palette.accentInk.swiftUIColor.opacity(0.8) : palette.muted.swiftUIColor)
                    .lineLimit(1)
            }
            .padding(10)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                active ? palette.accent.swiftUIColor : palette.surface.swiftUIColor,
                in: RoundedRectangle(cornerRadius: 12)
            )
            .foregroundStyle(active ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor)
            .overlay(
                RoundedRectangle(cornerRadius: 12)
                    .stroke(active ? palette.accent.swiftUIColor : palette.border.swiftUIColor, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
    }

    private var devicePairingCard: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                statusPill
                Spacer()
                if current.status == "connected" {
                    Button {
                        Task {
                            await store.sendChannelAction(
                                botId: botId,
                                channel: selectedChannel,
                                request: ChannelActionRequest(action: "logout")
                            )
                        }
                    } label: {
                        Text("Unlink device")
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(palette.dangerBg.swiftUIColor, in: Capsule())
                            .foregroundStyle(palette.dangerInk.swiftUIColor)
                    }
                }
            }

            if isQRChannel {
                VStack(spacing: 12) {
                    if let qrRaw = current.qr?.trimmingCharacters(in: .whitespacesAndNewlines),
                       !qrRaw.isEmpty,
                       let qrImage = NativeQRCodeRenderer.renderUIImage(from: qrRaw, scale: 10.0) {
                        Image(uiImage: qrImage)
                            .interpolation(.none)
                            .resizable()
                            .scaledToFit()
                            .frame(width: 210, height: 210)
                            .padding(14)
                            .background(Color.white, in: RoundedRectangle(cornerRadius: 16))
                            .overlay(
                                RoundedRectangle(cornerRadius: 16)
                                    .stroke(palette.border.swiftUIColor, lineWidth: 1)
                            )
                    } else {
                        VStack(spacing: 8) {
                            Image(systemName: current.status == "connected" ? "checkmark.seal.fill" : "qrcode")
                                .font(.system(size: 36))
                                .foregroundStyle(
                                    current.status == "connected"
                                        ? palette.okInk.swiftUIColor
                                        : palette.muted.swiftUIColor
                                )
                            Text(
                                current.status == "connected"
                                    ? "Linked and active inside your Bot's microVM."
                                    : "Generate a fresh QR code to pair your device directly."
                            )
                            .font(.caption)
                            .multilineTextAlignment(.center)
                            .foregroundStyle(palette.muted.swiftUIColor)
                        }
                        .frame(width: 220, height: 180)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
                        .overlay(
                            RoundedRectangle(cornerRadius: 16)
                                .stroke(palette.border.swiftUIColor, lineWidth: 1)
                        )
                    }

                    HStack(spacing: 10) {
                        Button {
                            Task {
                                await store.startChannelPair(
                                    botId: botId,
                                    channel: selectedChannel,
                                    forceRefresh: true
                                )
                            }
                        } label: {
                            Label(
                                store.channelPairingBusy
                                    ? "Generating..."
                                    : (current.status == "awaiting_scan" ? "Refresh QR" : "Generate QR Code"),
                                systemImage: "arrow.clockwise"
                            )
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 14)
                            .padding(.vertical, 9)
                            .background(palette.accent.swiftUIColor, in: Capsule())
                            .foregroundStyle(palette.accentInk.swiftUIColor)
                        }
                        .disabled(store.channelPairingBusy)

                        if current.status == "awaiting_scan" {
                            Text("Auto-syncs every 3s")
                                .font(.caption2)
                                .foregroundStyle(palette.muted.swiftUIColor)
                        }
                    }
                }
                .frame(maxWidth: .infinity)

                Text(
                    selectedChannel == "signal"
                        ? "1. Open Signal -> 2. Settings -> Linked Devices -> 3. Tap Link New Device and scan."
                        : "1. Open WhatsApp -> 2. Settings -> Linked Devices -> 3. Tap Link a Device and scan."
                )
                .font(.caption)
                .foregroundStyle(palette.muted.swiftUIColor)

                if selectedChannel == "whatsapp" {
                    Text("Enterprise WhatsApp accounts can also use WhatsApp Business Tools MCP & Cloud API in Plugins.")
                        .font(.caption2)
                        .foregroundStyle(palette.muted.swiftUIColor)
                        .padding(10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                }
            } else {
                VStack(alignment: .leading, spacing: 8) {
                    Text("Telegram Bot Pairing")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(palette.ink.swiftUIColor)
                    Text("Configure your BotFather token in Plugins. Incoming senders follow the DM Policy and sender approval queue below.")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                }
            }
        }
        .padding(14)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    @ViewBuilder
    private var statusPill: some View {
        switch current.status {
        case "connected":
            let label = current.linkedIdentity.map { "Linked · \($0)" } ?? "Linked"
            StatusPill(label, bg: palette.okBg.swiftUIColor, fg: palette.okInk.swiftUIColor, icon: "checkmark.circle.fill")
        case "awaiting_scan":
            let label = current.qrVersion > 0 ? "Awaiting scan · QR v\(current.qrVersion)" : "Awaiting scan"
            StatusPill(label, bg: palette.warnBg.swiftUIColor, fg: palette.warnInk.swiftUIColor, icon: "qrcode.viewfinder")
        case "error":
            StatusPill("Error", bg: palette.dangerBg.swiftUIColor, fg: palette.dangerInk.swiftUIColor, icon: "exclamationmark.triangle.fill")
        default:
            StatusPill("Disconnected", bg: palette.elevated.swiftUIColor, fg: palette.muted.swiftUIColor, icon: "circle.dashed")
        }
    }

    private var securityPanelCard: some View {
        VStack(alignment: .leading, spacing: 14) {
            // Mandatory Needs You outbound approval guard
            HStack(spacing: 8) {
                Image(systemName: "lock.shield.fill")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(palette.okInk.swiftUIColor)
                Text("Needs you enforced · Outbound sends always ask you first")
                    .font(.caption.weight(.medium))
                    .foregroundStyle(palette.okInk.swiftUIColor)
            }
            .padding(10)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(palette.okBg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))

            // DM Policy selector
            VStack(alignment: .leading, spacing: 8) {
                Text("DM POLICY")
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(palette.muted.swiftUIColor)
                Picker(
                    "DM Policy",
                    selection: Binding(
                        get: { current.dmPolicy },
                        set: { nextPolicy in
                            Task {
                                await store.sendChannelAction(
                                    botId: botId,
                                    channel: selectedChannel,
                                    request: ChannelActionRequest(
                                        action: "set_policy",
                                        dmPolicy: nextPolicy,
                                        allowFrom: current.allowFrom
                                    )
                                )
                            }
                        }
                    )
                ) {
                    Text("Pairing").tag("pairing")
                    Text("Allowlist").tag("allowlist")
                    Text("Disabled").tag("disabled")
                }
                .pickerStyle(.segmented)
            }

            // Pending Pairing Requests
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("PENDING PAIRING REQUESTS")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(palette.muted.swiftUIColor)
                    Spacer()
                    StatusPill(
                        "\(current.pairingRequests.count) pending",
                        bg: current.pairingRequests.isEmpty ? palette.elevated.swiftUIColor : palette.warnBg.swiftUIColor,
                        fg: current.pairingRequests.isEmpty ? palette.muted.swiftUIColor : palette.warnInk.swiftUIColor
                    )
                }

                if current.pairingRequests.isEmpty {
                    Text("No pending requests. Unknown senders receive a 6-character code to approve here.")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                        .padding(10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                } else {
                    ForEach(current.pairingRequests) { req in
                        HStack(spacing: 10) {
                            Text(req.code)
                                .font(.system(.caption, design: .monospaced).weight(.bold))
                                .padding(.horizontal, 8)
                                .padding(.vertical, 4)
                                .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 6))
                                .foregroundStyle(palette.ink.swiftUIColor)

                            VStack(alignment: .leading, spacing: 1) {
                                Text(req.senderLabel.isEmpty ? req.senderId : req.senderLabel)
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                    .lineLimit(1)
                                Text(req.senderId)
                                    .font(.system(.caption2, design: .monospaced))
                                    .foregroundStyle(palette.muted.swiftUIColor)
                                    .lineLimit(1)
                            }

                            Spacer(minLength: 4)

                            Button("Approve") {
                                Task {
                                    await store.sendChannelAction(
                                        botId: botId,
                                        channel: selectedChannel,
                                        request: ChannelActionRequest(action: "approve", code: req.code)
                                    )
                                }
                            }
                            .font(.caption2.weight(.semibold))
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(palette.okBg.swiftUIColor, in: Capsule())
                            .foregroundStyle(palette.okInk.swiftUIColor)

                            Button("Dismiss") {
                                Task {
                                    await store.sendChannelAction(
                                        botId: botId,
                                        channel: selectedChannel,
                                        request: ChannelActionRequest(action: "dismiss", code: req.code)
                                    )
                                }
                            }
                            .font(.caption2.weight(.medium))
                            .padding(.horizontal, 8)
                            .padding(.vertical, 6)
                            .background(palette.dangerBg.swiftUIColor, in: Capsule())
                            .foregroundStyle(palette.dangerInk.swiftUIColor)
                        }
                        .padding(10)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    }
                }
            }

            // Approved Allowlist chips
            VStack(alignment: .leading, spacing: 8) {
                Text("APPROVED ALLOWLIST (\(current.allowFrom.count))")
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(palette.muted.swiftUIColor)
                if current.allowFrom.isEmpty {
                    Text("No approved senders yet.")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                } else {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 6) {
                            ForEach(current.allowFrom, id: \.self) { sender in
                                Button {
                                    let updated = current.allowFrom.filter { $0 != sender }
                                    Task {
                                        await store.sendChannelAction(
                                            botId: botId,
                                            channel: selectedChannel,
                                            request: ChannelActionRequest(
                                                action: "set_policy",
                                                dmPolicy: current.dmPolicy,
                                                allowFrom: updated
                                            )
                                        )
                                    }
                                } label: {
                                    HStack(spacing: 4) {
                                        Text(sender)
                                            .font(.system(.caption2, design: .monospaced))
                                        Image(systemName: "xmark")
                                            .font(.system(size: 9, weight: .bold))
                                    }
                                    .padding(.horizontal, 9)
                                    .padding(.vertical, 5)
                                    .background(palette.bg.swiftUIColor, in: Capsule())
                                    .overlay(Capsule().stroke(palette.border.swiftUIColor, lineWidth: 1))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                }
                            }
                        }
                    }
                }
            }
        }
        .padding(14)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }
}
