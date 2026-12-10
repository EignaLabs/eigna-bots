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

/// Clean QR-Only Channel Pairing sheet for WhatsApp, Signal, and Telegram.
/// Auto-generates QR codes immediately on open and tab switch; DM policy and allowlist controls
/// live inside a collapsed `DisclosureGroup("Advanced")`.
public struct ChannelPairingSheet: View {
    @Bindable var store: AppStore
    public let botId: String
    @State private var advancedExpanded = false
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
        store.bots.first(where: { $0.id == botId })?.name ?? "Bot"
    }

    private var channels: [ChannelState] {
        store.vmChannelsByBot[botId] ?? []
    }

    private var current: ChannelState {
        channels.first(where: { $0.channel.lowercased() == selectedChannel.lowercased() })
            ?? ChannelState(channel: selectedChannel)
    }

    private var scanLine: String {
        switch selectedChannel {
        case "signal":
            "Open Signal -> Settings -> Linked Devices"
        case "telegram":
            "Open Telegram -> Settings -> Devices -> Link Desktop Device"
        default:
            "Open WhatsApp -> Linked Devices -> Link a Device"
        }
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                palette.bg.swiftUIColor.ignoresSafeArea()
                ScrollView {
                    VStack(spacing: 16) {
                        channelTabs
                        qrOnlyBody
                        advancedDisclosure
                    }
                    .padding(16)
                }
            }
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .principal) {
                    HStack(spacing: 6) {
                        Text("Channels")
                            .font(.headline)
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Text(botName)
                            .font(.caption2.weight(.medium))
                            .foregroundStyle(palette.muted.swiftUIColor)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3)
                            .background(palette.surface.swiftUIColor, in: Capsule())
                    }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Close") {
                        store.channelPairingBotId = nil
                        dismiss()
                    }
                    .fontWeight(.semibold)
                }
            }
            .task(id: "\(botId)-\(selectedChannel)") {
                await store.refreshChannels(botId: botId)
                let updated = (store.vmChannelsByBot[botId] ?? [])
                    .first(where: { $0.channel.lowercased() == selectedChannel.lowercased() })
                let hasQR = !(updated?.qr?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true)
                if updated?.status != "connected" && !hasQR && !store.channelPairingBusy {
                    await store.startChannelPair(
                        botId: botId,
                        channel: selectedChannel,
                        forceRefresh: false
                    )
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

    private var channelTabs: some View {
        HStack(spacing: 4) {
            channelPill(slug: "whatsapp", title: "WhatsApp", icon: "message.fill")
            channelPill(slug: "signal", title: "Signal", icon: "lock.bubble.fill")
            channelPill(slug: "telegram", title: "Telegram", icon: "paperplane.fill")
        }
        .padding(4)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
        .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    private func channelPill(slug: String, title: String, icon: String) -> some View {
        let active = selectedChannel == slug
        let isConnected = channels.first(where: { $0.channel.lowercased() == slug })?.status == "connected"

        return Button {
            store.channelPairingSelectedChannel = slug
            store.channelPairingError = nil
        } label: {
            HStack(spacing: 5) {
                Image(systemName: icon)
                    .font(.caption2.weight(.semibold))
                Text(title)
                    .font(.caption.weight(active ? .semibold : .medium))
                    .lineLimit(1)
                if isConnected {
                    Circle()
                        .fill(palette.okInk.swiftUIColor)
                        .frame(width: 6, height: 6)
                }
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity)
            .background(
                active ? palette.elevated.swiftUIColor : Color.clear,
                in: RoundedRectangle(cornerRadius: 9)
            )
            .foregroundStyle(active ? palette.ink.swiftUIColor : palette.muted.swiftUIColor)
        }
        .buttonStyle(.plain)
    }

    private var qrOnlyBody: some View {
        VStack(spacing: 14) {
            if current.status == "connected" {
                VStack(spacing: 12) {
                    StatusPill(
                        "Connected",
                        bg: palette.okBg.swiftUIColor,
                        fg: palette.okInk.swiftUIColor,
                        icon: "checkmark.circle.fill"
                    )
                    if let identity = current.linkedIdentity?.trimmingCharacters(in: .whitespacesAndNewlines),
                       !identity.isEmpty {
                        Text(identity)
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(palette.ink.swiftUIColor)
                    }
                    Button {
                        Task {
                            await store.sendChannelAction(
                                botId: botId,
                                channel: selectedChannel,
                                request: ChannelActionRequest(action: "logout")
                            )
                        }
                    } label: {
                        Text("Unlink")
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 14)
                            .padding(.vertical, 7)
                            .background(palette.dangerBg.swiftUIColor, in: Capsule())
                            .foregroundStyle(palette.dangerInk.swiftUIColor)
                    }
                    .padding(.top, 2)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 20)
            } else {
                let errText = store.channelPairingError ?? current.lastError
                if let qrRaw = current.qr?.trimmingCharacters(in: .whitespacesAndNewlines),
                   !qrRaw.isEmpty,
                   let qrImage = NativeQRCodeRenderer.renderUIImage(from: qrRaw, scale: 10.0) {
                    Image(uiImage: qrImage)
                        .interpolation(.none)
                        .resizable()
                        .scaledToFit()
                        .frame(width: 212, height: 212)
                        .padding(16)
                        .background(Color.white, in: RoundedRectangle(cornerRadius: 16))
                        .overlay(
                            RoundedRectangle(cornerRadius: 16)
                                .stroke(palette.border.swiftUIColor, lineWidth: 1)
                        )
                } else {
                    VStack(spacing: 10) {
                        if store.channelPairingBusy {
                            ProgressView()
                        } else {
                            Image(systemName: "qrcode")
                                .font(.system(size: 32))
                                .foregroundStyle(palette.muted.swiftUIColor)
                        }
                        Text(
                            store.channelPairingBusy
                                ? "Generating QR code..."
                                : (errText?.isEmpty == false ? errText! : "Waiting for QR code...")
                        )
                        .font(.caption)
                        .multilineTextAlignment(.center)
                        .foregroundStyle(
                            errText?.isEmpty == false && !store.channelPairingBusy
                                ? palette.dangerInk.swiftUIColor
                                : palette.muted.swiftUIColor
                        )
                        .fixedSize(horizontal: false, vertical: true)
                    }
                    .padding(18)
                    .frame(width: 244, height: 244)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
                    .overlay(
                        RoundedRectangle(cornerRadius: 16)
                            .stroke(palette.border.swiftUIColor, lineWidth: 1)
                    )
                }

                Button {
                    Task {
                        await store.startChannelPair(
                            botId: botId,
                            channel: selectedChannel,
                            forceRefresh: true
                        )
                    }
                } label: {
                    Text(store.channelPairingBusy ? "Refreshing QR..." : "Refresh QR")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(palette.muted.swiftUIColor)
                }
                .disabled(store.channelPairingBusy)

                Text(scanLine)
                    .font(.caption)
                    .multilineTextAlignment(.center)
                    .foregroundStyle(palette.muted.swiftUIColor)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    private var advancedDisclosure: some View {
        DisclosureGroup(isExpanded: $advancedExpanded) {
            VStack(alignment: .leading, spacing: 14) {
                HStack(alignment: .top, spacing: 8) {
                    Image(systemName: "lock.shield.fill")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(palette.okInk.swiftUIColor)
                    Text("Needs you enforced · Outbound sends always ask you first")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(palette.okInk.swiftUIColor)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(palette.okBg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))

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

                if !current.pairingRequests.isEmpty {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("PENDING REQUESTS")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(palette.muted.swiftUIColor)
                        ForEach(current.pairingRequests) { req in
                            HStack(spacing: 8) {
                                Text(req.code)
                                    .font(.system(.caption, design: .monospaced).weight(.bold))
                                    .padding(.horizontal, 7)
                                    .padding(.vertical, 3)
                                    .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 6))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                Text(req.senderLabel.isEmpty ? req.senderId : req.senderLabel)
                                    .font(.caption.weight(.medium))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                    .lineLimit(1)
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
                                .padding(.horizontal, 8)
                                .padding(.vertical, 5)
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
                                .padding(.vertical, 5)
                                .background(palette.dangerBg.swiftUIColor, in: Capsule())
                                .foregroundStyle(palette.dangerInk.swiftUIColor)
                            }
                            .padding(8)
                            .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        }
                    }
                }

                if !current.allowFrom.isEmpty {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("APPROVED ALLOWLIST")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(palette.muted.swiftUIColor)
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
            .padding(.top, 12)
        } label: {
            HStack(spacing: 6) {
                Text("Advanced")
                    .font(.caption.weight(.medium))
                    .foregroundStyle(palette.muted.swiftUIColor)
                if !current.pairingRequests.isEmpty {
                    Text("\(current.pairingRequests.count)")
                        .font(.caption2.weight(.semibold))
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(palette.warnBg.swiftUIColor, in: Capsule())
                        .foregroundStyle(palette.warnInk.swiftUIColor)
                }
            }
        }
        .tint(palette.muted.swiftUIColor)
        .padding(14)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }
}
