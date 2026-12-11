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
                        joinedMemoryBenchmarkCard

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
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        Task { await store.refreshWorkspace() }
                    } label: {
                        Image(systemName: "arrow.clockwise")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(palette.accentInk.swiftUIColor)
                            .frame(width: 32, height: 32)
                            .background(palette.accent.swiftUIColor, in: Circle())
                    }
                    .accessibilityLabel("Sync")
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

    private var joinedMemoryBenchmarkCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                StatusPill(
                    "Joined Memory · Cross-Harness",
                    bg: palette.okBg.swiftUIColor,
                    fg: palette.okInk.swiftUIColor,
                    icon: "brain.head.profile"
                )
                Spacer()
                Text("~320 tok own weights")
                    .font(.system(.caption2, design: .monospaced).weight(.semibold))
                    .foregroundStyle(palette.okInk.swiftUIColor)
            }
            Text("Own Model vs. Massive Context")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(palette.ink.swiftUIColor)
            Text("Fresh agents stuff thousands of joined tokens into every turn. Your own trained model bakes knowledge into weights via Fisher WSP + NCM for faster TTFT.")
                .font(.caption)
                .foregroundStyle(palette.muted.swiftUIColor)
        }
        .padding(14)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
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

            let resolvedBases = model.resolvedBaseModels
            if !resolvedBases.isEmpty {
                baseModelsRow(resolvedBases)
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

    private func baseModelsRow(_ baseModels: [String]) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                Text("Base:")
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(palette.muted.swiftUIColor)
                ForEach(baseModels, id: \.self) { baseName in
                    let family = BaseModelFamily.from(baseModelName: baseName)
                    HStack(spacing: 5) {
                        BaseModelFamilyMarkView(family: family, size: 12)
                        Text(baseName)
                            .font(.system(size: 11, weight: .medium))
                            .foregroundStyle(palette.ink.swiftUIColor)
                            .lineLimit(1)
                    }
                    .padding(.horizontal, 8)
                    .padding(.vertical, 3)
                    .background(palette.elevated.swiftUIColor, in: Capsule())
                    .overlay(Capsule().stroke(palette.border.swiftUIColor, lineWidth: 1))
                }
            }
        }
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

/// Crisp vector brand mark for open-weight base model families (24x24 canonical geometry).
public struct BaseModelFamilyMarkView: View {
    public let family: BaseModelFamily
    public let size: CGFloat

    public init(family: BaseModelFamily, size: CGFloat = 12) {
        self.family = family
        self.size = size
    }

    private var tint: Color {
        let hex = family.accentHex
        let r = Double((hex >> 16) & 0xFF) / 255.0
        let g = Double((hex >> 8) & 0xFF) / 255.0
        let b = Double(hex & 0xFF) / 255.0
        return Color(red: r, green: g, blue: b)
    }

    public var body: some View {
        Canvas { context, canvasSize in
            let s = min(canvasSize.width, canvasSize.height) / 24.0
            func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x * s, y: y * s) }
            let strokeStyle = StrokeStyle(lineWidth: 1.8 * s, lineCap: .round, lineJoin: .round)
            let thinStroke = StrokeStyle(lineWidth: 1.55 * s, lineCap: .round, lineJoin: .round)

