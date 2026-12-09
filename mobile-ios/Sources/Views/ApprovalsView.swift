import SwiftUI

public struct ApprovalsView: View {
    @Bindable var store: AppStore
    @Environment(\.eignaPalette) private var palette

    public init(store: AppStore) {
        self.store = store
    }

    private var pendingItems: [ApprovalItem] {
        store.approvals.filter { $0.decision == .pending }
    }

    private var decidedItems: [ApprovalItem] {
        store.approvals.filter { $0.decision != .pending }
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                palette.bg.swiftUIColor.ignoresSafeArea()

                ScrollView {
                    VStack(alignment: .leading, spacing: 18) {
                        if pendingItems.isEmpty && decidedItems.isEmpty {
                            VStack(spacing: 10) {
                                Image(systemName: "checkmark.shield.fill")
                                    .font(.largeTitle)
                                    .foregroundStyle(palette.okInk.swiftUIColor)
                                Text("All clear")
                                    .font(.headline)
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                Text("External WhatsApp, Telegram, Signal, Zernio, X, Calendar writes, and capital actions always pause here for your approval.")
                                    .font(.caption)
                                    .multilineTextAlignment(.center)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                                    .frame(maxWidth: 290)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 64)
                        } else {
                            if !pendingItems.isEmpty {
                                Text("Waiting for approval (\(pendingItems.count))")
                                    .font(.caption.weight(.semibold))
                                    .textCase(.uppercase)
                                    .tracking(0.6)
                                    .foregroundStyle(palette.muted.swiftUIColor)

                                VStack(spacing: 12) {
                                    ForEach(pendingItems) { item in
                                        approvalCard(item)
                                    }
                                }
                            }

                            if !decidedItems.isEmpty {
                                Text("Recent decisions")
                                    .font(.caption.weight(.semibold))
                                    .textCase(.uppercase)
                                    .tracking(0.6)
                                    .foregroundStyle(palette.muted.swiftUIColor)

                                VStack(spacing: 10) {
                                    ForEach(decidedItems) { item in
                                        approvalCard(item)
                                    }
                                }
                            }
                        }
                    }
                    .padding(16)
                }
            }
            .navigationTitle("Needs You")
            .navigationBarTitleDisplayMode(.large)
        }
    }

    private func approvalCard(_ item: ApprovalItem) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                StatusPill(item.channel, bg: palette.warnBg.swiftUIColor, fg: palette.warnInk.swiftUIColor, icon: "hand.raised.fill")
                Text(item.botName)
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(palette.muted.swiftUIColor)
                Spacer()
                Text(item.createdAt)
                    .font(.caption2)
                    .foregroundStyle(palette.muted.swiftUIColor)
            }

            Text(item.title)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(palette.ink.swiftUIColor)

            Text(item.recipientOrTarget)
                .font(.caption.weight(.medium))
                .foregroundStyle(palette.muted.swiftUIColor)

            Text(item.payloadPreview)
                .font(.caption)
                .foregroundStyle(palette.ink.swiftUIColor)
                .padding(11)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

            Text(item.riskNote)
                .font(.caption2)
                .foregroundStyle(palette.muted.swiftUIColor)

            if item.decision == .pending {
                HStack(spacing: 10) {
                    Button {
                        store.decideApproval(id: item.id, decision: .denied)
                    } label: {
                        Text("Deny")
                            .font(.caption.weight(.semibold))
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 10)
                            .background(palette.dangerBg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                            .foregroundStyle(palette.dangerInk.swiftUIColor)
                    }

                    Button {
                        store.decideApproval(id: item.id, decision: .approved)
                    } label: {
                        Text("Approve & Send")
                            .font(.caption.weight(.semibold))
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 10)
                            .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                            .foregroundStyle(palette.accentInk.swiftUIColor)
                    }
                }
            } else {
                StatusPill(
                    item.decision == .approved ? "Approved" : "Denied",
                    bg: item.decision == .approved ? palette.okBg.swiftUIColor : palette.dangerBg.swiftUIColor,
                    fg: item.decision == .approved ? palette.okInk.swiftUIColor : palette.dangerInk.swiftUIColor
                )
            }
        }
        .padding(14)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }
}
