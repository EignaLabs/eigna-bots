import SwiftUI

public struct SettingsView: View {
    @Bindable var store: AppStore
    @Environment(\.eignaPalette) private var palette

    @State private var newVaultKey = ""
    @State private var newVaultValue = ""
    @State private var showChangelogSheet = false
    @State private var newComputerName = ""
    @State private var newComputerHostPort = ""
    @State private var newComputerToken = ""
    @State private var addingComputer = false

    public init(store: AppStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                palette.bg.swiftUIColor.ignoresSafeArea()
                ScrollView {
                    VStack(alignment: .leading, spacing: 18) {
                        // Profile & Org Switcher Card
                        if let account = store.account {
                            VStack(alignment: .leading, spacing: 12) {
                                HStack(spacing: 12) {
                                    ZStack {
                                        Circle()
                                            .fill(palette.elevated.swiftUIColor)
                                            .frame(width: 48, height: 48)
                                            .overlay(Circle().stroke(palette.border.swiftUIColor, lineWidth: 1))
                                        Text(account.initials)
                                            .font(.subheadline.weight(.bold))
                                            .foregroundStyle(palette.ink.swiftUIColor)
                                    }
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(account.displayName)
                                            .font(.headline)
                                            .foregroundStyle(palette.ink.swiftUIColor)
                                        Text(account.email)
                                            .font(.caption)
                                            .foregroundStyle(palette.muted.swiftUIColor)
                                    }
                                    Spacer()
                                    Button {
                                        Task { await store.refreshWorkspace() }
                                    } label: {
                                        Image(systemName: "arrow.clockwise")
                                            .font(.system(size: 13, weight: .semibold))
                                            .foregroundStyle(palette.ink.swiftUIColor)
                                            .frame(width: 30, height: 30)
                                            .background(palette.elevated.swiftUIColor, in: Circle())
                                            .overlay(Circle().stroke(palette.border.swiftUIColor, lineWidth: 1))
                                    }
                                    .accessibilityLabel("Sync")
                                    StatusPill(account.role.capitalized, bg: palette.elevated.swiftUIColor, fg: palette.muted.swiftUIColor)
                                }

                                if account.memberships.count > 1 {
                                    Divider().overlay(palette.border.swiftUIColor)
                                    VStack(alignment: .leading, spacing: 6) {
                                        sectionHeader("Companies", systemImage: "building.2")
                                        HStack(spacing: 8) {
                                            ForEach(account.memberships) { org in
                                                let active = org.orgId == account.orgId
                                                Button {
                                                    Task { await store.switchOrg(to: org) }
                                                } label: {
                                                    HStack(spacing: 6) {
                                                        OrgLogoBadge(
                                                            logoUrl: org.orgLogoUrl,
                                                            size: 16,
                                                            tint: active ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor,
                                                            background: active ? palette.accentInk.swiftUIColor.opacity(0.14) : palette.surface.swiftUIColor,
                                                            border: active ? palette.accentInk.swiftUIColor.opacity(0.28) : palette.border.swiftUIColor
                                                        )
                                                        Text(org.orgDisplayName)
                                                            .font(.caption.weight(.semibold))
                                                    }
                                                    .padding(.horizontal, 10)
                                                    .padding(.vertical, 6)
                                                    .background(active ? palette.accent.swiftUIColor : palette.elevated.swiftUIColor, in: Capsule())
                                                    .foregroundStyle(active ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor)
                                                }
                                            }
                                        }
                                    }
                                }

                                Divider().overlay(palette.border.swiftUIColor)
                                HStack(spacing: 10) {
                                    Button {
                                        Task { await store.switchAccount() }
                                    } label: {
                                        Label("Switch account", systemImage: "arrow.triangle.2.circlepath")
                                            .font(.caption.weight(.semibold))
                                            .frame(maxWidth: .infinity)
                                            .padding(.vertical, 9)
                                            .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                                            .foregroundStyle(palette.ink.swiftUIColor)
                                    }
                                    Button(role: .destructive) {
                                        Task { await store.signOut() }
                                    } label: {
                                        Text(store.t("common.signOut"))
                                            .font(.caption.weight(.semibold))
                                            .frame(maxWidth: .infinity)
                                            .padding(.vertical, 9)
                                            .background(palette.dangerBg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                                            .foregroundStyle(palette.dangerInk.swiftUIColor)
                                    }
                                }
                            }
                            .padding(16)
                            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
                            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
                        }

                        // Cloud Plan, Zero-Card Trial Banner & Stripe Customer Portal (B18)
                        billingCard

                        // Connected Computers (Tailscale / Direct ACP Bridge)
                        connectedComputersCard

                        // Appearance & Dynamic Org Brand Theme
                        appearanceCard

                        // Zero-Knowledge Keychain Vault
                        vaultCard

                        // Release Notes, Replay Onboarding & Sign Out
                        VStack(spacing: 10) {
                            Button {
                                store.openOnboardingReplay()
                            } label: {
                                HStack {
                                    Label(store.t("settings.walkthrough.replayButton"), systemImage: "globe")
                                        .font(.subheadline.weight(.medium))
                                        .foregroundStyle(palette.ink.swiftUIColor)
                                    Spacer()
                                    Image(systemName: "chevron.right")
                                        .font(.caption2.weight(.semibold))
                                        .foregroundStyle(palette.muted.swiftUIColor)
                                }
                                .padding(14)
                                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                                .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
                            }

                            Button {
                                showChangelogSheet = true
                            } label: {
                                HStack {
                                    Label(store.t("settings.updates.releaseChangelog"), systemImage: "doc.text.magnifyingglass")
                                        .font(.subheadline.weight(.medium))
                                        .foregroundStyle(palette.ink.swiftUIColor)
                                    Spacer()
                                    Text("v\(WhatsNewStore.currentAppVersion)")
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(palette.muted.swiftUIColor)
                                    Image(systemName: "chevron.right")
                                        .font(.caption2.weight(.semibold))
                                        .foregroundStyle(palette.muted.swiftUIColor)
                                }
                                .padding(14)
                                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                                .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
                            }

                            Button {
                                store.showWhatsNewModal = true
                            } label: {
                                HStack {
                                    Label("\(store.t("settings.updates.whatsNew")) · v\(WhatsNewStore.currentAppVersion)", systemImage: "sparkles")
                                        .font(.subheadline.weight(.medium))
                                        .foregroundStyle(palette.ink.swiftUIColor)
                                    Spacer()
                                    Image(systemName: "chevron.right")
                                        .font(.caption2.weight(.semibold))
                                        .foregroundStyle(palette.muted.swiftUIColor)
                                }
                                .padding(14)
                                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                                .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
                            }

                            Button(role: .destructive) {
                                Task { await store.signOut() }
                            } label: {
                                Label(store.t("common.signOut"), systemImage: "rectangle.portrait.and.arrow.right")
                                    .font(.subheadline.weight(.semibold))
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 13)
                                    .background(palette.dangerBg.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                                    .foregroundStyle(palette.dangerInk.swiftUIColor)
                            }
                        }
                    }
                    .padding(16)
                }
            }
            .navigationTitle(store.t("settings.title"))
            .navigationBarTitleDisplayMode(.large)
            .sheet(isPresented: $showChangelogSheet) {
                ChangelogSheetView()
                    .environment(\.eignaPalette, palette)
            }
        }
    }

    private func sectionHeader(_ title: String, systemImage: String) -> some View {
        HStack(spacing: 6) {
            Image(systemName: systemImage)
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.muted.swiftUIColor)
            Text(title)
                .font(.caption.weight(.semibold))
                .textCase(.uppercase)
                .tracking(0.6)
                .foregroundStyle(palette.muted.swiftUIColor)
        }
    }

    private var connectedComputersCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    sectionHeader("Connected Computers (Tailscale)", systemImage: "laptopcomputer")
                    Text("Control your Mac or Windows local Bots directly over Tailscale.")
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                }
                Spacer()
                StatusPill(
                    "\(store.connectedComputers.count)",
                    bg: palette.elevated.swiftUIColor,
                    fg: palette.ink.swiftUIColor
                )
            }

            if !store.connectedComputers.isEmpty {
                VStack(spacing: 8) {
                    ForEach(store.connectedComputers) { comp in
                        HStack(spacing: 10) {
                            Image(systemName: "desktopcomputer")
                                .font(.subheadline)
                                .foregroundStyle(comp.isOnline ? palette.okInk.swiftUIColor : palette.muted.swiftUIColor)
                                .frame(width: 32, height: 32)
                                .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 8))
                            VStack(alignment: .leading, spacing: 2) {
                                Text(comp.name)
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                Text(comp.hostPort)
                                    .font(.system(.caption2, design: .monospaced))
                                    .foregroundStyle(palette.muted.swiftUIColor)
                            }
                            Spacer()
                            Button("Test") {
                                Task { await store.testConnectedComputer(id: comp.id) }
                            }
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(palette.elevated.swiftUIColor, in: Capsule())
                            .foregroundStyle(palette.ink.swiftUIColor)

                            Button {
                                store.removeConnectedComputer(id: comp.id)
                            } label: {
                                Image(systemName: "trash")
                                    .font(.caption)
                                    .foregroundStyle(palette.dangerInk.swiftUIColor)
                            }
                        }
                        .padding(10)
                        .background(palette.elevated.swiftUIColor.opacity(0.6), in: RoundedRectangle(cornerRadius: 12))
                    }
                }
            }

            VStack(spacing: 8) {
                TextField("Computer Name (e.g. MacBook Pro)", text: $newComputerName)
                    .textFieldStyle(.plain)
                    .font(.subheadline)
                    .padding(10)
                    .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .foregroundStyle(palette.ink.swiftUIColor)

                TextField("Tailscale Host:Port (e.g. 100.64.0.10:17945)", text: $newComputerHostPort)
                    .textFieldStyle(.plain)
                    .font(.system(.subheadline, design: .monospaced))
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)
                    .padding(10)
                    .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .foregroundStyle(palette.ink.swiftUIColor)

                SecureField("256-bit ACP Token", text: $newComputerToken)
                    .textFieldStyle(.plain)
                    .font(.system(.subheadline, design: .monospaced))
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)
                    .padding(10)
                    .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .foregroundStyle(palette.ink.swiftUIColor)

                Button {
                    Task {
                        addingComputer = true
                        defer { addingComputer = false }
                        let cleanName = newComputerName.trimmingCharacters(in: .whitespacesAndNewlines)
                        let comp = ConnectedComputer(
                            name: cleanName.isEmpty ? "My Computer" : cleanName,
                            hostPort: newComputerHostPort.trimmingCharacters(in: .whitespacesAndNewlines),
                            token: newComputerToken.trimmingCharacters(in: .whitespacesAndNewlines)
                        )
                        do {
                            _ = try await RemoteComputerClient.testConnection(computer: comp)
                            await store.addConnectedComputer(comp)
                            newComputerName = ""
                            newComputerHostPort = ""
                            newComputerToken = ""
                        } catch {
                            store.showToast(error.localizedDescription)
                        }
                    }
                } label: {
                    HStack {
                        if addingComputer { ProgressView().scaleEffect(0.8) }
                        Text("Test & Connect Computer")
                            .font(.subheadline.weight(.semibold))
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 11)
                    .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                    .foregroundStyle(palette.accentInk.swiftUIColor)
                }
                .disabled(addingComputer || newComputerHostPort.trimmingCharacters(in: .whitespaces).isEmpty || newComputerToken.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        }
        .padding(16)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    private var billingCard: some View {
        let billing = store.billingStatus
        return VStack(alignment: .leading, spacing: 12) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    sectionHeader("Cloud Subscription", systemImage: "creditcard")
                    Text(billing?.displayName ?? "Eigna Cloud")
                        .font(.headline)
                        .foregroundStyle(palette.ink.swiftUIColor)
                }
                Spacer()
                StatusPill(
                    billing?.isUnlimited == true ? "Unlimited" : (billing?.plan.uppercased() ?? "FREE"),
                    bg: palette.elevated.swiftUIColor,
                    fg: palette.ink.swiftUIColor
                )
            }

            // Prominent zero-card Trial countdown banner
            if let trialBanner = billing?.trialBannerText {
                HStack(spacing: 8) {
                    Image(systemName: "clock.badge.checkmark.fill")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(palette.okInk.swiftUIColor)
                    Text(trialBanner)
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(palette.okInk.swiftUIColor)
                    Spacer()
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .background(palette.okBg.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
            }

            if let limits = billing?.limits {
                HStack(spacing: 12) {
                    quotaTile(label: "Cloud VMs", value: "\(limits.maxCloudVms)")
                    quotaTile(label: "VM Hours / mo", value: "\(limits.monthlyVmHoursCap)h")
                    quotaTile(label: "RPM Cap", value: "\(limits.rpmCap)")
                }
            }

            Button {
                Task { await store.openBillingPortal() }
            } label: {
                HStack {
                    Image(systemName: "creditcard.fill")
                        .font(.subheadline)
                    Text("Manage billing")
                        .font(.subheadline.weight(.semibold))
                    Spacer()
                    Image(systemName: "arrow.up.right")
                        .font(.caption.weight(.bold))
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                .foregroundStyle(palette.accentInk.swiftUIColor)
            }
        }
        .padding(16)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    private func quotaTile(label: String, value: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(value)
                .font(.subheadline.weight(.bold))
                .foregroundStyle(palette.ink.swiftUIColor)
            Text(label)
                .font(.caption2)
                .foregroundStyle(palette.muted.swiftUIColor)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(10)
        .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
    }

    private var appearanceCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            sectionHeader(store.t("settings.appearance.orgThemeTitle"), systemImage: "paintpalette")

            Picker("Theme", selection: Binding(
                get: { store.themePreference },
                set: { store.setThemePreference($0) }
            )) {
                ForEach(ThemePreference.allCases) { mode in
                    Text(mode.label).tag(mode)
                }
            }
            .pickerStyle(.segmented)

            Divider().overlay(palette.border.swiftUIColor)

            VStack(alignment: .leading, spacing: 6) {
                Label(store.t("settings.language.title"), systemImage: "globe")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(palette.muted.swiftUIColor)

                Picker(store.t("settings.language.title"), selection: Binding(
                    get: { store.language },
                    set: { store.setLanguage($0) }
                )) {
                    ForEach(AppLanguage.allCases) { option in
                        Text(option.nativeName).tag(option)
                    }
                }
                .pickerStyle(.segmented)
            }

            Divider().overlay(palette.border.swiftUIColor)

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(BrandPreset.all) { preset in
                        let selected = store.orgBrandTheme == preset.palette
                        Button {
                            Task { await store.applyBrandPreset(preset) }
                        } label: {
                            HStack(spacing: 6) {
                                Circle()
                                    .fill(RGBColor(hex: preset.palette?.accent ?? "#8E95A2")?.swiftUIColor ?? .gray)
                                    .frame(width: 12, height: 12)
                                Text(preset.name)
                                    .font(.caption.weight(.semibold))
                            }
                            .padding(.horizontal, 10)
                            .padding(.vertical, 7)
                            .background(selected ? palette.accent.swiftUIColor : palette.elevated.swiftUIColor, in: Capsule())
                            .foregroundStyle(selected ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor)
                        }
                    }
                }
            }
        }
        .padding(16)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    private var vaultCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                sectionHeader("Zero-Knowledge Keychain Vault", systemImage: "lock.fill")
                Spacer()
                StatusPill("iOS Keychain", bg: palette.elevated.swiftUIColor, fg: palette.muted.swiftUIColor, icon: "lock.shield.fill")
            }

            if store.vaultSecrets.isEmpty {
                Text("No local Vault secrets yet. Store environment tokens or op:// pointers sealed in iOS Keychain.")
                    .font(.caption)
                    .foregroundStyle(palette.muted.swiftUIColor)
            } else {
                ForEach(store.vaultSecrets) { entry in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(entry.key)
                                .font(.system(.caption, design: .monospaced).weight(.semibold))
                                .foregroundStyle(palette.ink.swiftUIColor)
                            Text(entry.maskedPreview)
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundStyle(palette.muted.swiftUIColor)
                        }
                        Spacer()
                        Button(role: .destructive) {
                            store.deleteVaultSecret(key: entry.key)
                        } label: {
                            Image(systemName: "trash")
                                .font(.caption)
                        }
                    }
                    .padding(9)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                }
            }

            HStack(spacing: 8) {
                TextField("KEY_NAME", text: $newVaultKey)
                    .font(.system(.caption, design: .monospaced))
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled()
                    .padding(9)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                SecureField("Secret or op://...", text: $newVaultValue)
                    .font(.system(.caption, design: .monospaced))
                    .padding(9)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                Button("Seal") {
                    store.saveVaultSecret(key: newVaultKey, value: newVaultValue)
                    newVaultKey = ""
                    newVaultValue = ""
                }
                .font(.caption.weight(.semibold))
                .padding(.horizontal, 12)
                .padding(.vertical, 9)
                .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                .foregroundStyle(palette.accentInk.swiftUIColor)
            }
        }
        .padding(16)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }
}

