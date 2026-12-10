import SwiftUI

public struct WhatsNewModalView: View {
    public let spotlight: FeatureSpotlight
    public let language: AppLanguage
    public let onContinue: () -> Void
    @Environment(\.eignaPalette) private var palette

    public init(
        spotlight: FeatureSpotlight,
        language: AppLanguage = .en,
        onContinue: @escaping () -> Void
    ) {
        self.spotlight = spotlight
        self.language = language
        self.onContinue = onContinue
    }

    private func t(_ key: String) -> String {
        I18nStore.shared.t(key, lang: language)
    }

    public var body: some View {
        let isV021 = spotlight.version == "0.21.0"
        let eyebrow = isV021 ? t("spotlight.eyebrow") : spotlight.eyebrow
        let headline = isV021 ? t("spotlight.headline") : spotlight.headline
        let summary = isV021 ? t("spotlight.summary") : spotlight.summary
        let ctaLabel = isV021 ? t("spotlight.gotIt") : spotlight.primaryCtaLabel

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
                            eyebrow,
                            bg: palette.elevated.swiftUIColor,
                            fg: palette.ink.swiftUIColor,
                            icon: "sparkles"
                        )
                        Text(headline)
                            .font(.title3.weight(.bold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Text(summary)
                            .font(.subheadline)
                            .foregroundStyle(palette.muted.swiftUIColor)
                    }

                    VStack(spacing: 12) {
                        ForEach(Array(spotlight.highlights.enumerated()), id: \.element.id) { idx, item in
                            let itemTitle: String = {
                                guard isV021 else { return item.title }
                                switch idx {
                                case 0: return t("spotlight.h1Title")
                                case 1: return t("spotlight.h2Title")
                                case 2: return t("spotlight.h3Title")
                                case 3: return t("spotlight.h4Title")
                                default: return item.title
                                }
                            }()
                            let itemDetail: String = {
                                guard isV021 else { return item.detail }
                                switch idx {
                                case 0: return t("spotlight.h1Detail")
                                case 1: return t("spotlight.h2Detail")
                                case 2: return t("spotlight.h3Detail")
                                case 3: return t("spotlight.h4Detail")
                                default: return item.detail
                                }
                            }()
                            HStack(alignment: .top, spacing: 12) {
                                Image(systemName: item.icon)
                                    .font(.system(size: 16, weight: .semibold))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                    .frame(width: 34, height: 34)
                                    .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                                VStack(alignment: .leading, spacing: 3) {
                                    Text(itemTitle)
                                        .font(.subheadline.weight(.semibold))
                                        .foregroundStyle(palette.ink.swiftUIColor)
                                    Text(itemDetail)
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
                        Text(ctaLabel)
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
