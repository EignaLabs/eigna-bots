import SwiftUI

public enum ThemePreference: String, Codable, CaseIterable, Sendable, Identifiable {
    case system
    case dark
    case light

    public var id: String { rawValue }

    public var label: String {
        switch self {
        case .system: return "System"
        case .dark: return "Dark"
        case .light: return "Light"
        }
    }
}

public struct BrandThemePalette: Codable, Equatable, Sendable {
    public var primary: String
    public var accent: String
    public var bg: String

    public init(primary: String, accent: String, bg: String) {
        self.primary = primary
        self.accent = accent
        self.bg = bg
    }

    public static let eignaDefault = BrandThemePalette(
        primary: "#0B0C0E",
        accent: "#F3F4F6",
        bg: "#FFFFFF"
    )
}

public struct RGBColor: Equatable, Sendable {
    public let r: Int
    public let g: Int
    public let b: Int

    public init(r: Int, g: Int, b: Int) {
        self.r = max(0, min(255, r))
        self.g = max(0, min(255, g))
        self.b = max(0, min(255, b))
    }

    public init?(hex: String) {
        let trimmed = hex.trimmingCharacters(in: .whitespacesAndNewlines)
        let raw = trimmed.hasPrefix("#") ? String(trimmed.dropFirst()) : trimmed
        guard raw.count == 6, let value = UInt32(raw, radix: 16) else { return nil }
        self.r = Int((value >> 16) & 0xFF)
        self.g = Int((value >> 8) & 0xFF)
        self.b = Int(value & 0xFF)
    }

    public var hexString: String {
        String(format: "#%02x%02x%02x", r, g, b)
    }

    public var swiftUIColor: Color {
        Color(
            red: Double(r) / 255.0,
            green: Double(g) / 255.0,
            blue: Double(b) / 255.0
        )
    }

    public var relativeLuminance: Double {
        func linear(_ channel: Int) -> Double {
            let c = Double(channel) / 255.0
            return c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }

    public func contrastRatio(with other: RGBColor) -> Double {
        let l1 = relativeLuminance
        let l2 = other.relativeLuminance
        let hi = max(l1, l2)
        let lo = min(l1, l2)
        return (hi + 0.05) / (lo + 0.05)
    }

    public func bestContrastInk() -> RGBColor {
        let darkInk = RGBColor(r: 0x0B, g: 0x0C, b: 0x0E)
        let lightInk = RGBColor(r: 0xFF, g: 0xFF, b: 0xFF)
        return contrastRatio(with: darkInk) >= contrastRatio(with: lightInk) ? darkInk : lightInk
    }

    public func mixed(with other: RGBColor, amount t: Double) -> RGBColor {
        let clamped = max(0, min(1, t))
        let nr = Int((Double(r) * (1 - clamped) + Double(other.r) * clamped).rounded())
        let ng = Int((Double(g) * (1 - clamped) + Double(other.g) * clamped).rounded())
        let nb = Int((Double(b) * (1 - clamped) + Double(other.b) * clamped).rounded())
        return RGBColor(r: nr, g: ng, b: nb)
    }
}

public struct EignaPalette: Equatable, Sendable {
    public let isDark: Bool
    public let bg: RGBColor
    public let surface: RGBColor
    public let elevated: RGBColor
    public let border: RGBColor
    public let ink: RGBColor
    public let muted: RGBColor
    public let accent: RGBColor
    public let accentInk: RGBColor
    public let infoBg: RGBColor
    public let infoInk: RGBColor
    public let okBg: RGBColor
    public let okInk: RGBColor
    public let warnBg: RGBColor
    public let warnInk: RGBColor
    public let dangerBg: RGBColor
    public let dangerInk: RGBColor

    public static let dark = EignaPalette(
        isDark: true,
        bg: RGBColor(r: 0x0B, g: 0x0C, b: 0x0E),
        surface: RGBColor(r: 0x12, g: 0x14, b: 0x18),
        elevated: RGBColor(r: 0x18, g: 0x1B, b: 0x22),
        border: RGBColor(r: 0x1C, g: 0x20, b: 0x28),
        ink: RGBColor(r: 0xF3, g: 0xF4, b: 0xF6),
        muted: RGBColor(r: 0x8E, g: 0x95, b: 0xA2),
        accent: RGBColor(r: 0xF3, g: 0xF4, b: 0xF6),
        accentInk: RGBColor(r: 0x0B, g: 0x0C, b: 0x0E),
        infoBg: RGBColor(r: 0x19, g: 0x22, b: 0x2C),
        infoInk: RGBColor(r: 0x93, g: 0xC5, b: 0xFD),
        okBg: RGBColor(r: 0x14, g: 0x24, b: 0x1E),
        okInk: RGBColor(r: 0x6E, g: 0xE7, b: 0xB7),
        warnBg: RGBColor(r: 0x27, g: 0x20, b: 0x14),
        warnInk: RGBColor(r: 0xFB, g: 0xBF, b: 0x24),
        dangerBg: RGBColor(r: 0x2A, g: 0x18, b: 0x18),
        dangerInk: RGBColor(r: 0xFC, g: 0xA5, b: 0xA5)
    )