private struct ChangelogSheetView: View {
    @Environment(\.eignaPalette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ZStack {
                palette.bg.swiftUIColor.ignoresSafeArea()
                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        ForEach(WhatsNewStore.releaseChangelog) { entry in
                            VStack(alignment: .leading, spacing: 8) {
                                HStack {
                                    Text("v\(entry.version)")
                                        .font(.subheadline.weight(.bold))
                                        .foregroundStyle(palette.ink.swiftUIColor)
                                    StatusPill(
                                        entry.kind == .feature ? "Feature" : "Fix",
                                        bg: entry.kind == .feature ? palette.infoBg.swiftUIColor : palette.elevated.swiftUIColor,
                                        fg: entry.kind == .feature ? palette.infoInk.swiftUIColor : palette.muted.swiftUIColor
                                    )
                                    Spacer()
                                    Text(entry.date)
                                        .font(.caption2)
                                        .foregroundStyle(palette.muted.swiftUIColor)
                                }
                                Text(entry.title)
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(palette.ink.swiftUIColor)
                                ForEach(entry.bullets, id: \.self) { bullet in
                                    HStack(alignment: .top, spacing: 6) {
                                        Text("•")
                                            .foregroundStyle(palette.muted.swiftUIColor)
                                        Text(bullet)
                                            .font(.caption)
                                            .foregroundStyle(palette.muted.swiftUIColor)
                                    }
                                }
                            }
                            .padding(14)
                            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                            .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
                        }
                    }
                    .padding(16)
                }
            }
            .navigationTitle("Release Changelog")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
    }
}
