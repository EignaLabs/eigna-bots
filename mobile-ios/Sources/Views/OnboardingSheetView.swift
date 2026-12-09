import SwiftUI

/// 5-step Language-First Interactive Eigna Bots Onboarding sheet (lockstep parity with Desktop & Android).
public struct OnboardingSheetView: View {
    @Bindable var store: AppStore
    @Environment(\.eignaPalette) private var palette

    public init(store: AppStore) {
        self.store = store
    }

    public var body: some View {
        let step = store.onboardingState.step
        NavigationStack {
            ZStack {
                palette.bg.swiftUIColor.ignoresSafeArea()
                VStack(spacing: 0) {
                    // Progress header
                    VStack(spacing: 10) {
                        HStack {
                            Text(
                                store.t(
                                    "onboarding.stepProgress",
                                    args: [
                                        "step": "\(step + 1)",
                                        "total": "\(OnboardingState.totalSteps)",
                                    ]
                                )
                            )
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(palette.muted.swiftUIColor)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 4)
                            .background(palette.surface.swiftUIColor, in: Capsule())
                            .overlay(Capsule().stroke(palette.border.swiftUIColor, lineWidth: 1))

                            Spacer()

                            Button(store.t("common.skipForNow")) {
                                store.completeOnboarding()
                            }
                            .font(.caption.weight(.medium))
                            .foregroundStyle(palette.muted.swiftUIColor)
                        }

                        HStack(spacing: 6) {
                            ForEach(0..<OnboardingState.totalSteps, id: \.self) { idx in
                                Capsule()
                                    .fill(idx <= step ? palette.accent.swiftUIColor : palette.elevated.swiftUIColor)
                                    .frame(height: 4)
                            }
                        }
                    }
                    .padding(.horizontal, 18)
                    .padding(.top, 14)
                    .padding(.bottom, 10)

                    ScrollView {
                        VStack(alignment: .leading, spacing: 16) {
                            switch step {
                            case 0:
                                step1LanguageView
                            case 1:
                                step2MeetBotsView
                            case 2:
                                step3NeedsYouView
                            case 3:
                                step4HarnessesView
                            default:
                                step5FocusView
                            }
                        }
                        .padding(18)
                    }

                    // Footer navigation
                    HStack(spacing: 12) {
                        if step > 0 {
                            Button {
                                store.onboardingState.prevStep()
                            } label: {
                                Text(store.t("common.back"))
                                    .font(.subheadline.weight(.medium))
                                    .padding(.horizontal, 18)
                                    .padding(.vertical, 12)
                                    .background(palette.surface.swiftUIColor, in: Capsule())
                                    .overlay(Capsule().stroke(palette.border.swiftUIColor, lineWidth: 1))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                            }
                        }

                        Spacer()

                        if step + 1 < OnboardingState.totalSteps {
                            Button {
                                store.onboardingState.nextStep()
                            } label: {
                                Text(store.t("common.continue"))
                                    .font(.subheadline.weight(.semibold))
                                    .padding(.horizontal, 22)
                                    .padding(.vertical, 12)
                                    .background(palette.accent.swiftUIColor, in: Capsule())
                                    .foregroundStyle(palette.accentInk.swiftUIColor)
                            }
                        } else {
                            Button {
                                store.completeOnboarding()
                            } label: {
                                Text(store.t("onboarding.step5.startCta"))
                                    .font(.subheadline.weight(.semibold))
                                    .padding(.horizontal, 22)
                                    .padding(.vertical, 12)
                                    .background(palette.accent.swiftUIColor, in: Capsule())
                                    .foregroundStyle(palette.accentInk.swiftUIColor)
                            }
                        }
                    }
                    .padding(.horizontal, 18)
                    .padding(.vertical, 14)
                    .background(palette.surface.swiftUIColor)
                    .overlay(alignment: .top) {
                        Divider().overlay(palette.border.swiftUIColor)
                    }
                }
            }
            .toolbar(.hidden, for: .navigationBar)
        }
        .interactiveDismissDisabled()
    }

    // MARK: - Step 1: Language First

    private var step1LanguageView: some View {
        VStack(alignment: .leading, spacing: 14) {
            Label(store.t("onboarding.step1.badge"), systemImage: "globe")
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.infoInk.swiftUIColor)

            Text(store.t("onboarding.step1.title"))
                .font(.title2.weight(.bold))
                .foregroundStyle(palette.ink.swiftUIColor)

            Text(store.t("onboarding.step1.subtitle"))
                .font(.subheadline)
                .foregroundStyle(palette.muted.swiftUIColor)

            VStack(spacing: 10) {
                ForEach(AppLanguage.allCases) { option in
                    let selected = store.language == option
                    let descKey: String = {
                        switch option {
                        case .en: return "onboarding.step1.enDesc"
                        case .es: return "onboarding.step1.esDesc"
                        case .de: return "onboarding.step1.deDesc"
                        }
                    }()
                    Button {
                        store.setLanguage(option)
                    } label: {
                        HStack(spacing: 12) {
                            Text(option.shortBadge)
                                .font(.caption.monospaced().weight(.bold))
                                .frame(width: 38, height: 38)
                                .background(
                                    selected ? palette.accent.swiftUIColor : palette.elevated.swiftUIColor,
                                    in: RoundedRectangle(cornerRadius: 10)
                                )
                                .foregroundStyle(
                                    selected ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor
                                )

                            VStack(alignment: .leading, spacing: 2) {
                                Text(option.nativeName)
                                    .font(.headline)
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                Text(store.t(descKey))
                                    .font(.caption)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                            Spacer()
                            Image(systemName: selected ? "checkmark.circle.fill" : "circle")
                                .font(.title3)
                                .foregroundStyle(selected ? palette.accent.swiftUIColor : palette.muted.swiftUIColor)
                        }
                        .padding(14)
                        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
                        .overlay(
                            RoundedRectangle(cornerRadius: 16)
                                .stroke(selected ? palette.accent.swiftUIColor : palette.border.swiftUIColor, lineWidth: selected ? 1.5 : 1)
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.top, 4)
        }
    }

    // MARK: - Step 2: Meet Eigna Bots

    private var step2MeetBotsView: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(store.t("onboarding.step2.badge"))
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.infoInk.swiftUIColor)

            Text(store.t("onboarding.step2.title"))
                .font(.title2.weight(.bold))
                .foregroundStyle(palette.ink.swiftUIColor)

            Text(store.t("onboarding.step2.subtitle"))
                .font(.subheadline)
                .foregroundStyle(palette.muted.swiftUIColor)

            VStack(spacing: 10) {
                featureCard(
                    icon: "display",
                    title: store.t("onboarding.step2.point1Title"),
                    body: store.t("onboarding.step2.point1Body")
                )
                featureCard(
                    icon: "sparkles",
                    title: store.t("onboarding.step2.point2Title"),
                    body: store.t("onboarding.step2.point2Body")
                )
                featureCard(
                    icon: "lock.shield.fill",
                    title: store.t("onboarding.step2.point3Title"),
                    body: store.t("onboarding.step2.point3Body")
                )
            }
            .padding(.top, 4)

            HStack(spacing: 8) {
                Image(systemName: "cpu.fill")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(palette.infoInk.swiftUIColor)
                Text(store.t("onboarding.step2.vmTopologyNote"))
                    .font(.caption)
                    .foregroundStyle(palette.muted.swiftUIColor)
            }
            .padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
            .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
        }
    }

    private func featureCard(icon: String, title: String, body: String) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: icon)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(palette.ink.swiftUIColor)
                .frame(width: 34, height: 34)
                .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
            VStack(alignment: .leading, spacing: 3) {
                Text(title)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(palette.ink.swiftUIColor)
                Text(body)
                    .font(.caption)
                    .foregroundStyle(palette.muted.swiftUIColor)
            }
            Spacer(minLength: 0)
        }
        .padding(14)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    // MARK: - Step 3: Needs you Control

    private var step3NeedsYouView: some View {
        VStack(alignment: .leading, spacing: 14) {
            StatusPill(
                store.t("onboarding.step3.badge"),
                bg: palette.warnBg.swiftUIColor,
                fg: palette.warnInk.swiftUIColor
            )

            Text(store.t("onboarding.step3.title"))
                .font(.title2.weight(.bold))
                .foregroundStyle(palette.ink.swiftUIColor)

            Text(store.t("onboarding.step3.subtitle"))
                .font(.subheadline)
                .foregroundStyle(palette.muted.swiftUIColor)

            VStack(alignment: .leading, spacing: 12) {
                HStack {
                    Circle()
                        .fill(palette.warnInk.swiftUIColor)
                        .frame(width: 8, height: 8)
                    Text(store.t("onboarding.step3.exampleHeader"))
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(palette.warnInk.swiftUIColor)
                    Spacer()
                    StatusPill(
                        store.t("nav.needsYou"),
                        bg: palette.warnBg.swiftUIColor,
                        fg: palette.warnInk.swiftUIColor
                    )
                }

                Text(store.t("onboarding.step3.exampleTitle"))
                    .font(.headline)
                    .foregroundStyle(palette.ink.swiftUIColor)

                Text(store.t("onboarding.step3.exampleDetail"))
                    .font(.caption)
                    .foregroundStyle(palette.muted.swiftUIColor)

                HStack(spacing: 10) {
                    Text(store.t("common.approve"))
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 14)
                        .padding(.vertical, 7)
                        .background(palette.accent.swiftUIColor, in: Capsule())
                        .foregroundStyle(palette.accentInk.swiftUIColor)

                    Text(store.t("common.hold"))
                        .font(.caption.weight(.medium))
                        .padding(.horizontal, 14)
                        .padding(.vertical, 7)
                        .background(palette.elevated.swiftUIColor, in: Capsule())
                        .foregroundStyle(palette.muted.swiftUIColor)
                }
            }
            .padding(16)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.warnInk.swiftUIColor.opacity(0.6), lineWidth: 1))

            HStack(spacing: 8) {
                Image(systemName: "lock.shield.fill")
                    .foregroundStyle(palette.okInk.swiftUIColor)
                Text(store.t("onboarding.step3.guardNote"))
                    .font(.caption)
                    .foregroundStyle(palette.muted.swiftUIColor)
            }
            .padding(12)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
            .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
        }
    }

    // MARK: - Step 4: Connect Harnesses & Tools

    private var step4HarnessesView: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(store.t("onboarding.step4.badge"))
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.infoInk.swiftUIColor)

            Text(store.t("onboarding.step4.title"))
                .font(.title2.weight(.bold))
                .foregroundStyle(palette.ink.swiftUIColor)

            Text(store.t("onboarding.step4.subtitle"))
                .font(.caption)
                .foregroundStyle(palette.muted.swiftUIColor)

            Text(store.t("onboarding.step4.harnessesHeading"))
                .font(.caption.weight(.semibold))
                .textCase(.uppercase)
                .foregroundStyle(palette.muted.swiftUIColor)

            VStack(spacing: 8) {
                ForEach(OnboardingHarnessItem.all) { harness in
                    let isEnabled = store.onboardingState.enabledHarnesses.contains(harness.id)
                    let isSkipped = store.onboardingState.skippedHarnesses.contains(harness.id)
                    HStack(spacing: 10) {
                        Image(systemName: harness.icon)
                            .font(.subheadline)
                            .foregroundStyle(palette.ink.swiftUIColor)
                            .frame(width: 30, height: 30)
                            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 8))

                        VStack(alignment: .leading, spacing: 2) {
                            Text(harness.name)
                                .font(.subheadline.weight(.medium))
                                .foregroundStyle(palette.ink.swiftUIColor)
                            if isEnabled {
                                Text(store.t("common.enabled"))
                                    .font(.caption2.weight(.semibold))
                                    .foregroundStyle(palette.okInk.swiftUIColor)
                            } else if isSkipped {
                                Text(store.t("onboarding.step4.skipped"))
                                    .font(.caption2)
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                        }

                        Spacer()

                        if !isEnabled {
                            Button(store.t("common.skip")) {
                                store.onboardingState.toggleSkipHarness(harness.id)
                            }
                            .font(.caption.weight(.medium))
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(palette.elevated.swiftUIColor, in: Capsule())
                            .foregroundStyle(palette.muted.swiftUIColor)
                        }

                        Button(isEnabled ? store.t("common.remove") : store.t("common.enable")) {
                            store.onboardingState.toggleEnableHarness(harness.id)
                        }
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .background(
                            isEnabled ? palette.elevated.swiftUIColor : palette.accent.swiftUIColor,
                            in: Capsule()
                        )
                        .foregroundStyle(
                            isEnabled ? palette.ink.swiftUIColor : palette.accentInk.swiftUIColor
                        )
                    }
                    .padding(11)
                    .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                    .overlay(
                        RoundedRectangle(cornerRadius: 12)
                            .stroke(isEnabled ? palette.okInk.swiftUIColor : palette.border.swiftUIColor, lineWidth: 1)
                    )
                }
            }

            Divider().overlay(palette.border.swiftUIColor)

            VStack(alignment: .leading, spacing: 8) {
                Text(store.t("onboarding.step4.pluginsHeading"))
                    .font(.caption.weight(.semibold))
                    .textCase(.uppercase)
                    .foregroundStyle(palette.muted.swiftUIColor)
                Text(store.t("onboarding.step4.pluginsHint"))
                    .font(.caption2)
                    .foregroundStyle(palette.muted.swiftUIColor)

                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(OnboardingQuickPluginItem.all) { item in
                            let selected = store.onboardingState.pendingPluginSlug == item.id
                            Button {
                                store.onboardingState.toggleQuickPlugin(item.id)
                            } label: {
                                Text(item.label)
                                    .font(.caption.weight(.semibold))
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 7)
                                    .background(
                                        selected ? palette.accent.swiftUIColor : palette.surface.swiftUIColor,
                                        in: Capsule()
                                    )
                                    .overlay(
                                        Capsule().stroke(
                                            selected ? palette.accent.swiftUIColor : palette.border.swiftUIColor,
                                            lineWidth: 1
                                        )
                                    )
                                    .foregroundStyle(
                                        selected ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor
                                    )
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
        }
    }

    // MARK: - Step 5: Pick a Starting Focus

    private var step5FocusView: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(store.t("onboarding.step5.badge"))
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.okInk.swiftUIColor)

            Text(store.t("onboarding.step5.title"))
                .font(.title2.weight(.bold))
                .foregroundStyle(palette.ink.swiftUIColor)

            Text(store.t("onboarding.step5.subtitle"))
                .font(.subheadline)
                .foregroundStyle(palette.muted.swiftUIColor)

            LazyVGrid(columns: [GridItem(.flexible(), spacing: 10), GridItem(.flexible(), spacing: 10)], spacing: 10) {
                ForEach(OnboardingFocusItem.all) { card in
                    let selected = store.onboardingState.selectedFocus == card.id
                    Button {
                        store.onboardingState.selectFocus(card.id)
                    } label: {
                        VStack(alignment: .leading, spacing: 8) {
                            Image(systemName: card.icon)
                                .font(.subheadline.weight(.semibold))
                                .frame(width: 30, height: 30)
                                .background(
                                    selected ? palette.accent.swiftUIColor : palette.elevated.swiftUIColor,
                                    in: RoundedRectangle(cornerRadius: 8)
                                )
                                .foregroundStyle(
                                    selected ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor
                                )
                            Text(store.t(card.titleKey))
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(palette.ink.swiftUIColor)
                            Text(store.t(card.bodyKey))
                                .font(.caption2)
                                .foregroundStyle(palette.muted.swiftUIColor)
                                .multilineTextAlignment(.leading)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(12)
                        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                        .overlay(
                            RoundedRectangle(cornerRadius: 14)
                                .stroke(selected ? palette.accent.swiftUIColor : palette.border.swiftUIColor, lineWidth: selected ? 1.5 : 1)
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }
}
