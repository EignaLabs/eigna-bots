import SwiftUI

public struct WhatsNewModalView: View {
    public let spotlight: FeatureSpotlight
    public let onContinue: () -> Void
    @Environment(\.eignaPalette) private var palette

    public init(spotlight: FeatureSpotlight, onContinue: @escaping () -> Void) {
        self.spotlight = spotlight
        self.onContinue = onContinue
    }

    public var body: some View {
        ZStack {
            palette.bg.swiftUIColor.ignoresSafeArea()
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    // Synchronous bundled 16:9 hero artwork
                    Image(spotlight.heroAssetName)
                        .resizable()
                        .aspectRatio(16.0 / 9.0, contentMode: .fill)
                        .frame(maxWidth: .infinity)
                        .clipShape(RoundedRectangle(cornerRadius: 16))
                        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))

                    VStack(alignment: .leading, spacing: 8) {
                        StatusPill(
                            spotlight.eyebrow,
                            bg: palette.elevated.swiftUIColor,
                            fg: palette.ink.swiftUIColor,
                            icon: "sparkles"
                        )
                        Text(spotlight.headline)
                            .font(.title3.weight(.bold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Text(spotlight.summary)
                            .font(.subheadline)
                            .foregroundStyle(palette.muted.swiftUIColor)
                    }

                    VStack(spacing: 12) {
                        ForEach(spotlight.highlights) { item in
                            HStack(alignment: .top, spacing: 12) {
                                Image(systemName: item.icon)
                                    .font(.system(size: 16, weight: .semibold))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                    .frame(width: 34, height: 34)
                                    .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                                VStack(alignment: .leading, spacing: 3) {
                                    Text(item.title)
                                        .font(.subheadline.weight(.semibold))
                                        .foregroundStyle(palette.ink.swiftUIColor)
                                    Text(item.detail)
                                        .font(.caption)
                                        .foregroundStyle(palette.muted.swiftUIColor)
                                        .fixedSize(horizontal: false, vertical: true)
                                }
                                Spacer(minLength: 0)
                            }
                            .padding(12)
                            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                            .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
                        }
                    }

                    Button(action: onContinue) {
                        Text(spotlight.primaryCtaLabel)
                            .font(.subheadline.weight(.semibold))
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 14)
                            .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                            .foregroundStyle(palette.accentInk.swiftUIColor)
                    }
                    .padding(.top, 4)
                }
                .padding(20)
            }
        }
    }
}
