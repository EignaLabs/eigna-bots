import SwiftUI

/// Supported native mobile OAuth sign-in providers matching `app.eigna.ai`.
public enum OAuthProvider: String, CaseIterable, Identifiable, Sendable {
    case google
    case apple
    case microsoft
    case github

    public var id: String { rawValue }

    public var buttonTitle: String {
        switch self {
        case .google: return "Continue with Google"
        case .apple: return "Continue with Apple"
        case .microsoft: return "Continue with Microsoft"
        case .github: return "Continue with GitHub"
        }
    }
}

/// Official vector brand marks for Google, Apple, Microsoft, and GitHub sign-in buttons.
public struct OAuthBrandIconView: View {
    public let provider: OAuthProvider
    public var size: CGFloat = 20

    @Environment(\.eignaPalette) private var palette

    public init(provider: OAuthProvider, size: CGFloat = 20) {
        self.provider = provider
        self.size = size
    }

    public var body: some View {
        Group {
            switch provider {
            case .google:
                GoogleBrandMark()
            case .apple:
                Image(systemName: "apple.logo")
                    .font(.system(size: size * 0.92, weight: .semibold))
                    .foregroundStyle(palette.ink.swiftUIColor)
            case .microsoft:
                MicrosoftBrandMark()
            case .github:
                GitHubOctocatShape()
                    .fill(palette.ink.swiftUIColor)
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// Official 4-color Google "G" vector mark (24x24 viewBox).
private struct GoogleBrandMark: View {
    var body: some View {
        ZStack {
            GoogleBlueShape().fill(Color(red: 0x42 / 255.0, green: 0x85 / 255.0, blue: 0xF4 / 255.0))
            GoogleGreenShape().fill(Color(red: 0x34 / 255.0, green: 0xA8 / 255.0, blue: 0x53 / 255.0))
            GoogleYellowShape().fill(Color(red: 0xFB / 255.0, green: 0xBC / 255.0, blue: 0x05 / 255.0))
            GoogleRedShape().fill(Color(red: 0xEA / 255.0, green: 0x43 / 255.0, blue: 0x35 / 255.0))
        }
    }
}

private struct GoogleBlueShape: Shape {
    func path(in rect: CGRect) -> Path {
        let sx = rect.width / 24.0
        let sy = rect.height / 24.0
        func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: rect.minX + x * sx, y: rect.minY + y * sy)
        }
        var p = Path()
        p.move(to: pt(22.56, 12.25))
        p.addCurve(to: pt(22.36, 10.0), control1: pt(22.56, 11.47), control2: pt(22.49, 10.72))
        p.addLine(to: pt(12.0, 10.0))
        p.addLine(to: pt(12.0, 14.26))
        p.addLine(to: pt(17.92, 14.26))
        p.addCurve(to: pt(15.71, 17.57), control1: pt(17.66, 15.63), control2: pt(16.88, 16.79))
        p.addLine(to: pt(15.71, 20.34))
        p.addLine(to: pt(19.28, 20.34))
        p.addCurve(to: pt(22.56, 12.25), control1: pt(21.36, 18.42), control2: pt(22.56, 15.6))
        p.closeSubpath()
        return p
    }
}

private struct GoogleGreenShape: Shape {
    func path(in rect: CGRect) -> Path {
        let sx = rect.width / 24.0
        let sy = rect.height / 24.0
        func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: rect.minX + x * sx, y: rect.minY + y * sy)
        }
        var p = Path()
        p.move(to: pt(12.0, 23.0))
        p.addCurve(to: pt(19.28, 20.34), control1: pt(14.97, 23.0), control2: pt(17.46, 22.02))
        p.addLine(to: pt(15.71, 17.57))
        p.addCurve(to: pt(12.0, 18.63), control1: pt(14.73, 18.23), control2: pt(13.48, 18.63))
        p.addCurve(to: pt(5.84, 14.1), control1: pt(9.14, 18.63), control2: pt(6.71, 16.7))
        p.addLine(to: pt(2.18, 14.1))
        p.addLine(to: pt(2.18, 16.94))
        p.addCurve(to: pt(12.0, 23.0), control1: pt(3.99, 20.53), control2: pt(7.7, 23.0))
        p.closeSubpath()
        return p
    }
}

