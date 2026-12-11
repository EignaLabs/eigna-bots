import SwiftUI

public struct ModelsView: View {
    @Bindable var store: AppStore
    @Environment(\.eignaPalette) private var palette

    public init(store: AppStore) {
        self.store = store
    }

    private var baseModels: [EignaModelItem] {
        store.models.filter { $0.tier == .base }
    }

    private var specialistModels: [EignaModelItem] {
        store.models.filter { $0.tier != .base }
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                palette.bg.swiftUIColor.ignoresSafeArea()
                ScrollView {
                    VStack(alignment: .leading, spacing: 20) {
                        if store.models.isEmpty {
                            VStack(spacing: 12) {
                                EignaMarkView(height: 36, color: palette.muted.swiftUIColor)
                                Text("No models loaded yet")
                                    .font(.headline)
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                Text("Pull to refresh your organization's released Eigna models.")
                                    .font(.caption)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 48)
                        } else {
                            if !baseModels.isEmpty {
                                sectionLabel("Eigna Base")
                                VStack(spacing: 10) {
                                    ForEach(baseModels) { model in
                                        modelCard(model)
                                    }
                                }
                            }

                            if !specialistModels.isEmpty {
                                sectionLabel("Organization Specialists")
                                VStack(spacing: 10) {
                                    ForEach(specialistModels) { model in
                                        modelCard(model)
                                    }
                                }
                            }
                        }
                    }
                    .padding(16)
                }
                .refreshable {
                    await store.refreshWorkspace()
                }
            }
            .navigationTitle("Models")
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
                                EignaMarkView(height: 14, color: palette.ink.swiftUIColor)
                                Text(account.orgName)
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                if store.isSwitchingOrg {
                                    ProgressView().scaleEffect(0.65)
                                } else {
                                    Image(systemName: "chevron.down")
                                        .font(.system(size: 9, weight: .bold))
                                        .foregroundStyle(palette.muted.swiftUIColor)
                                }
                            }
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(palette.surface.swiftUIColor, in: Capsule())
                            .overlay(Capsule().stroke(palette.border.swiftUIColor, lineWidth: 1))
                        }
                    }
                }
            }
        }
    }

    private var ncmMetallicBadge: some View {
        Text("✦ NCM")
            .font(.system(size: 10, weight: .bold))
            .tracking(0.4)
            .foregroundStyle(Color(red: 0.99, green: 0.98, blue: 1.0))
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .background(
                LinearGradient(
                    colors: [
                        Color(red: 0.94, green: 0.90, blue: 1.0),
                        Color(red: 0.61, green: 0.48, blue: 1.0),
                        Color(red: 0.23, green: 0.11, blue: 0.48),
                    ],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                ),
                in: Capsule()
            )
            .overlay(
                Capsule()
                    .stroke(
                        LinearGradient(
                            colors: [
                                Color(red: 0.90, green: 0.93, blue: 0.98),
                                Color(red: 0.78, green: 0.70, blue: 1.0),
                                Color(red: 0.37, green: 0.66, blue: 1.0),
                            ],
                            startPoint: .leading,
                            endPoint: .trailing
                        ),
                        lineWidth: 1
                    )
            )
            .shadow(color: Color(red: 0.61, green: 0.48, blue: 1.0).opacity(0.42), radius: 5, y: 1)
    }

    private func sectionLabel(_ text: String) -> some View {
        Text(text)
            .font(.caption.weight(.semibold))
            .textCase(.uppercase)
            .tracking(0.6)
            .foregroundStyle(palette.muted.swiftUIColor)
    }

    private func modelCard(_ model: EignaModelItem) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .top, spacing: 12) {
                ZStack {
                    RoundedRectangle(cornerRadius: 12)
                        .fill(palette.elevated.swiftUIColor)
                        .frame(width: 42, height: 42)
                        .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
                    EignaMarkView(height: 20, color: palette.ink.swiftUIColor)
                }

                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        Text(model.name)
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        if model.isNcmModel {
                            ncmMetallicBadge
                        }
                    }
                    Text("\(model.kind.capitalized) · \(model.version)")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                    if let uri = model.protocolUri {
                        Text(uri)
                            .font(.system(.caption2, design: .monospaced))
                            .foregroundStyle(palette.muted.swiftUIColor)
                            .lineLimit(1)
                    }
                }

                Spacer()

                readinessPill(model.status)
            }

            if let hw = model.hardware {
                hardwareStrip(hw)
            }

            HStack {
                Text(model.tier == .base ? "Always ready · Shared base" : "Own weights · Dedicated specialist")
                    .font(.caption2)
                    .foregroundStyle(palette.muted.swiftUIColor)
                Spacer()
                Button {
                    store.forgePreselectedModelId = model.id
                    store.showBotForgeSheet = true
                } label: {
                    Label("Create Bot", systemImage: "plus")
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 7)
                        .background(palette.accent.swiftUIColor, in: Capsule())
                        .foregroundStyle(palette.accentInk.swiftUIColor)
                }
            }
        }
        .padding(14)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    private func readinessPill(_ status: ModelReadiness) -> some View {
        switch status {
        case .ready:
            return StatusPill("Ready", bg: palette.okBg.swiftUIColor, fg: palette.okInk.swiftUIColor, icon: "checkmark.circle.fill")
        case .warming:
            return StatusPill("Warming", bg: palette.warnBg.swiftUIColor, fg: palette.warnInk.swiftUIColor, icon: "flame.fill")
        case .learning:
            return StatusPill("Learning", bg: palette.infoBg.swiftUIColor, fg: palette.infoInk.swiftUIColor, icon: "sparkles")
        case .asleep:
            return StatusPill("Asleep", bg: palette.elevated.swiftUIColor, fg: palette.muted.swiftUIColor, icon: "moon.fill")
        }
    }

    private func hardwareStrip(_ hw: ModelHardwareTelemetry) -> some View {
        let ratio = hw.vramUsageRatio
        let barColor: Color = {
            guard let r = ratio else { return Color(red: 0.133, green: 0.773, blue: 0.369) }
            if r >= 0.90 { return Color(red: 0.937, green: 0.267, blue: 0.267) }
            if r >= 0.70 { return Color(red: 0.961, green: 0.620, blue: 0.043) }
            return Color(red: 0.133, green: 0.773, blue: 0.369)
        }()

        return VStack(alignment: .leading, spacing: 8) {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 6) {
                    hardwareMetadataChips(hw)
                    Spacer(minLength: 0)
                }
                VStack(alignment: .leading, spacing: 6) {
                    Text(hw.gpuName)
                        .font(.caption.weight(.medium))
                        .foregroundStyle(palette.ink.swiftUIColor)
                    HStack(spacing: 6) {
                        if !hw.machineId.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                            machineIdChip(hw.machineId)
                        }
                        precisionChip(hw.precisionBadge)
                        Spacer(minLength: 0)
                    }
                }
            }

            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text("VRAM")
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(palette.muted.swiftUIColor)
                    Spacer()
                    Text(hw.vramReadout)
                        .font(.system(.caption2, design: .monospaced))
                        .foregroundStyle(palette.muted.swiftUIColor)
                }

                GeometryReader { geo in
                    ZStack(alignment: .leading) {
                        Capsule()
                            .fill(palette.border.swiftUIColor)
                            .frame(height: 6)
                        if let r = ratio {
                            Capsule()
                                .fill(barColor)
                                .frame(width: max(0, geo.size.width * r), height: 6)
                        }
                    }
                }
                .frame(height: 6)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
        .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    @ViewBuilder
    private func hardwareMetadataChips(_ hw: ModelHardwareTelemetry) -> some View {
        Text(hw.gpuName)
            .font(.caption.weight(.medium))
            .foregroundStyle(palette.ink.swiftUIColor)
            .lineLimit(1)
        if !hw.machineId.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            machineIdChip(hw.machineId)
        }
        precisionChip(hw.precisionBadge)
    }

    private func machineIdChip(_ id: String) -> some View {
        Text(id)
            .font(.system(.caption2, design: .monospaced))
            .foregroundStyle(palette.muted.swiftUIColor)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 5))
            .overlay(RoundedRectangle(cornerRadius: 5).stroke(palette.border.swiftUIColor, lineWidth: 1))
            .lineLimit(1)
    }

    private func precisionChip(_ badge: String) -> some View {
        Text(badge)
            .font(.caption2.weight(.semibold))
            .foregroundStyle(palette.infoInk.swiftUIColor)
            .padding(.horizontal, 8)
            .padding(.vertical, 2)
            .background(palette.infoBg.swiftUIColor, in: Capsule())
            .lineLimit(1)
    }
}
