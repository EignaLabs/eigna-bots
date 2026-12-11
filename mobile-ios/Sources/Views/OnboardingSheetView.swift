import SwiftUI

/// Dedicated 3-step Mobile-native Eigna Bots Onboarding:
/// Step 1: Language -> Step 2: Cloud Bots or Tailscale Computer Bridge -> Step 3: Ready.
public struct OnboardingSheetView: View {
    @Bindable var store: AppStore
    @Environment(\.eignaPalette) private var palette
    @State private var testingComputer = false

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
                                step2MobileRuntimeView
                            default:
                                step3ReadyView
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
                                Text("Open My Bots")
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

    // MARK: - Step 2: How Your Bots Run on Mobile

    private var step2MobileRuntimeView: some View {
        let isCloud = store.onboardingState.selectedRuntime == .cloud
        let isComputer = store.onboardingState.selectedRuntime == .computer
        return VStack(alignment: .leading, spacing: 14) {
            Label("Mobile Runtime", systemImage: "iphone.radiowaves.left.and.right")
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.infoInk.swiftUIColor)

            Text("How your Bots run on Mobile")
                .font(.title2.weight(.bold))
                .foregroundStyle(palette.ink.swiftUIColor)

            Text("Run always-on Eigna Cloud Bots or connect directly to your Mac or Windows computer over Tailscale.")
                .font(.subheadline)
                .foregroundStyle(palette.muted.swiftUIColor)

            // Option 1: Eigna Cloud Bots
            Button {
                store.onboardingState.selectRuntime(.cloud)
            } label: {
                HStack(alignment: .top, spacing: 12) {
                    Image(systemName: "cloud.fill")
                        .font(.title3)
                        .foregroundStyle(isCloud ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor)
                        .frame(width: 40, height: 40)
                        .background(isCloud ? palette.accent.swiftUIColor : palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                    VStack(alignment: .leading, spacing: 4) {
                        HStack(spacing: 6) {
                            Text("Eigna Cloud Bots")
                                .font(.headline)
                                .foregroundStyle(palette.ink.swiftUIColor)
                            StatusPill("Ready", bg: palette.okBg.swiftUIColor, fg: palette.okInk.swiftUIColor)
                        }
                        Text("24/7 always-on Cloud Bots and isolated microVMs on your account. Ready right away with zero setup.")
                            .font(.caption)
                            .foregroundStyle(palette.muted.swiftUIColor)
                            .multilineTextAlignment(.leading)
                    }
                    Spacer(minLength: 0)
                    Image(systemName: isCloud ? "checkmark.circle.fill" : "circle")
                        .font(.title3)
                        .foregroundStyle(isCloud ? palette.accent.swiftUIColor : palette.muted.swiftUIColor)
                }
                .padding(14)
                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
                .overlay(
                    RoundedRectangle(cornerRadius: 16)
                        .stroke(isCloud ? palette.accent.swiftUIColor : palette.border.swiftUIColor, lineWidth: isCloud ? 1.5 : 1)
                )
            }
            .buttonStyle(.plain)

            // Option 2: Connect to Your Computer (Tailscale / Direct)
            VStack(alignment: .leading, spacing: 12) {
                Button {
                    store.onboardingState.selectRuntime(.computer)
                } label: {
                    HStack(alignment: .top, spacing: 12) {
                        Image(systemName: "desktopcomputer")
                            .font(.title3)
                            .foregroundStyle(isComputer ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor)
                            .frame(width: 40, height: 40)
                            .background(isComputer ? palette.accent.swiftUIColor : palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Connect to Your Computer")
                                .font(.headline)
                                .foregroundStyle(palette.ink.swiftUIColor)
                            Text("Direct Tailscale or LAN connection to your Mac or Windows running Eigna Bots to view and control local Bots.")
                                .font(.caption)
                                .foregroundStyle(palette.muted.swiftUIColor)
                                .multilineTextAlignment(.leading)
                        }
                        Spacer(minLength: 0)
                        Image(systemName: isComputer ? "checkmark.circle.fill" : "circle")
                            .font(.title3)
                            .foregroundStyle(isComputer ? palette.accent.swiftUIColor : palette.muted.swiftUIColor)
                    }
                }
                .buttonStyle(.plain)

                if isComputer {
                    Divider().overlay(palette.border.swiftUIColor)
                    VStack(alignment: .leading, spacing: 8) {
                        TextField("Computer Name (e.g. MacBook Pro)", text: $store.onboardingState.computerNameDraft)
                            .textFieldStyle(.plain)
                            .font(.subheadline)
                            .padding(10)
                            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                            .foregroundStyle(palette.ink.swiftUIColor)

                        TextField("Tailscale Host:Port (e.g. 100.64.0.10:17945)", text: $store.onboardingState.computerHostPortDraft)
                            .textFieldStyle(.plain)
                            .font(.system(.subheadline, design: .monospaced))
                            .autocorrectionDisabled()
                            .textInputAutocapitalization(.never)
                            .padding(10)
                            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                            .foregroundStyle(palette.ink.swiftUIColor)

                        SecureField("256-bit ACP Token from Desktop Settings", text: $store.onboardingState.computerTokenDraft)
                            .textFieldStyle(.plain)
                            .font(.system(.subheadline, design: .monospaced))
                            .autocorrectionDisabled()
                            .textInputAutocapitalization(.never)
                            .padding(10)
                            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                            .foregroundStyle(palette.ink.swiftUIColor)

                        if let status = store.onboardingState.computerTestStatus {
                            Text(status)
                                .font(.caption)
                                .foregroundStyle(status.hasPrefix("Connected") ? palette.okInk.swiftUIColor : palette.warnInk.swiftUIColor)
                        }

                        HStack(spacing: 10) {
                            Button {
                                Task {
                                    testingComputer = true
                                    defer { testingComputer = false }
                                    let name = store.onboardingState.computerNameDraft.trimmingCharacters(in: .whitespacesAndNewlines)
                                    let comp = ConnectedComputer(
                                        name: name.isEmpty ? "My Computer" : name,
                                        hostPort: store.onboardingState.computerHostPortDraft.trimmingCharacters(in: .whitespacesAndNewlines),
                                        token: store.onboardingState.computerTokenDraft.trimmingCharacters(in: .whitespacesAndNewlines)
                                    )
                                    do {
                                        let okMsg = try await RemoteComputerClient.testConnection(computer: comp)
                                        store.onboardingState.computerTestStatus = okMsg
                                        await store.addConnectedComputer(comp)
                                    } catch {
                                        store.onboardingState.computerTestStatus = error.localizedDescription
                                    }
                                }
                            } label: {
                                HStack(spacing: 6) {
                                    if testingComputer { ProgressView().scaleEffect(0.75) }
                                    Text("Test & Pair")
                                        .font(.caption.weight(.semibold))
                                }
                                .padding(.horizontal, 14)
                                .padding(.vertical, 8)
                                .background(palette.accent.swiftUIColor, in: Capsule())
                                .foregroundStyle(palette.accentInk.swiftUIColor)
                            }
                            .disabled(testingComputer)

                            Button("Skip for now · Use Cloud Bots") {
                                store.onboardingState.selectRuntime(.cloud)
                                store.onboardingState.nextStep()
                            }
                            .font(.caption.weight(.medium))
                            .foregroundStyle(palette.muted.swiftUIColor)
                        }
                    }
                }
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(
                RoundedRectangle(cornerRadius: 16)
                    .stroke(isComputer ? palette.accent.swiftUIColor : palette.border.swiftUIColor, lineWidth: isComputer ? 1.5 : 1)
            )
        }
    }

    // MARK: - Step 3: Ready

    private var step3ReadyView: some View {
        VStack(alignment: .leading, spacing: 14) {
            StatusPill("Ready", bg: palette.okBg.swiftUIColor, fg: palette.okInk.swiftUIColor)

            Text("You are ready to go")
                .font(.title2.weight(.bold))
                .foregroundStyle(palette.ink.swiftUIColor)

            Text("Your personal Bots follow you across every organization and stay protected with zero-knowledge sync.")
                .font(.subheadline)
                .foregroundStyle(palette.muted.swiftUIColor)

            VStack(spacing: 10) {
                Toggle(isOn: $store.onboardingState.biometricLockEnabled) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Biometric Lock (Face ID / Touch ID)")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Text("Protect your Keychain vault and Needs you approvals.")
                            .font(.caption)
                            .foregroundStyle(palette.muted.swiftUIColor)
                    }
                }
                .tint(palette.accent.swiftUIColor)
                .padding(14)
                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))

                Toggle(isOn: $store.onboardingState.notificationsEnabled) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Needs You & Routine Alerts")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Text("Get notified when a Bot requests approval or finishes a 24/7 Cloud Routine.")
                            .font(.caption)
                            .foregroundStyle(palette.muted.swiftUIColor)
                    }
                }
                .tint(palette.accent.swiftUIColor)
                .padding(14)
                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
            }
        }
    }
}