private struct GoogleYellowShape: Shape {
    func path(in rect: CGRect) -> Path {
        let sx = rect.width / 24.0
        let sy = rect.height / 24.0
        func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: rect.minX + x * sx, y: rect.minY + y * sy)
        }
        var p = Path()
        p.move(to: pt(5.84, 14.09))
        p.addCurve(to: pt(5.49, 12.0), control1: pt(5.62, 13.43), control2: pt(5.49, 12.73))
        p.addCurve(to: pt(5.84, 9.91), control1: pt(5.49, 11.27), control2: pt(5.62, 10.57))
        p.addLine(to: pt(5.84, 7.07))
        p.addLine(to: pt(2.18, 7.07))
        p.addCurve(to: pt(1.0, 12.0), control1: pt(1.43, 8.55), control2: pt(1.0, 10.22))
        p.addCurve(to: pt(2.18, 16.93), control1: pt(1.0, 13.78), control2: pt(1.43, 15.45))
        p.addLine(to: pt(5.03, 14.71))
        p.addLine(to: pt(5.84, 14.09))
        p.closeSubpath()
        return p
    }
}

private struct GoogleRedShape: Shape {
    func path(in rect: CGRect) -> Path {
        let sx = rect.width / 24.0
        let sy = rect.height / 24.0
        func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: rect.minX + x * sx, y: rect.minY + y * sy)
        }
        var p = Path()
        p.move(to: pt(12.0, 5.38))
        p.addCurve(to: pt(16.21, 7.02), control1: pt(13.62, 5.38), control2: pt(15.06, 5.94))
        p.addLine(to: pt(19.36, 3.87))
        p.addCurve(to: pt(12.0, 1.0), control1: pt(17.45, 2.09), control2: pt(14.97, 1.0))
        p.addCurve(to: pt(2.18, 7.07), control1: pt(7.7, 1.0), control2: pt(3.99, 3.47))
        p.addLine(to: pt(5.84, 9.91))
        p.addCurve(to: pt(12.0, 5.38), control1: pt(6.71, 7.31), control2: pt(9.14, 5.38))
        p.closeSubpath()
        return p
    }
}

/// Official 4-square Microsoft mark (21x21 viewBox).
private struct MicrosoftBrandMark: View {
    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let h = geo.size.height
            let gap = w * (2.0 / 21.0)
            let inset = w * (1.0 / 21.0)
            let cellW = (w - inset * 2 - gap) / 2.0
            let cellH = (h - inset * 2 - gap) / 2.0

            ZStack(alignment: .topLeading) {
                Rectangle()
                    .fill(Color(red: 0xF2 / 255.0, green: 0x50 / 255.0, blue: 0x22 / 255.0))
                    .frame(width: cellW, height: cellH)
                    .offset(x: inset, y: inset)
                Rectangle()
                    .fill(Color(red: 0x7F / 255.0, green: 0xBA / 255.0, blue: 0x00 / 255.0))
                    .frame(width: cellW, height: cellH)
                    .offset(x: inset + cellW + gap, y: inset)
                Rectangle()
                    .fill(Color(red: 0x00 / 255.0, green: 0xA4 / 255.0, blue: 0xEF / 255.0))
                    .frame(width: cellW, height: cellH)
                    .offset(x: inset, y: inset + cellH + gap)
                Rectangle()
                    .fill(Color(red: 0xFF / 255.0, green: 0xB9 / 255.0, blue: 0x00 / 255.0))
                    .frame(width: cellW, height: cellH)
                    .offset(x: inset + cellW + gap, y: inset + cellH + gap)
            }
        }
    }
}