            switch family {
            case .qwen:
                var outer = Path()
                outer.move(to: pt(12, 2.75))
                outer.addLine(to: pt(19.6, 7.15))
                outer.addLine(to: pt(19.6, 15.95))
                outer.addLine(to: pt(12, 20.35))
                outer.addLine(to: pt(4.4, 15.95))
                outer.addLine(to: pt(4.4, 7.15))
                outer.closeSubpath()
                context.stroke(outer, with: .color(tint), style: strokeStyle)

                var inner = Path()
                inner.move(to: pt(12, 6.6))
                inner.addLine(to: pt(16.2, 9.05))
                inner.addLine(to: pt(16.2, 13.95))
                inner.addLine(to: pt(12, 16.4))
                inner.addLine(to: pt(7.8, 13.95))
                inner.addLine(to: pt(7.8, 9.05))
                inner.closeSubpath()
                context.fill(inner, with: .color(tint.opacity(0.24)))

                var tail = Path()
                tail.move(to: pt(13.8, 13.6))
                tail.addLine(to: pt(18.4, 18.2))
                context.stroke(tail, with: .color(tint), style: StrokeStyle(lineWidth: 1.95 * s, lineCap: .round))

                let dot = Path(ellipseIn: CGRect(x: 10 * s, y: 9.5 * s, width: 4 * s, height: 4 * s))
                context.fill(dot, with: .color(tint))

            case .gemma, .timesFm:
                var star = Path()
                star.move(to: pt(12, 2.5))
                star.addCurve(to: pt(21.5, 12), control1: pt(13, 7.4), control2: pt(16.6, 11))
                star.addCurve(to: pt(12, 21.5), control1: pt(16.6, 13), control2: pt(13, 16.6))
                star.addCurve(to: pt(2.5, 12), control1: pt(11, 16.6), control2: pt(7.4, 13))
                star.addCurve(to: pt(12, 2.5), control1: pt(7.4, 11), control2: pt(11, 7.4))
                star.closeSubpath()
                context.fill(star, with: .color(tint.opacity(0.24)))
                context.stroke(star, with: .color(tint), style: strokeStyle)

                var core = Path()
                core.move(to: pt(12, 7.2))
                core.addLine(to: pt(14.4, 12))
                core.addLine(to: pt(12, 16.8))
                core.addLine(to: pt(9.6, 12))
                core.closeSubpath()
                context.fill(core, with: .color(tint))

            case .deepSeek:
                var fin = Path()
                fin.move(to: pt(4.5, 14.5))
                fin.addCurve(to: pt(16.5, 6.8), control1: pt(6.2, 9.2), control2: pt(10.8, 6.5))
                fin.addCurve(to: pt(17.5, 13.2), control1: pt(15.1, 9.1), control2: pt(15.2, 11.4))
                fin.addCurve(to: pt(6.2, 16.8), control1: pt(14.7, 15.8), control2: pt(10.4, 17.4))
                fin.closeSubpath()
                context.fill(fin, with: .color(tint.opacity(0.22)))
                context.stroke(fin, with: .color(tint), style: strokeStyle)

            case .kimi:
                var moon = Path()
                moon.move(to: pt(13.2, 4.2))
                moon.addCurve(to: pt(4, 12), control1: pt(7.8, 4.2), control2: pt(4, 7.7))
                moon.addCurve(to: pt(13.2, 19.8), control1: pt(4, 16.3), control2: pt(7.8, 19.8))
                moon.addCurve(to: pt(7.7, 12), control1: pt(9.8, 18.4), control2: pt(7.7, 15.5))
                moon.addCurve(to: pt(13.2, 4.2), control1: pt(7.7, 8.5), control2: pt(9.8, 5.6))
                moon.closeSubpath()
                context.fill(moon, with: .color(tint.opacity(0.22)))
                context.stroke(moon, with: .color(tint), style: strokeStyle)

                var kPath = Path()
                kPath.move(to: pt(12.6, 7.2))
                kPath.addLine(to: pt(12.6, 16.8))
                kPath.move(to: pt(18.8, 7.2))
                kPath.addLine(to: pt(12.9, 12.1))
                kPath.move(to: pt(14.7, 10.8))
                kPath.addLine(to: pt(19.2, 16.8))
                context.stroke(kPath, with: .color(tint), style: StrokeStyle(lineWidth: 1.9 * s, lineCap: .round, lineJoin: .round))

            case .ergo:
                var wave = Path()
                wave.move(to: pt(4, 13.2))
                wave.addLine(to: pt(8.2, 9.2))
                wave.addLine(to: pt(11.8, 12.6))
                wave.addLine(to: pt(16.2, 7.2))
                wave.addLine(to: pt(20, 10.6))
                context.stroke(wave, with: .color(tint), style: strokeStyle)

                var arc = Path()
                arc.move(to: pt(5, 17.2))
                arc.addCurve(to: pt(19, 16.7), control1: pt(8.2, 19.3), control2: pt(14.8, 19.3))
                context.stroke(arc, with: .color(tint), style: strokeStyle)

                var arrow = Path()
                arrow.move(to: pt(17.2, 16.1))
                arrow.addLine(to: pt(19.6, 16.5))
                arrow.addLine(to: pt(18.7, 18.8))
                context.stroke(arrow, with: .color(tint), style: thinStroke)

            case .glm:
                var prism = Path()
                prism.move(to: pt(12, 3))
                prism.addLine(to: pt(20, 10.5))
                prism.addLine(to: pt(12, 21))
                prism.addLine(to: pt(4, 10.5))
                prism.closeSubpath()
                context.fill(prism, with: .color(tint.opacity(0.2)))
                context.stroke(prism, with: .color(tint), style: strokeStyle)

                var facets = Path()
                facets.move(to: pt(4, 10.5))
                facets.addLine(to: pt(20, 10.5))
                facets.move(to: pt(12, 3))
                facets.addLine(to: pt(8.8, 10.5))
                facets.addLine(to: pt(12, 21))
                facets.move(to: pt(12, 3))
                facets.addLine(to: pt(15.2, 10.5))
                facets.addLine(to: pt(12, 21))
                context.stroke(facets, with: .color(tint), style: thinStroke)

            case .muse:
                var loop = Path()
                loop.move(to: pt(5.2, 15.6))
                loop.addCurve(to: pt(3.6, 11.4), control1: pt(3.5, 15.6), control2: pt(2.8, 13.8))
                loop.addCurve(to: pt(8.1, 7.2), control1: pt(4.4, 8.9), control2: pt(6.3, 7.2))
                loop.addCurve(to: pt(12, 10.6), control1: pt(9.8, 7.2), control2: pt(11, 8.8))
                loop.addCurve(to: pt(15.9, 7.2), control1: pt(13, 8.8), control2: pt(14.2, 7.2))
                loop.addCurve(to: pt(20.4, 11.4), control1: pt(17.7, 7.2), control2: pt(19.6, 8.9))
                loop.addCurve(to: pt(18.8, 15.6), control1: pt(21.2, 13.8), control2: pt(20.5, 15.6))
                loop.addCurve(to: pt(14.4, 12), control1: pt(17.1, 15.6), control2: pt(15.7, 14))
                loop.addCurve(to: pt(12, 8.7), control1: pt(13.6, 10.8), control2: pt(12.8, 9.6))
                loop.addCurve(to: pt(9.6, 12), control1: pt(11.2, 9.6), control2: pt(10.4, 10.8))
                loop.addCurve(to: pt(5.2, 15.6), control1: pt(8.3, 14), control2: pt(6.9, 15.6))
                loop.closeSubpath()
                context.stroke(loop, with: .color(tint), style: StrokeStyle(lineWidth: 1.9 * s, lineCap: .round, lineJoin: .round))

            case .mistral:
                let rects: [(CGRect, CGFloat)] = [
                    (CGRect(x: 4 * s, y: 5 * s, width: 3.5 * s, height: 14 * s), 0.8 * s),
                    (CGRect(x: 16.5 * s, y: 5 * s, width: 3.5 * s, height: 14 * s), 0.8 * s),
                    (CGRect(x: 7.5 * s, y: 8.2 * s, width: 3.2 * s, height: 3.2 * s), 0.6 * s),
                    (CGRect(x: 13.3 * s, y: 8.2 * s, width: 3.2 * s, height: 3.2 * s), 0.6 * s),
                    (CGRect(x: 10.4 * s, y: 11.4 * s, width: 3.2 * s, height: 3.6 * s), 0.6 * s),
                ]
                for (r, cr) in rects {
                    context.fill(Path(roundedRect: r, cornerRadius: cr), with: .color(tint))
                }

            case .nvidia:
                var eye = Path()
                eye.move(to: pt(3.5, 12))
                eye.addCurve(to: pt(12.4, 5.8), control1: pt(5.7, 7.6), control2: pt(8.8, 5.8))
                eye.addCurve(to: pt(20.5, 12), control1: pt(16.2, 5.8), control2: pt(19, 7.8))
                eye.addCurve(to: pt(12.2, 18.2), control1: pt(18.6, 16.2), control2: pt(15.8, 18.2))
                eye.addCurve(to: pt(3.5, 12), control1: pt(8.6, 18.2), control2: pt(5.7, 16.4))
                eye.closeSubpath()
                context.stroke(eye, with: .color(tint), style: strokeStyle)

                var spiral = Path()
                spiral.move(to: pt(8.4, 12))
                spiral.addCurve(to: pt(12.6, 8.8), control1: pt(9.5, 9.8), control2: pt(11, 8.8))
                spiral.addCurve(to: pt(16.2, 12), control1: pt(14.7, 8.8), control2: pt(16.2, 10.3))
                spiral.addCurve(to: pt(12.8, 15.1), control1: pt(16.2, 13.8), control2: pt(14.7, 15.1))
                spiral.addCurve(to: pt(10.3, 12.8), control1: pt(11.4, 15.1), control2: pt(10.3, 14.1))
                spiral.addCurve(to: pt(12.2, 11), control1: pt(10.3, 11.7), control2: pt(11.2, 11))
                context.stroke(spiral, with: .color(tint), style: strokeStyle)

            case .microsoft:
                let panes: [(CGRect, Double)] = [
                    (CGRect(x: 4 * s, y: 4 * s, width: 7 * s, height: 7 * s), 1.0),
                    (CGRect(x: 13 * s, y: 4 * s, width: 7 * s, height: 7 * s), 0.65),
                    (CGRect(x: 4 * s, y: 13 * s, width: 7 * s, height: 7 * s), 0.65),
                    (CGRect(x: 13 * s, y: 13 * s, width: 7 * s, height: 7 * s), 1.0),
                ]
                for (r, alpha) in panes {
                    context.fill(Path(roundedRect: r, cornerRadius: 1.2 * s), with: .color(tint.opacity(alpha)))
                }

            case .generic:
                var top = Path()
                top.move(to: pt(12, 4))
                top.addLine(to: pt(20, 8.5))
                top.addLine(to: pt(12, 13))
                top.addLine(to: pt(4, 8.5))
                top.closeSubpath()
                context.fill(top, with: .color(tint.opacity(0.2)))
                context.stroke(top, with: .color(tint), style: strokeStyle)

                var layers = Path()
                layers.move(to: pt(4, 12.5))
                layers.addLine(to: pt(12, 17))
                layers.addLine(to: pt(20, 12.5))
                layers.move(to: pt(4, 16.2))
                layers.addLine(to: pt(12, 20.5))
                layers.addLine(to: pt(20, 16.2))
                context.stroke(layers, with: .color(tint), style: strokeStyle)
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}