    public static let light = EignaPalette(
        isDark: false,
        bg: RGBColor(r: 0xF7, g: 0xF8, b: 0xFA),
        surface: RGBColor(r: 0xFF, g: 0xFF, b: 0xFF),
        elevated: RGBColor(r: 0xF1, g: 0xF3, b: 0xF6),
        border: RGBColor(r: 0xD8, g: 0xDC, b: 0xE3),
        ink: RGBColor(r: 0x0F, g: 0x11, b: 0x15),
        muted: RGBColor(r: 0x5A, g: 0x62, b: 0x70),
        accent: RGBColor(r: 0x0F, g: 0x11, b: 0x15),
        accentInk: RGBColor(r: 0xFF, g: 0xFF, b: 0xFF),
        infoBg: RGBColor(r: 0xE8, g: 0xF1, b: 0xFA),
        infoInk: RGBColor(r: 0x1D, g: 0x4E, b: 0xD8),
        okBg: RGBColor(r: 0xE6, g: 0xF4, b: 0xEE),
        okInk: RGBColor(r: 0x04, g: 0x78, b: 0x57),
        warnBg: RGBColor(r: 0xFE, g: 0xF3, b: 0xC7),
        warnInk: RGBColor(r: 0x92, g: 0x40, b: 0x0E),
        dangerBg: RGBColor(r: 0xFE, g: 0xE2, b: 0xE2),
        dangerInk: RGBColor(r: 0xB9, g: 0x1C, b: 0x1C)
    )

    /// Resolves dark or light palette with optional Organization Brand Theme accent,
    /// maintaining readable surface luminance and WCAG AA (>= 4.5:1) accent ink contrast.
    public static func resolve(isDark: Bool, brand: BrandThemePalette?) -> EignaPalette {
        let base = isDark ? EignaPalette.dark : EignaPalette.light
        guard let brand,
              let primaryRGB = RGBColor(hex: brand.primary),
              let accentRGB = RGBColor(hex: brand.accent) else {
            return base
        }

        if isDark {
            let tintedBg = primaryRGB.relativeLuminance <= 0.04
                ? primaryRGB.mixed(with: base.bg, amount: 0.25)
                : base.bg.mixed(with: primaryRGB, amount: 0.14)
            let tintedSurface = tintedBg.mixed(with: RGBColor(r: 0xFF, g: 0xFF, b: 0xFF), amount: 0.045)
            let tintedElevated = tintedBg.mixed(with: RGBColor(r: 0xFF, g: 0xFF, b: 0xFF), amount: 0.085)
            let tintedBorder = tintedBg.mixed(with: RGBColor(r: 0xFF, g: 0xFF, b: 0xFF), amount: 0.14)
            let safeAccent = accentRGB.relativeLuminance >= 0.18
                ? accentRGB
                : accentRGB.mixed(with: RGBColor(r: 0xF3, g: 0xF4, b: 0xF6), amount: 0.55)
            return EignaPalette(
                isDark: true,
                bg: tintedBg,
                surface: tintedSurface,
                elevated: tintedElevated,
                border: tintedBorder,
                ink: base.ink,
                muted: base.muted,
                accent: safeAccent,
                accentInk: safeAccent.bestContrastInk(),
                infoBg: tintedElevated.mixed(with: safeAccent, amount: 0.16),
                infoInk: safeAccent,
                okBg: base.okBg,
                okInk: base.okInk,
                warnBg: base.warnBg,
                warnInk: base.warnInk,
                dangerBg: base.dangerBg,
                dangerInk: base.dangerInk
            )
        } else {
            let safePrimary = primaryRGB.relativeLuminance <= 0.36
                ? primaryRGB
                : primaryRGB.mixed(with: base.ink, amount: 0.6)
            return EignaPalette(
                isDark: false,
                bg: base.bg,
                surface: base.surface,
                elevated: base.elevated,
                border: base.border,
                ink: base.ink,
                muted: base.muted,
                accent: safePrimary,
                accentInk: safePrimary.bestContrastInk(),
                infoBg: base.surface.mixed(with: safePrimary, amount: 0.09),
                infoInk: safePrimary,
                okBg: base.okBg,
                okInk: base.okInk,
                warnBg: base.warnBg,
                warnInk: base.warnInk,
                dangerBg: base.dangerBg,
                dangerInk: base.dangerInk
            )
        }
    }
}

public struct BrandPreset: Identifiable, Sendable {
    public let id: String
    public let name: String
    public let palette: BrandThemePalette?