/// Official GitHub Invertocat silhouette (24x24 viewBox).
private struct GitHubOctocatShape: Shape {
    func path(in rect: CGRect) -> Path {
        let sx = rect.width / 24.0
        let sy = rect.height / 24.0
        func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: rect.minX + x * sx, y: rect.minY + y * sy)
        }
        var p = Path()
        p.move(to: pt(12.0, 0.297))
        p.addCurve(to: pt(0.0, 12.297), control1: pt(5.37, 0.297), control2: pt(0.0, 5.67))
        p.addCurve(to: pt(8.205, 23.682), control1: pt(0.0, 17.6), control2: pt(3.438, 22.097))
        p.addCurve(to: pt(9.025, 23.095), control1: pt(8.805, 23.792), control2: pt(9.025, 23.422))
        p.addCurve(to: pt(9.01, 21.052), control1: pt(9.025, 22.805), control2: pt(9.015, 22.04))
        p.addCurve(to: pt(4.962, 19.442), control1: pt(5.672, 21.777), control2: pt(4.962, 19.442))
        p.addCurve(to: pt(3.629, 17.742), control1: pt(4.416, 18.056), control2: pt(3.629, 17.742))
        p.addCurve(to: pt(3.711, 17.072), control1: pt(2.542, 16.999), control2: pt(3.711, 17.072))
        p.addCurve(to: pt(5.549, 18.31), control1: pt(4.916, 17.157), control2: pt(5.549, 18.31))
        p.addCurve(to: pt(9.065, 19.42), control1: pt(6.619, 20.145), control2: pt(8.358, 19.615))
        p.addCurve(to: pt(9.825, 17.81), control1: pt(9.174, 18.645), control2: pt(9.484, 18.115))
        p.addCurve(to: pt(4.358, 11.883), control1: pt(7.16, 17.507), control2: pt(4.358, 16.477))
        p.addCurve(to: pt(5.605, 8.663), control1: pt(4.358, 10.573), control2: pt(4.826, 9.503))
        p.addCurve(to: pt(5.722, 5.489), control1: pt(5.48, 8.356), control2: pt(5.065, 7.122))
        p.addCurve(to: pt(9.022, 6.72), control1: pt(5.722, 5.489), control2: pt(6.739, 5.163))
        p.addCurve(to: pt(12.025, 6.316), control1: pt(9.99, 6.451), control2: pt(11.025, 6.316))
        p.addCurve(to: pt(15.028, 6.72), control1: pt(13.025, 6.316), control2: pt(14.06, 6.451))
        p.addCurve(to: pt(18.326, 5.489), control1: pt(17.309, 5.163), control2: pt(18.326, 5.489))
        p.addCurve(to: pt(18.445, 8.663), control1: pt(18.983, 7.122), control2: pt(18.569, 8.356))
        p.addCurve(to: pt(19.69, 11.883), control1: pt(19.225, 9.503), control2: pt(19.69, 10.573))
        p.addCurve(to: pt(14.212, 17.798), control1: pt(19.69, 16.489), control2: pt(16.885, 17.503))
        p.addCurve(to: pt(15.025, 20.02), control1: pt(14.642, 18.168), control2: pt(15.025, 18.898))
        p.addCurve(to: pt(15.01, 23.095), control1: pt(15.025, 21.622), control2: pt(15.01, 22.714))
        p.addCurve(to: pt(15.838, 23.681), control1: pt(15.01, 23.425), control2: pt(15.228, 23.799))
        p.addCurve(to: pt(24.0, 12.297), control1: pt(20.598, 22.094), control2: pt(24.0, 17.597))
        p.addCurve(to: pt(12.0, 0.297), control1: pt(24.0, 5.67), control2: pt(18.627, 0.297))
        p.closeSubpath()
        return p
    }
}