    public static let all: [BrandPreset] = [
        BrandPreset(id: "eigna", name: "Eigna Monochrome", palette: nil),
        BrandPreset(
            id: "alpine-emerald",
            name: "Alpine Emerald",
            palette: BrandThemePalette(primary: "#041914", accent: "#10B981", bg: "#FFFFFF")
        ),
        BrandPreset(
            id: "alpine-cobalt",
            name: "Alpine Cobalt",
            palette: BrandThemePalette(primary: "#0E172A", accent: "#60A5FA", bg: "#FFFFFF")
        ),
        BrandPreset(
            id: "zurich-amber",
            name: "Zurich Amber",
            palette: BrandThemePalette(primary: "#191510", accent: "#F59E0B", bg: "#FFFFFF")
        ),
    ]
}

private struct EignaPaletteKey: EnvironmentKey {
    static let defaultValue: EignaPalette = .dark
}

extension EnvironmentValues {
    public var eignaPalette: EignaPalette {
        get { self[EignaPaletteKey.self] }
        set { self[EignaPaletteKey.self] = newValue }
    }
}

/// Official 7-crossing Eigna geometric mark rendered natively as a crisp SwiftUI Shape.
public struct EignaMarkShape: Shape {
    public init() {}

    public func path(in rect: CGRect) -> Path {
        let w = 433.01
        let h = 651.8
        let scale = min(rect.width / w, rect.height / h)
        let dx = rect.minX + (rect.width - w * scale) * 0.5
        let dy = rect.minY + (rect.height - h * scale) * 0.5

        func pt(_ x: Double, _ y: Double) -> CGPoint {
            CGPoint(x: dx + x * scale, y: dy + y * scale)
        }

        let diamonds: [[(Double, Double)]] = [
            [(120.76, 25.9), (216.51, 51.8), (312.25, 25.9), (216.51, 0)],
            [(48.96, 125.9), (216.51, 151.18), (384.06, 125.9), (216.51, 100.62)],
            [(11.71, 225.9), (216.51, 251.09), (421.31, 225.9), (216.51, 200.71)],
            [(0, 325.9), (216.51, 351.07), (433.01, 325.9), (216.51, 300.73)],
            [(11.71, 425.9), (216.51, 451.09), (421.31, 425.9), (216.51, 400.71)],
            [(48.96, 525.9), (216.51, 551.18), (384.06, 525.9), (216.51, 500.62)],
            [(120.76, 625.9), (216.51, 651.8), (312.25, 625.9), (216.51, 600)],
        ]

        var path = Path()
        for ring in diamonds {
            path.move(to: pt(ring[0].0, ring[0].1))
            for vertex in ring.dropFirst() {
                path.addLine(to: pt(vertex.0, vertex.1))
            }
            path.closeSubpath()
        }
        return path
    }
}

public struct EignaMarkView: View {
    public var height: CGFloat
    public var color: Color

    public init(height: CGFloat = 28, color: Color = .primary) {
        self.height = height
        self.color = color
    }

    public var body: some View {
        EignaMarkShape()
            .fill(color)
            .frame(width: height * (433.01 / 651.8), height: height)
            .accessibilityLabel("Eigna mark")
    }
}

/// Crisp rounded-square company/organization logo slot that renders a custom brand logo
/// when available and always defaults to the official Eigna mark (never a blank box or initials).
public struct OrgLogoBadge: View {
    public let logoUrl: String?
    public var size: CGFloat
    public var tint: Color
    public var background: Color
    public var border: Color

    public init(
        logoUrl: String?,
        size: CGFloat = 18,
        tint: Color = .primary,
        background: Color = Color.primary.opacity(0.06),
        border: Color = Color.primary.opacity(0.14)
    ) {
        self.logoUrl = logoUrl
        self.size = size
        self.tint = tint
        self.background = background
        self.border = border
    }

    private var resolvedURL: URL? {
        guard let raw = logoUrl?.trimmingCharacters(in: .whitespacesAndNewlines),
              !raw.isEmpty,
              let url = URL(string: raw),
              let scheme = url.scheme?.lowercased(),
              scheme == "https" || scheme == "http" || scheme == "file" else {
            return nil
        }
        return url
    }

    private var defaultMark: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 4, style: .continuous)
                .fill(background)
            EignaMarkView(height: max(10, size - 4), color: tint)
        }
        .frame(width: size, height: size)
        .overlay(
            RoundedRectangle(cornerRadius: 4, style: .continuous)
                .stroke(border, lineWidth: 1)
        )
    }

    public var body: some View {
        if let url = resolvedURL {
            AsyncImage(url: url) { phase in
                switch phase {
                case .success(let image):
                    image
                        .resizable()
                        .scaledToFit()
                        .frame(width: size, height: size)
                        .background(background)
                        .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 4, style: .continuous)
                                .stroke(border, lineWidth: 1)
                        )
                default:
                    defaultMark
                }
            }
            .frame(width: size, height: size)
        } else {
            defaultMark
        }
    }
}

public struct StatusPill: View {
    public let text: String
    public let bg: Color
    public let fg: Color
    public var icon: String?

    public init(_ text: String, bg: Color, fg: Color, icon: String? = nil) {
        self.text = text
        self.bg = bg
        self.fg = fg
        self.icon = icon
    }

    public var body: some View {
        HStack(spacing: 4) {
            if let icon {
                Image(systemName: icon)
                    .font(.system(size: 10, weight: .semibold))
            }
            Text(text)
                .font(.caption2.weight(.semibold))
                .lineLimit(1)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 4)
        .background(bg, in: Capsule())
        .foregroundStyle(fg)
    }
}
