import AuthenticationServices
import Foundation
import SwiftUI
import UIKit

public enum AppTab: String, CaseIterable, Hashable, Sendable {
    case chats
    case models
    case plugins
    case needsYou
    case settings
}

public enum FixtureLaunchScreen: String, Sendable {
    case login
    case chat
    case vmFullscreen = "vm-fullscreen"
    case plugins
    case channelPairing = "channel-pairing"
    case settings
    case whatsNew = "whats-new"
}

public struct VaultSecretEntry: Codable, Equatable, Identifiable, Sendable {
    public var id: String { key }
    public let key: String
    public let maskedPreview: String
    public let isOnePasswordRef: Bool

    public init(key: String, maskedPreview: String, isOnePasswordRef: Bool = false) {
        self.key = key
        self.maskedPreview = maskedPreview
        self.isOnePasswordRef = isOnePasswordRef
    }
}

@MainActor
@Observable
public final class AppStore {
    public static let builtinPlugins: [PluginDescriptor] = [
        PluginDescriptor(
            slug: "google-workspace",
            name: "Google Workspace",
            subtitle: "1-click bundle for Gmail, Calendar, Drive, and Sheets",
            category: .oauth,
            icon: "square.grid.2x2.fill",
            supportsOAuth: true,
            supportsMultiAccount: true,
            requiresHumanApproval: false,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "gmail",
            name: "Gmail",
            subtitle: "Multi-account inbox search, threads, and ready drafts",
            category: .oauth,
            icon: "envelope.fill",
            supportsOAuth: true,
            supportsMultiAccount: true,
            requiresHumanApproval: false,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "google-calendar",
            name: "Google Calendar",
            subtitle: "Agenda sync, availability checks, and gated event writes",
            category: .oauth,
            icon: "calendar",
            supportsOAuth: true,
            supportsMultiAccount: true,
            requiresHumanApproval: true,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "google-drive",
            name: "Google Drive",
            subtitle: "Search docs, folders, and shared workspace files",
            category: .oauth,
            icon: "externaldrive.fill.badge.icloud",
            supportsOAuth: true,
            supportsMultiAccount: true,
            requiresHumanApproval: false,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "google-sheets",
            name: "Google Sheets",
            subtitle: "Read structured tables, models, and KPI ranges",
            category: .oauth,
            icon: "tablecells.fill",
            supportsOAuth: true,
            supportsMultiAccount: true,
            requiresHumanApproval: false,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "github",
            name: "GitHub",
            subtitle: "Repositories, issues, pull requests, and CI status",
            category: .oauth,
            icon: "chevron.left.forwardslash.chevron.right",
            supportsOAuth: true,
            supportsMultiAccount: false,
            requiresHumanApproval: false,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "slack",
            name: "Slack",
            subtitle: "Channels, digests, and team mentions",
            category: .oauth,
            icon: "number.square.fill",
            supportsOAuth: true,
            supportsMultiAccount: false,
            requiresHumanApproval: false,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "linear",
            name: "Linear",
            subtitle: "Issues, sprint cycles, and triage status",
            category: .oauth,
            icon: "line.3.horizontal.decrease.circle.fill",
            supportsOAuth: true,
            supportsMultiAccount: false,
            requiresHumanApproval: false,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "stripe",
            name: "Stripe",
            subtitle: "Customers, invoices, and subscription revenue metrics",
            category: .oauth,
            icon: "creditcard.fill",
            supportsOAuth: true,
            supportsMultiAccount: false,
            requiresHumanApproval: false,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "whatsapp-business",
            name: "WhatsApp Business",
            subtitle: "Cloud API templates and native QR linked-device pairing",
            category: .messaging,
            icon: "message.fill",
            supportsOAuth: false,
            supportsMultiAccount: false,
            requiresHumanApproval: true,
            pairingChannel: "whatsapp"
        ),
        PluginDescriptor(
            slug: "telegram",
            name: "Telegram",
            subtitle: "Bot channels and direct updates gated before delivery",
            category: .messaging,
            icon: "paperplane.fill",
            supportsOAuth: false,
            supportsMultiAccount: false,
            requiresHumanApproval: true,
            pairingChannel: "telegram"
        ),
        PluginDescriptor(
            slug: "signal",
            name: "Signal",
            subtitle: "Encrypted threads with native QR linked-device pairing",
            category: .messaging,
            icon: "lock.bubble.fill",
            supportsOAuth: false,
            supportsMultiAccount: false,
            requiresHumanApproval: true,
            pairingChannel: "signal"
        ),
        PluginDescriptor(
            slug: "zernio",
            name: "Zernio",
            subtitle: "Multi-channel social drafts and scheduled publishing",
            category: .social,
            icon: "megaphone.fill",
            supportsOAuth: false,
            supportsMultiAccount: false,
            requiresHumanApproval: true,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "x",
            name: "X",
            subtitle: "Timeline research and approval-gated posts",
            category: .social,
            icon: "at.circle.fill",
            supportsOAuth: false,
            supportsMultiAccount: false,
            requiresHumanApproval: true,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "higgsfield",
            name: "Higgsfield",
            subtitle: "Studio visual generation and creative motion assets",
            category: .social,
            icon: "film.stack.fill",
            supportsOAuth: false,
            supportsMultiAccount: false,
            requiresHumanApproval: false,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "figma",
            name: "Figma",
            subtitle: "Inspect files, components, design tokens, frame exports, and review comments (posting comments asks in Needs you).",
            category: .social,
            icon: "paintbrush.pointed.fill",
            supportsOAuth: false,
            supportsMultiAccount: false,
            requiresHumanApproval: true,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "blender",
            name: "Blender",
            subtitle: "Inspect 3D scenes, objects, materials, and viewport previews (bpy scripts ask in Needs you).",
            category: .social,
            icon: "cube.transparent.fill",
            supportsOAuth: false,
            supportsMultiAccount: false,
            requiresHumanApproval: true,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "edel-markets",
            name: "Edel Markets",
            subtitle: "Spot, Perps, Swaps / RFQ, calibrated forecasts, risk checks, and gated trade actions.",
            category: .finance,
            icon: "chart.xyaxis.line",
            supportsOAuth: false,
            supportsMultiAccount: false,
            requiresHumanApproval: true,
            pairingChannel: nil
        ),
        PluginDescriptor(
            slug: "1password",
            name: "1Password",
            subtitle: "Metadata-only op:// secret references, zero raw values in chat",
            category: .secrets,
            icon: "key.fill",
            supportsOAuth: false,
            supportsMultiAccount: false,
            requiresHumanApproval: false,
            pairingChannel: nil
        ),
    ]

    // Dependencies
    public let api: EignaAPIClient
    public let secrets: SecretStoring
    public let voiceController = VoiceAudioController()

    // Navigation & Modals
    public var selectedTab: AppTab = .chats
    public var selectedBotId: String?
    public var showBotForgeSheet = false
    public var forgePreselectedModelId: String?
    public var showWhatsNewModal = false
    public var showOnboardingSheet = false
    public var onboardingCompleted = false
    public var onboardingState = OnboardingState()
    public var language: AppLanguage = .en
    public var showVMFullscreenForBotId: String?
    public var channelPairingBotId: String?
    public var channelPairingSelectedChannel: String = "whatsapp"
    public var safariURL: URL?
    public var toastMessage: String?
    public var isLoading = false

    // Theme
    public var themePreference: ThemePreference = .dark
    public var orgBrandTheme: BrandThemePalette?

    // Auth & Org
    public var account: EignaAccount?
    public var sessionCookie: String?
    public private(set) var accountOwnerEmail: String?
    public var forceSwitchAccountHandoff: Bool = false
    public var authError: String?
    public var pendingChallengeId: String?
    public var pendingEmail: String = ""
    public var isAuthenticating = false
    public var isSwitchingOrg = false
    private var pendingAuthHandoff: (handoffId: String, codeVerifier: String)?

    // Connected Computers (Tailscale / Direct ACP Bridge)
    public var connectedComputers: [ConnectedComputer] = []

    // Billing (B18)
    public var billingStatus: CloudBillingStatus?

    // Bots, Groups & Chat
    public var hideOrchestrator = false
    public var orchestratorSessionActive = false
    public var bots: [BotProfile] = []

    /// Returns `true` when the user has at least one top-level custom Bot beyond Orchestrator.
    public var hasCustomUserBots: Bool {
        bots.contains { !$0.isSubBot && !$0.isOrchestrator && $0.id != "cw-general" }
    }

    /// Ephemeral Orchestrator visibility rule (v0.23.9):
    /// Visible when user has 0 custom top-level Bots or while actively creating a new Bot;
    /// hidden from the main list once >= 1 custom Bot exists.
    public var isOrchestratorVisibleInSidebar: Bool {
        if orchestratorSessionActive { return true }
        if hasCustomUserBots { return false }
        return !hideOrchestrator
    }
    public var groups: [BotGroup] = []
    public var messagesByBot: [String: [ChatMessage]] = [:]
    public var models: [EignaModelItem] = []

    // Cloud VMs
    public var cloudVMs: [String: CloudVMView] = [:]
    public var vmScreens: [String: CloudVMScreenSnapshot] = [:]
    public var vmTakeoverActive: [String: Bool] = [:]
    public var vmInputInFlight: [String: Bool] = [:]
    public var vmTerminalLog: [String: String] = [:]
    public var vmFiles: [String: [CloudVMFileEntry]] = [:]

    // Native QR Channel Pairing (`/v1/cloud-vms/{bot_id}/channels/*`)
    public var vmChannelsByBot: [String: [ChannelState]] = [:]
    public var channelPairingLoading = false
    public var channelPairingBusy = false
    public var channelPairingError: String?

    // 24/7 Cloud Routines (B19)
    public var routines: [BotRoutine] = []
    public var routineRuns: [BotRoutineRun] = []

    // Secretary Bot Second-Brain & Relationship Map
    public var secondBrain = SecondBrainState()

    // Plugins, OAuth, MCP & 1Password
    public var oauthProviders: [PluginOAuthProviderInfo] = []
    public var connectedAccounts: [ConnectedPluginAccount] = []
    public var mcpServers: [CustomMCPServer] = []
    public var onePasswordRefs: [OnePasswordReference] = []

    // Needs You Approvals
    public var approvals: [ApprovalItem] = []

    // Voice & Vault
    public var voices: [BotVoiceProfile] = BotVoiceProfile.builtIn
    public var vaultSecrets: [VaultSecretEntry] = []

    // Fixture mode flag (only active when explicitly launched via CLI flag in Simulator QA)
    public private(set) var activeFixtureScreen: FixtureLaunchScreen?

    public var isSignedIn: Bool {
        account != nil
    }

    public var pendingApprovalCount: Int {
        approvals.filter { $0.decision == .pending }.count
    }

    public var authCredentials: EignaAuthCredentials {
        EignaAuthCredentials(
            sessionCookie: sessionCookie,
            apiKey: secrets.string(forKey: KeychainKey.apiKey.rawValue)
        )
    }

    public init(
        api: EignaAPIClient = EignaAPIClient(),
        secrets: SecretStoring = KeychainStore(),
        launchArguments: [String] = ProcessInfo.processInfo.arguments
    ) {
        self.api = api
        self.secrets = secrets

        if let savedTheme = UserDefaults.standard.string(forKey: "eigna.theme.preference"),
           let pref = ThemePreference(rawValue: savedTheme) {
            self.themePreference = pref
        }
        if let savedLang = UserDefaults.standard.string(forKey: I18nStore.languageStorageKey) {
            self.language = AppLanguage.fromCode(savedLang)
        }
        self.onboardingCompleted = UserDefaults.standard.bool(forKey: I18nStore.onboardingCompletedStorageKey)
        restoreConnectedComputers()

        // Check explicit Simulator visual verification launch arguments ONLY.
        if let fixtureArg = launchArguments.first(where: { $0.hasPrefix("--eigna-fixture-screen=") }) {
            let value = String(fixtureArg.dropFirst("--eigna-fixture-screen=".count))
            if let screen = FixtureLaunchScreen(rawValue: value) {
                let themeArg = launchArguments.first(where: { $0.hasPrefix("--eigna-fixture-theme=") })
                    .map { String($0.dropFirst("--eigna-fixture-theme=".count)) }
                applyFixtureState(screen: screen, themeOverride: themeArg)
                return
            }
        }

        restoreSessionFromKeychain()
    }

    public func resolvedPalette(systemScheme: ColorScheme) -> EignaPalette {
        let isDark: Bool
        switch themePreference {
        case .dark: isDark = true
        case .light: isDark = false
        case .system: isDark = (systemScheme == .dark)
        }
        return EignaPalette.resolve(isDark: isDark, brand: orgBrandTheme)
    }

    public var preferredColorScheme: ColorScheme? {
        switch themePreference {
        case .system: return nil
        case .dark: return .dark
        case .light: return .light
        }
    }

    // MARK: - Keychain Restoration & Per-Account Isolation

    public static func normalizeEmail(_ raw: String?) -> String? {
        guard let raw else { return nil }
        let clean = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return clean.isEmpty ? nil : clean
    }

    public static func buildHandoffURL(
        authorizationUrl: String,
        provider: String?,
        switchAccount: Bool
    ) -> String {
        var urlString = authorizationUrl.trimmingCharacters(in: .whitespacesAndNewlines)
        let cleanProvider = (provider ?? "").trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if !cleanProvider.isEmpty, !urlString.contains("provider=") {
            let separator = urlString.contains("?") ? "&" : "?"
            let encoded = cleanProvider.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? cleanProvider
            urlString += "\(separator)provider=\(encoded)"
        }
        if switchAccount, !urlString.contains("switch_account=") {
            let separator = urlString.contains("?") ? "&" : "?"
            urlString += "\(separator)switch_account=1"
        }
        return urlString
    }

    public func resetWorkspaceForAccountIsolation() {
        bots = [Self.defaultOrchestratorBot()]
        groups = []
        messagesByBot = [:]
        models = []
        billingStatus = nil
        orgBrandTheme = nil
        cloudVMs = [:]
        vmScreens = [:]
        vmTakeoverActive = [:]
        vmInputInFlight = [:]
        vmTerminalLog = [:]
        vmFiles = [:]
        vmChannelsByBot = [:]
        routines = []
        routineRuns = []
        oauthProviders = []
        connectedAccounts = []
        mcpServers = []
        onePasswordRefs = []
        approvals = []
        voices = BotVoiceProfile.builtIn
        vaultSecrets = []
        hideOrchestrator = false
    }

    private func restoreSessionFromKeychain() {
        let cookie = secrets.string(forKey: KeychainKey.sessionCookie.rawValue)
        let cachedJSON = secrets.string(forKey: KeychainKey.cachedAccountJSON.rawValue)
        if let cookie, !cookie.isEmpty,
           let jsonData = cachedJSON?.data(using: .utf8),
           let restoredAccount = try? JSONDecoder().decode(EignaAccount.self, from: jsonData) {
            self.sessionCookie = cookie
            self.account = restoredAccount
            self.accountOwnerEmail = Self.normalizeEmail(restoredAccount.email)
            self.bots = [Self.defaultOrchestratorBot()]
            restoreVaultEntries()
            checkWhatsNewGate()
            Task { await refreshWorkspace() }
        }
    }

    public func applySignedInAccount(_ account: EignaAccount, cookie: String?) {
        persistSession(account: account, cookie: cookie)
    }

    public func persistSession(account: EignaAccount, cookie: String?) {
        let prevEmail = accountOwnerEmail ?? Self.normalizeEmail(self.account?.email)
        let newEmail = Self.normalizeEmail(account.email)
        let samePerson = (prevEmail == newEmail)
        if !samePerson {
            resetWorkspaceForAccountIsolation()
        }
        // Never collapse memberships if a partial response omitted the full list for the SAME person.
        let preservedMemberships: [EignaMembership]
        if samePerson, let existing = self.account, existing.memberships.count > account.memberships.count, account.memberships.count <= 1 {
            preservedMemberships = existing.memberships
        } else {
            preservedMemberships = account.memberships
        }
        let mergedAccount = EignaAccount(
            userId: account.userId,
            email: account.email,
            name: account.name,
            role: account.role,
            orgId: account.orgId,
            orgSlug: account.orgSlug,
            orgName: account.orgName,
            approved: account.approved,
            memberships: preservedMemberships
        )
        self.account = mergedAccount
        self.accountOwnerEmail = newEmail
        self.forceSwitchAccountHandoff = false
        // Never overwrite an existing valid sessionCookie when the server did not rotate Set-Cookie.
        if let cookie = cookie?.trimmingCharacters(in: .whitespacesAndNewlines), !cookie.isEmpty {
            self.sessionCookie = cookie
            try? secrets.set(cookie, forKey: KeychainKey.sessionCookie.rawValue)
        }
        try? secrets.set(mergedAccount.orgId, forKey: KeychainKey.orgId.rawValue)
        if let encoded = try? JSONEncoder().encode(mergedAccount),
           let str = String(data: encoded, encoding: .utf8) {
            try? secrets.set(str, forKey: KeychainKey.cachedAccountJSON.rawValue)
        }
        if bots.isEmpty {
            bots = [Self.defaultOrchestratorBot()]
        }
        checkWhatsNewGate()
    }

    private static func defaultOrchestratorBot() -> BotProfile {
        BotProfile(
            id: "cw-general",
            name: "Orchestrator Bot",
            role: "Routes requests across your models, Cloud VMs, and plugins",
            modelId: "eigna-base",
            systemPrompt: "Coordinate workspace tasks cleanly and ask before external writes.",
            runtimeMode: .cloud,
            cloudVMState: "awake",
            isOrchestrator: true,
            pinned: true,
            unreadCount: 0,
            voiceId: "eigna-aria",
            reasoningEffort: .medium,
            skills: ["routing", "workspace-summary"],
            avatarSymbol: "circle.hexagongrid.fill"
        )
    }

    // MARK: - i18n, Onboarding & What's New SemVer Gate (#185)

    public func t(_ key: String, args: [String: String] = [:]) -> String {
        I18nStore.shared.t(key, lang: language, args: args)
    }

    public func setLanguage(_ newLanguage: AppLanguage) {
        language = newLanguage
        UserDefaults.standard.set(newLanguage.code, forKey: I18nStore.languageStorageKey)
    }

    public func openOnboardingReplay() {
        showWhatsNewModal = false
        onboardingState.step = 0
        showOnboardingSheet = true
    }

    public func completeOnboarding() {
        onboardingCompleted = true
        showOnboardingSheet = false
        showWhatsNewModal = false
        UserDefaults.standard.set(true, forKey: I18nStore.onboardingCompletedStorageKey)
        // Mark Spotlight seen so a brand-new user never sees both Onboarding and Spotlight collide.
        UserDefaults.standard.set(WhatsNewStore.currentAppVersion, forKey: WhatsNewStore.lastSeenStorageKey)
        onboardingState.step = 0
    }

    public func checkWhatsNewGate() {
        guard isSignedIn else {
            showOnboardingSheet = false
            showWhatsNewModal = false
            return
        }
        if !onboardingCompleted {
            onboardingState.step = 0
            showOnboardingSheet = true
            showWhatsNewModal = false
            return
        }
        let seen = UserDefaults.standard.string(forKey: WhatsNewStore.lastSeenStorageKey)
        showWhatsNewModal = WhatsNewStore.shouldShowFeatureModal(
            currentVersion: WhatsNewStore.currentAppVersion,
            lastSeenVersion: seen,
            isLoggedIn: isSignedIn
        )
    }

    public func dismissWhatsNew() {
        UserDefaults.standard.set(WhatsNewStore.currentAppVersion, forKey: WhatsNewStore.lastSeenStorageKey)
        showWhatsNewModal = false
    }

    public func setBotAutoApprovePermissions(botId: String, enabled: Bool) {
        guard let idx = bots.firstIndex(where: { $0.id == botId }) else { return }
        bots[idx].autoApprovePermissions = enabled
    }

    // MARK: - Auth Actions

    public func requestEmailCode(email: String) async {
        let clean = email.trimmingCharacters(in: .whitespacesAndNewlines)
        guard clean.contains("@"), clean.contains(".") else {
            authError = "Enter a valid work email address."
            return
        }
        isAuthenticating = true
        authError = nil
        defer { isAuthenticating = false }
        do {
            let res = try await api.requestEmailCode(email: clean)
            pendingEmail = clean
            pendingChallengeId = res.challengeId
            showToast(res.message)
        } catch {
            authError = error.localizedDescription
        }
    }

    public func verifyEmailCode(code: String) async {
        guard let challengeId = pendingChallengeId else {
            authError = "Request a sign-in code first."
            return
        }
        isAuthenticating = true
        authError = nil
        defer { isAuthenticating = false }
        do {
            let cookie = try await api.verifyEmailCode(challengeId: challengeId, code: code)
            let creds = EignaAuthCredentials(sessionCookie: cookie)
            let loadedAccount = try await api.fetchSession(auth: creds)
            pendingChallengeId = nil
            persistSession(account: loadedAccount, cookie: cookie)
            await refreshWorkspace()
        } catch {
            authError = error.localizedDescription
        }
    }

    public func signInWithBrowserProvider(_ provider: String) async {
        isAuthenticating = true
        authError = nil
        defer { isAuthenticating = false }
        do {
            let cleanProvider = provider.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            let pkce = EignaAPIClient.generatePKCES256()
            let handoff = try await api.startAuthHandoff(codeChallenge: pkce.challenge)
            pendingAuthHandoff = (handoffId: handoff.handoffId, codeVerifier: pkce.verifier)

            let urlString = Self.buildHandoffURL(
                authorizationUrl: handoff.authorizationUrl,
                provider: cleanProvider,
                switchAccount: forceSwitchAccountHandoff
            )
            guard let url = URL(string: urlString) else {
                pendingAuthHandoff = nil
                throw EignaAPIError.invalidURL(urlString)
            }

            var targetHandoffId = handoff.handoffId
            do {
                let callbackURL = try await WebAuthSessionCoordinator.shared.startAuthSession(
                    url: url,
                    callbackURLScheme: EignaAPIClient.mobileAuthCallbackScheme,
                    prefersEphemeral: forceSwitchAccountHandoff
                )
                if let parsed = EignaAPIClient.parseAuthCallbackURL(callbackURL) {
                    switch parsed {
                    case .error(let message):
                        pendingAuthHandoff = nil
                        authError = message
                        return
                    case .handoff(let returnedId):
                        targetHandoffId = returnedId
                    }
                }
            } catch let authErr as ASWebAuthenticationSessionError where authErr.code == .canceledLogin {
                if isSignedIn {
                    pendingAuthHandoff = nil
                    return
                }
                // User dismissed the sheet; check once in case sign-in already completed before dismissal.
                if await completeAuthHandoff(handoffId: targetHandoffId, codeVerifier: pkce.verifier, maxAttempts: 1) {
                    return
                }
                pendingAuthHandoff = nil
                return
            }

            if isSignedIn {
                pendingAuthHandoff = nil
                return
            }
            _ = await completeAuthHandoff(handoffId: targetHandoffId, codeVerifier: pkce.verifier, maxAttempts: 5)
        } catch {
            pendingAuthHandoff = nil
            authError = error.localizedDescription
        }
    }

    @discardableResult
    private func completeAuthHandoff(handoffId: String, codeVerifier: String, maxAttempts: Int = 5) async -> Bool {
        for attempt in 0..<max(1, maxAttempts) {
            do {
                let outcome = try await api.exchangeAuthHandoff(
                    handoffId: handoffId,
                    codeVerifier: codeVerifier
                )
                switch outcome {
                case .complete(let loadedAccount, let cookie):
                    pendingAuthHandoff = nil
                    authError = nil
                    persistSession(account: loadedAccount, cookie: cookie)
                    await refreshWorkspace()
                    return true
                case .refused(_, let message):
                    pendingAuthHandoff = nil
                    authError = message
                    return false
                case .pending:
                    if attempt + 1 < maxAttempts {
                        try? await Task.sleep(for: .milliseconds(700))
                    }
                }
            } catch {
                pendingAuthHandoff = nil
                authError = error.localizedDescription
                return false
            }
        }
        if maxAttempts > 1 {
            authError = "Sign-in is still pending. Complete approval in the browser and try again."
        }
        return false
    }

    public func switchOrg(to membership: EignaMembership) async {
        guard activeFixtureScreen == nil else {
            if let current = account {
                account = EignaAccount(
                    userId: current.userId,
                    email: current.email,
                    name: current.name,
                    role: membership.role,
                    orgId: membership.orgId,
                    orgSlug: membership.orgSlug,
                    orgName: membership.orgDisplayName,
                    orgLogoUrl: membership.orgLogoUrl,
                    approved: true,
                    memberships: current.memberships
                )
                showToast("Switched to \(membership.orgDisplayName)")
            }
            return
        }
        guard !isSwitchingOrg else { return }
        isSwitchingOrg = true
        defer { isSwitchingOrg = false }
        do {
            let (updated, rotatedCookie) = try await api.switchOrg(auth: authCredentials, orgSlug: membership.orgSlug)
            // Bots belong to the person, NEVER per-organization: persistSession & refreshWorkspace
            // update active org models/billing/theme while preserving all personal Bots.
            persistSession(account: updated, cookie: rotatedCookie)
            await refreshWorkspace()
            showToast("Switched to \(updated.orgName)")
        } catch {
            showToast("Switch failed: \(error.localizedDescription)")
        }
    }

    public func signOut() async {
        let creds = authCredentials
        if activeFixtureScreen == nil, creds.hasCredentials {
            try? await api.logout(auth: creds)
        }
        secrets.delete(forKey: KeychainKey.sessionCookie.rawValue)
        secrets.delete(forKey: KeychainKey.cachedAccountJSON.rawValue)
        secrets.delete(forKey: KeychainKey.orgId.rawValue)
        sessionCookie = nil
        account = nil
        accountOwnerEmail = nil
        forceSwitchAccountHandoff = true
        pendingAuthHandoff = nil
        resetWorkspaceForAccountIsolation()
        showWhatsNewModal = false
        showOnboardingSheet = false
    }

    public func switchAccount() async {
        await signOut()
        forceSwitchAccountHandoff = true
        await signInWithBrowserProvider("")
    }

    // MARK: - Live Workspace Sync

    public func refreshWorkspace() async {
        guard activeFixtureScreen == nil, authCredentials.hasCredentials else { return }
        isLoading = true
        defer { isLoading = false }
        let creds = authCredentials

        async let modelsTask = try? api.fetchModels(auth: creds)
        async let billingTask = try? api.fetchCloudBillingStatus(auth: creds)
        async let themeTask = try? api.fetchOrgTheme(auth: creds)
        async let routinesTask = try? api.listRoutines(auth: creds)
        async let runsTask = try? api.listRoutineRuns(auth: creds)
        async let vmsTask = try? api.listCloudVMs(auth: creds)
        async let providersTask = try? api.fetchPluginOAuthProviders(auth: creds)
        async let voicesTask = try? api.fetchBotVoices(auth: creds)
        async let botSyncTask = try? api.fetchBotSync(auth: creds)

        if let loadedModels = await modelsTask { self.models = loadedModels }
        if let loadedBilling = await billingTask { self.billingStatus = loadedBilling }
        if let loadedTheme = await themeTask { self.orgBrandTheme = loadedTheme.theme }
        if let loadedRoutines = await routinesTask { self.routines = loadedRoutines }
        if let loadedRuns = await runsTask { self.routineRuns = loadedRuns }
        if let loadedVMs = await vmsTask {
            self.cloudVMs = Dictionary(uniqueKeysWithValues: loadedVMs.map { ($0.botId, $0) })
        }
        if let loadedProviders = await providersTask { self.oauthProviders = loadedProviders }
        if let loadedVoices = await voicesTask { self.voices = loadedVoices }
        if let envelope = await botSyncTask, envelope.exists,
           let ct = envelope.ciphertextB64, !ct.isEmpty,
           let acct = self.account,
           let decoded = BotSyncCrypto.openSnapshot(
               primaryOrgId: acct.orgId,
               fallbackOrgIds: acct.memberships.map(\.orgId),
               email: acct.email,
               ciphertextB64: ct
           ) {
            mergeSyncedPersonalBots(decoded)
        }
        await refreshRemoteComputerBots()
    }

    public func mergeSyncedPersonalBots(_ snapshot: DecodedBotSyncSnapshot) {
        var mergedBots = bots.filter { bot in
            bot.isRemoteComputerBot || !snapshot.deletedBotIds.contains(bot.id) || bot.id == "cw-general"
        }
        for incoming in snapshot.bots {
            if snapshot.deletedBotIds.contains(incoming.id), incoming.id != "cw-general" { continue }
            if let idx = mergedBots.firstIndex(where: { $0.id == incoming.id }) {
                mergedBots[idx] = incoming
            } else {
                mergedBots.append(incoming)
            }
        }
        if !mergedBots.contains(where: { $0.id == "cw-general" }) {
            mergedBots.insert(Self.defaultOrchestratorBot(), at: 0)
        }
        self.bots = mergedBots

        var mergedGroups = groups.filter { !snapshot.deletedGroupIds.contains($0.id) }
        for g in snapshot.groups {
            if snapshot.deletedGroupIds.contains(g.id) { continue }
            if let idx = mergedGroups.firstIndex(where: { $0.id == g.id }) {
                mergedGroups[idx] = g
            } else {
                mergedGroups.append(g)
            }
        }
        self.groups = mergedGroups
    }

    // MARK: - Connected Computers (Tailscale / Direct ACP Bridge)

    private func restoreConnectedComputers() {
        guard let raw = secrets.string(forKey: KeychainKey.connectedComputersJSON.rawValue),
              let data = raw.data(using: .utf8),
              let saved = try? JSONDecoder().decode([ConnectedComputer].self, from: data) else {
            return
        }
        self.connectedComputers = saved
    }

    private func persistConnectedComputers() {
        if let data = try? JSONEncoder().encode(connectedComputers),
           let str = String(data: data, encoding: .utf8) {
            try? secrets.set(str, forKey: KeychainKey.connectedComputersJSON.rawValue)
        }
    }

    public func addConnectedComputer(_ computer: ConnectedComputer) async {
        var updated = computer
        updated.isOnline = true
        if let idx = connectedComputers.firstIndex(where: { $0.id == updated.id || $0.hostPort == updated.hostPort }) {
            connectedComputers[idx] = updated
        } else {
            connectedComputers.append(updated)
        }
        persistConnectedComputers()
        await refreshRemoteComputerBots()
        showToast("Connected \(updated.name)")
    }

    public func removeConnectedComputer(id: String) {
        connectedComputers.removeAll { $0.id == id }
        bots.removeAll { $0.remoteComputerId == id }
        persistConnectedComputers()
        showToast("Disconnected computer")
    }

    public func testConnectedComputer(id: String) async {
        guard let idx = connectedComputers.firstIndex(where: { $0.id == id }) else { return }
        let comp = connectedComputers[idx]
        do {
            let status = try await RemoteComputerClient.testConnection(computer: comp)
            connectedComputers[idx].isOnline = true
            connectedComputers[idx].lastStatus = status
            persistConnectedComputers()
            await refreshRemoteComputerBots()
            showToast(status)
        } catch {
            connectedComputers[idx].isOnline = false
            connectedComputers[idx].lastStatus = error.localizedDescription
            persistConnectedComputers()
            showToast(error.localizedDescription)
        }
    }

    public func refreshRemoteComputerBots() async {
        guard !connectedComputers.isEmpty else { return }
        for idx in connectedComputers.indices {
            let comp = connectedComputers[idx]
            do {
                let remoteBots = try await RemoteComputerClient.listBots(computer: comp)
                connectedComputers[idx].isOnline = true
                bots.removeAll { $0.remoteComputerId == comp.id }
                bots.append(contentsOf: remoteBots)
            } catch {
                connectedComputers[idx].isOnline = false
            }
        }
        persistConnectedComputers()
    }

    // MARK: - Chat & SSE Streaming

    public func sendChatMessage(botId: String, text: String, attachments: [ChatImageAttachment]) async {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty || !attachments.isEmpty else { return }

        let sanitizedForDisplay = OnePasswordRef.redactSecrets(in: trimmed)
        let userMsg = ChatMessage(
            role: "user",
            content: sanitizedForDisplay,
            timestamp: Self.shortTimeNow(),
            attachments: attachments
        )
        messagesByBot[botId, default: []].append(userMsg)

        let bot = bots.first(where: { $0.id == botId })
        let modelId = bot?.modelId ?? "eigna-base"
        let assistantId = UUID().uuidString
        let placeholder = ChatMessage(
            id: assistantId,
            role: "assistant",
            content: "",
            timestamp: Self.shortTimeNow(),
            senderBotName: bot?.name ?? "Eigna Bot",
            modelBadge: modelId,
            isStreaming: true
        )
        messagesByBot[botId, default: []].append(placeholder)

        if activeFixtureScreen != nil {
            updateStreamingMessage(
                botId: botId,
                messageId: assistantId,
                delta: "Acknowledged. Ready to execute with **\(modelId)** inside your encrypted Eigna workspace.",
                reasoning: nil,
                finished: true
            )
            return
        }

        // Route directly over Tailscale/LAN to the user's paired computer for Computer Bots.
        if let bot, bot.isRemoteComputerBot,
           let compId = bot.remoteComputerId,
           let comp = connectedComputers.first(where: { $0.id == compId }) {
            do {
                let res = try await RemoteComputerClient.sendMessage(
                    computer: comp,
                    remoteBotId: bot.remoteBotId ?? bot.id,
                    text: trimmed
                )
                updateStreamingMessage(
                    botId: botId,
                    messageId: assistantId,
                    delta: res.reply.isEmpty ? "Completed on \(comp.name)." : res.reply,
                    reasoning: res.reasoningContent,
                    finished: true
                )
            } catch {
                updateStreamingMessage(
                    botId: botId,
                    messageId: assistantId,
                    delta: "Could not reach \(comp.name): \(error.localizedDescription)",
                    reasoning: nil,
                    finished: true
                )
            }
            return
        }

        let history = messagesByBot[botId, default: []].filter { $0.id != assistantId }
        do {
            let stream = api.streamChatCompletion(
                auth: authCredentials,
                modelId: modelId,
                systemPrompt: bot?.systemPrompt,
                history: history,
                reasoningEffort: bot?.reasoningEffort ?? .medium
            )
            for try await delta in stream {
                updateStreamingMessage(
                    botId: botId,
                    messageId: assistantId,
                    delta: delta.content,
                    reasoning: delta.reasoningContent,
                    finished: false
                )
            }
            updateStreamingMessage(botId: botId, messageId: assistantId, delta: "", reasoning: nil, finished: true)
        } catch {
            updateStreamingMessage(
                botId: botId,
                messageId: assistantId,
                delta: "Could not reach gateway: \(error.localizedDescription)",
                reasoning: nil,
                finished: true
            )
        }
    }

    private func updateStreamingMessage(
        botId: String,
        messageId: String,
        delta: String,
        reasoning: String?,
        finished: Bool
    ) {
        guard var list = messagesByBot[botId],
              let idx = list.firstIndex(where: { $0.id == messageId }) else { return }
        if !delta.isEmpty {
            list[idx].content += delta
        }
        if let reasoning, !reasoning.isEmpty {
            list[idx].reasoningContent = (list[idx].reasoningContent ?? "") + reasoning
        }
        list[idx].isStreaming = !finished
        if finished {
            let cleaned = AssistantTurnSanitizer.sanitize(
                rawContent: list[idx].content,
                existingReasoning: list[idx].reasoningContent
            )
            list[idx].content = cleaned.content
            list[idx].reasoningContent = cleaned.reasoningContent
        }
        messagesByBot[botId] = list
    }

    // MARK: - Bot Forge

    public func createBot(name: String, role: String, modelId: String, runtimeMode: BotRuntimeMode, voiceId: String) {
        let cleanName = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleanName.isEmpty else { return }
        let slug = cleanName.lowercased().replacingOccurrences(of: " ", with: "-")
            .filter { $0.isLetter || $0.isNumber || $0 == "-" }
        let bot = BotProfile(
            id: "bot-\(slug.isEmpty ? UUID().uuidString.prefix(8) : Substring(slug))-\(Int.random(in: 100...999))",
            name: cleanName,
            role: role.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "Specialist Bot" : role,
            modelId: modelId,
            systemPrompt: "Act as \(cleanName). \(role)",
            runtimeMode: runtimeMode,
            cloudVMState: runtimeMode == .cloud ? "awake" : "local",
            isOrchestrator: false,
            pinned: false,
            unreadCount: 0,
            voiceId: voiceId,
            reasoningEffort: .medium,
            skills: ["workspace-tools"],
            avatarSymbol: "cpu.fill"
        )
        bots.insert(bot, at: bots.first?.isOrchestrator == true ? 1 : 0)
        orchestratorSessionActive = false
        selectedBotId = bot.id
        selectedTab = .chats
        showBotForgeSheet = false
        showToast("Created \(bot.name)")
    }

    public func toggleBotPin(botId: String) {
        guard let idx = bots.firstIndex(where: { $0.id == botId && !$0.isSubBot }) else { return }
        bots[idx].pinned.toggle()
    }

    public func toggleSecondBrainTask(id: String) {
        secondBrain.toggleTask(id: id)
    }

    public func addSecondBrainTask(title: String) {
        secondBrain.addTask(title: title, source: "Manual")
    }

    public func renameBot(botId: String, newName: String) {
        let clean = newName.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty, let idx = bots.firstIndex(where: { $0.id == botId }) else { return }
        bots[idx].name = clean
        showToast("Renamed Bot to \(clean)")
    }

    @discardableResult
    public func deleteBot(botId: String) -> Bool {
        guard let target = bots.first(where: { $0.id == botId }) else { return false }
        if target.isOrchestrator || target.id == "cw-general" {
            showToast("Orchestrator Bot cannot be deleted")
            return false
        }
        let removedIds: Set<String> = Set(
            bots.filter { $0.id == botId || $0.parentBotId == botId }.map(\.id)
        )
        bots.removeAll { removedIds.contains($0.id) }
        for id in removedIds {
            messagesByBot.removeValue(forKey: id)
        }
        if let sel = selectedBotId, removedIds.contains(sel) {
            selectedBotId = topLevelBots.first?.id
        }
        showToast("Deleted \(target.name)")
        return true
    }

    // MARK: - Sub-Bots & Shared Parent VM Topology

    /// Returns only top-level Bots (`parentBotId == nil`) for main Chats/Bots lists.
    public var topLevelBots: [BotProfile] {
        bots.filter { !$0.isSubBot }
    }

    /// Returns all Sub-Bots owned by `parentBotId` (resolved to its root top-level Bot).
    public func subBots(for parentBotId: String) -> [BotProfile] {
        let rootId = vmOwnerBotId(for: parentBotId)
        return bots.filter { $0.parentBotId == rootId }
    }

    /// Resolves the single top-level VM owner Bot ID for `botId` (cycle-safe, max depth 8).
    public func vmOwnerBotId(for botId: String) -> String {
        var current = botId.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !current.isEmpty else { return "cw-general" }
        var visited: Set<String> = []
        for _ in 0..<8 {
            guard visited.insert(current).inserted else { break }
            guard let bot = bots.first(where: { $0.id == current }),
                  let parent = bot.parentBotId?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !parent.isEmpty,
                  parent != bot.id,
                  bots.contains(where: { $0.id == parent }) else {
                break
            }
            current = parent
        }
        return current
    }

    /// Enforces strict VM Ownership Canon:
    /// - Groups never own a VM (`0` VMs per Group).
    /// - Only top-level Bots own 1 VM.
    /// - Sub-Bots stay unpinned, non-orchestrator, and mirror their root parent Bot's VM state.
    public func normalizeVMTopology() {
        var parentLookup: [String: String?] = [:]
        for idx in bots.indices {
            if bots[idx].isOrchestrator || bots[idx].id == "cw-general" {
                bots[idx].parentBotId = nil
            } else if let p = bots[idx].parentBotId?.trimmingCharacters(in: .whitespacesAndNewlines) {
                bots[idx].parentBotId = (p.isEmpty || p == bots[idx].id) ? nil : p
            }
            parentLookup[bots[idx].id] = bots[idx].parentBotId
        }

        var parentStates: [String: (BotRuntimeMode, String)] = [:]
        for bot in bots where !bot.isSubBot {
            parentStates[bot.id] = (bot.runtimeMode, bot.cloudVMState)
        }

        for idx in bots.indices where bots[idx].isSubBot {
            let rootId = vmOwnerBotId(for: bots[idx].id)
            bots[idx].parentBotId = rootId
            bots[idx].pinned = false
            bots[idx].isOrchestrator = false
            if let state = parentStates[rootId] {
                bots[idx].runtimeMode = state.0
                bots[idx].cloudVMState = state.1
            }
        }
    }

    // MARK: - Cloud VM Operations

    private func isGroupBot(_ id: String) -> Bool {
        groups.contains { $0.id == id }
    }

    public func refreshVMScreen(botId: String) async {
        guard !isGroupBot(botId) else { return }
        let ownerId = vmOwnerBotId(for: botId)
        guard activeFixtureScreen == nil else { return }
        do {
            let snapshot = try await api.fetchCloudVMScreen(auth: authCredentials, botId: ownerId)
            vmScreens[ownerId] = snapshot
            cloudVMs[ownerId] = snapshot.vm
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func sendVMTap(botId: String, point: CloudVMPoint) async {
        guard !groups.contains(where: { $0.id == botId }) else { return }
        let ownerId = vmOwnerBotId(for: botId)
        // Auto-enable interactive takeover on the very first tap for zero-friction control.
        vmTakeoverActive[ownerId] = true
        guard activeFixtureScreen == nil else {
            showToast("Sent click at (\(point.x), \(point.y))")
            return
        }
        vmInputInFlight[ownerId] = true
        defer { vmInputInFlight[ownerId] = false }
        do {
            let snap = try await api.sendCloudVMInput(
                auth: authCredentials,
                botId: ownerId,
                input: CloudVMInputPayload(action: "click", x: point.x, y: point.y, button: 1)
            )
            vmScreens[ownerId] = snap
        } catch {
            showToast(error.localizedDescription)
        }
    }

    // MARK: - Native QR Channel Pairing (`/v1/cloud-vms/{bot_id}/channels/*`)

    public func defaultChannelPairingBotId() -> String {
        if let selected = selectedBotId {
            let ownerId = vmOwnerBotId(for: selected)
            if topLevelBots.first(where: { $0.id == ownerId })?.runtimeMode == .cloud {
                return ownerId
            }
        }
        return topLevelBots.first(where: { $0.runtimeMode == .cloud && !$0.isOrchestrator })?.id
            ?? topLevelBots.first(where: { $0.runtimeMode == .cloud })?.id
            ?? selectedBotId.map(vmOwnerBotId(for:))
            ?? "cw-general"
    }

    public func openChannelPairing(botId: String? = nil, channel: String = "whatsapp") {
        let target = botId ?? defaultChannelPairingBotId()
        let norm = channel.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        channelPairingSelectedChannel = (norm == "signal" || norm == "telegram") ? norm : "whatsapp"
        channelPairingError = nil
        channelPairingBotId = target
        Task { await refreshChannels(botId: target) }
    }

    public func refreshChannels(botId: String) async {
        guard activeFixtureScreen == nil else { return }
        channelPairingLoading = true
        defer { channelPairingLoading = false }
        do {
            let resp = try await api.fetchCloudVMChannels(auth: authCredentials, botId: botId)
            vmChannelsByBot[botId] = resp.channels
            channelPairingError = nil
        } catch {
            channelPairingError = error.localizedDescription
        }
    }

    public func startChannelPair(botId: String, channel: String, forceRefresh: Bool = true) async {
        let norm = channel.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if activeFixtureScreen != nil {
            let demoQR = norm == "signal"
                ? "sgnl://linkdevice?uuid=eigna-ios-demo-0190&pub_key=demoKey9f4a8b"
                : "2@EignaV0190iOSQRLinkToken9f4a8b2c7d1e6f3a0b5c8d2e,ios-demo,2"
            let cur = vmChannelsByBot[botId]?.first(where: { $0.channel == norm })
            let updated = ChannelState(
                channel: norm,
                status: "awaiting_scan",
                qr: demoQR,
                qrVersion: (cur?.qrVersion ?? 0) + 1,
                linkedIdentity: nil,
                dmPolicy: cur?.dmPolicy ?? "pairing",
                allowFrom: cur?.allowFrom ?? [],
                pairingRequests: cur?.pairingRequests ?? [],
                lastError: nil,
                updatedAt: "2026-12-09T02:32:00Z"
            )
            upsertChannelState(botId: botId, state: updated)
            showToast("Generated fresh QR code")
            return
        }
        channelPairingBusy = true
        channelPairingError = nil
        defer { channelPairingBusy = false }
        do {
            let updated = try await api.startCloudVMChannelPair(
                auth: authCredentials,
                botId: botId,
                channel: norm,
                forceRefresh: forceRefresh,
                deviceName: "Eigna Bots iOS"
            )
            upsertChannelState(botId: botId, state: updated)
        } catch {
            channelPairingError = error.localizedDescription
        }
    }

    public func sendChannelAction(botId: String, channel: String, request: ChannelActionRequest) async {
        let norm = channel.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if activeFixtureScreen != nil {
            if let cur = vmChannelsByBot[botId]?.first(where: { $0.channel == norm }) {
                var nextAllow = request.allowFrom ?? cur.allowFrom
                var nextReqs = cur.pairingRequests
                var nextStatus = cur.status
                var nextIdentity = cur.linkedIdentity
                var nextQR = cur.qr
                let nextPolicy = request.dmPolicy ?? cur.dmPolicy
                switch request.action {
                case "approve":
                    if let code = request.code, let req = nextReqs.first(where: { $0.code == code }) {
                        if !nextAllow.contains(req.senderId) { nextAllow.append(req.senderId) }
                        nextReqs.removeAll { $0.code == code }
                    }
                case "dismiss":
                    if let code = request.code { nextReqs.removeAll { $0.code == code } }
                case "logout":
                    nextStatus = "disconnected"
                    nextIdentity = nil
                    nextQR = nil
                default:
                    break
                }
                upsertChannelState(
                    botId: botId,
                    state: ChannelState(
                        channel: norm,
                        status: nextStatus,
                        qr: nextQR,
                        qrVersion: cur.qrVersion,
                        linkedIdentity: nextIdentity,
                        dmPolicy: nextPolicy,
                        allowFrom: nextAllow,
                        pairingRequests: nextReqs,
                        lastError: nil,
                        updatedAt: "2026-12-09T02:33:00Z"
                    )
                )
            }
            return
        }
        channelPairingBusy = true
        channelPairingError = nil
        defer { channelPairingBusy = false }
        do {
            let updated = try await api.sendCloudVMChannelAction(
                auth: authCredentials,
                botId: botId,
                channel: norm,
                request: request
            )
            upsertChannelState(botId: botId, state: updated)
        } catch {
            channelPairingError = error.localizedDescription
        }
    }

    private func upsertChannelState(botId: String, state: ChannelState) {
        var list = vmChannelsByBot[botId] ?? []
        if let idx = list.firstIndex(where: { $0.channel.lowercased() == state.channel.lowercased() }) {
            list[idx] = state
        } else {
            list.append(state)
        }
        vmChannelsByBot[botId] = list
    }

    public func sendVMKey(botId: String, key: String) async {
        guard !isGroupBot(botId) else { return }
        let ownerId = vmOwnerBotId(for: botId)
        guard activeFixtureScreen == nil else {
            showToast("Sent key \(key)")
            return
        }
        do {
            let snap = try await api.sendCloudVMInput(
                auth: authCredentials,
                botId: ownerId,
                input: CloudVMInputPayload(action: "key", key: key)
            )
            vmScreens[ownerId] = snap
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func sendVMTypeOrNavigate(botId: String, text: String) async {
        guard !isGroupBot(botId) else { return }
        let ownerId = vmOwnerBotId(for: botId)
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        let isURL = trimmed.hasPrefix("https://") || trimmed.hasPrefix("http://")
        guard activeFixtureScreen == nil else {
            showToast(isURL ? "Navigated VM to \(trimmed)" : "Typed text into VM")
            return
        }
        do {
            let payload = isURL
                ? CloudVMInputPayload(action: "navigate", url: trimmed)
                : CloudVMInputPayload(action: "type", text: trimmed)
            let snap = try await api.sendCloudVMInput(auth: authCredentials, botId: ownerId, input: payload)
            vmScreens[ownerId] = snap
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func openZedInVM(botId: String) async {
        guard !isGroupBot(botId) else { return }
        let ownerId = vmOwnerBotId(for: botId)
        guard activeFixtureScreen == nil else {
            showToast("Opened Zed inside Cloud microVM")
            return
        }
        do {
            _ = try await api.openZedInCloudVM(auth: authCredentials, botId: ownerId)
            showToast("Launched Zed on Cloud VM Screen")
            await refreshVMScreen(botId: ownerId)
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func toggleVMPower(botId: String) async {
        guard !isGroupBot(botId) else { return }
        let ownerId = vmOwnerBotId(for: botId)
        let isAwake = cloudVMs[ownerId]?.isAwake ?? false
        guard activeFixtureScreen == nil else {
            if let vm = cloudVMs[ownerId] {
                cloudVMs[ownerId] = CloudVMView(
                    vmId: vm.vmId,
                    botId: vm.botId,
                    region: vm.region,
                    runtime: vm.runtime,
                    powerState: isAwake ? "sleeping" : "awake",
                    idleAutoPauseSecs: vm.idleAutoPauseSecs,
                    lastActivityAt: vm.lastActivityAt
                )
            }
            return
        }
        do {
            let vm = isAwake
                ? try await api.pauseCloudVM(auth: authCredentials, botId: ownerId)
                : try await api.wakeCloudVM(auth: authCredentials, botId: ownerId)
            cloudVMs[ownerId] = vm
            if vm.isAwake { await refreshVMScreen(botId: ownerId) }
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func runVMTerminal(botId: String, command: String) async {
        guard !isGroupBot(botId) else { return }
        let ownerId = vmOwnerBotId(for: botId)
        let clean = command.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { return }
        guard activeFixtureScreen == nil else {
            vmTerminalLog[ownerId, default: ""] += "$ \(clean)\n/workspace/eigna-core (clean)\n"
            return
        }
        do {
            let res = try await api.runCloudVMTerminal(auth: authCredentials, botId: ownerId, command: clean)
            let chunk = "$ \(clean)\n\(res.stdout)\(res.stderr.isEmpty ? "" : "\n\(res.stderr)")\n"
            vmTerminalLog[ownerId, default: ""] += chunk
        } catch {
            vmTerminalLog[ownerId, default: ""] += "$ \(clean)\nError: \(error.localizedDescription)\n"
        }
    }

    public func refreshVMFiles(botId: String) async {
        guard !isGroupBot(botId) else { return }
        let ownerId = vmOwnerBotId(for: botId)
        guard activeFixtureScreen == nil else { return }
        if let res = try? await api.listCloudVMFiles(auth: authCredentials, botId: ownerId) {
            vmFiles[ownerId] = res.entries
        }
    }

    public func wipeVMFiles(botId: String) async {
        guard !isGroupBot(botId) else { return }
        let ownerId = vmOwnerBotId(for: botId)
        guard activeFixtureScreen == nil else {
            vmFiles[ownerId] = []
            showToast("Cleared Cloud VM workspace files")
            return
        }
        do {
            try await api.clearCloudVMFiles(auth: authCredentials, botId: ownerId)
            vmFiles[ownerId] = []
            showToast("Cleared Cloud VM workspace files")
        } catch {
            showToast(error.localizedDescription)
        }
    }

    // MARK: - 24/7 Cloud Routines (B19)

    public func createRoutine(bot: BotProfile, title: String, instruction: String, cron: String, run247: Bool) async {
        let routineId = "rt-\(Int(Date().timeIntervalSince1970))"
        let tz = TimeZone.current.identifier
        let payload = UpsertBotRoutinePayload(
            botId: bot.id,
            botName: bot.name,
            groupId: nil,
            title: title,
            instruction: instruction,
            cron: cron,
            intervalMinutes: nil,
            timezone: tz,
            enabled: true,
            runWhenOffline: run247,
            model: "eigna-base"
        )
        if activeFixtureScreen != nil {
            let created = BotRoutine(
                id: routineId,
                botId: bot.id,
                botName: bot.name,
                groupId: nil,
                title: title,
                instruction: instruction,
                cron: cron,
                intervalMinutes: nil,
                timezone: tz,
                enabled: true,
                runWhenOffline: run247,
                model: "eigna-base",
                targetVmId: nil,
                lastRunAt: nil,
                lastRunStatus: nil,
                lastOutputPreview: nil,
                nextRunAt: "Tomorrow 09:00",
                updatedAt: "Now"
            )
            routines.insert(created, at: 0)
            showToast("Saved 24/7 Cloud routine")
            return
        }
        do {
            let saved = try await api.upsertRoutine(auth: authCredentials, routineId: routineId, payload: payload)
            routines.insert(saved, at: 0)
            showToast("Routine scheduled")
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func toggleRoutine247(_ routine: BotRoutine) async {
        guard let idx = routines.firstIndex(where: { $0.id == routine.id }) else { return }
        let nextVal = !routines[idx].runWhenOffline
        routines[idx].runWhenOffline = nextVal
        guard activeFixtureScreen == nil else { return }
        let updated = routines[idx]
        let payload = UpsertBotRoutinePayload(
            botId: updated.botId,
            botName: updated.botName,
            groupId: updated.groupId,
            title: updated.title,
            instruction: updated.instruction,
            cron: updated.cron,
            intervalMinutes: updated.intervalMinutes,
            timezone: updated.timezone,
            enabled: updated.enabled,
            runWhenOffline: nextVal,
            model: updated.model
        )
        _ = try? await api.upsertRoutine(auth: authCredentials, routineId: updated.id, payload: payload)
    }

    public func runRoutineNow(_ routine: BotRoutine) async {
        if activeFixtureScreen != nil {
            let run = BotRoutineRun(
                runId: UUID().uuidString,
                routineId: routine.id,
                botId: routine.botId,
                botName: routine.botName,
                groupId: routine.groupId,
                title: routine.title,
                trigger: "manual",
                status: "succeeded",
                model: "eigna-base",
                output: "Completed brief with zero blockers.",
                outputPreview: "Completed brief with zero blockers.",
                errorCode: nil,
                durationMs: 1420,
                ranAt: "Just now"
            )
            routineRuns.insert(run, at: 0)
            showToast("Ran \(routine.title)")
            return
        }
        do {
            let run = try await api.runRoutineNow(auth: authCredentials, routineId: routine.id)
            routineRuns.insert(run, at: 0)
            showToast("Completed \(routine.title)")
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func deleteRoutine(_ routine: BotRoutine) async {
        routines.removeAll { $0.id == routine.id }
        guard activeFixtureScreen == nil else { return }
        _ = try? await api.deleteRoutine(auth: authCredentials, routineId: routine.id)
    }

    // MARK: - Plugins 1-Click OAuth, MCP & 1Password

    public func connectOAuthPlugin(slug: String, accountLabel: String? = nil) async {
        if activeFixtureScreen != nil {
            let label = accountLabel?.isEmpty == false ? accountLabel! : "Work"
            connectedAccounts.append(ConnectedPluginAccount(
                providerSlug: slug,
                label: label,
                email: "ops@eigna.ai",
                connectedAt: "Connected"
            ))
            showToast("Connected \(slug)")
            return
        }
        do {
            let start = try await api.startPluginOAuth(
                auth: authCredentials,
                provider: slug,
                accountLabel: accountLabel
            )
            guard let url = URL(string: start.authorizeUrl) else {
                throw EignaAPIError.invalidURL(start.authorizeUrl)
            }
            let callbackURL = try await WebAuthSessionCoordinator.shared.startAuthSession(
                url: url,
                callbackURLScheme: "eigna-bots"
            )
            await handleOpenURL(callbackURL)
        } catch {
            showToast(error.localizedDescription)
        }
    }

    public func handleOpenURL(_ url: URL) async {
        if let authCallback = EignaAPIClient.parseAuthCallbackURL(url) {
            switch authCallback {
            case .error(let message):
                pendingAuthHandoff = nil
                authError = message
            case .handoff(let returnedHandoffId):
                guard let pending = pendingAuthHandoff else {
                    if !isSignedIn {
                        authError = "Sign-in session expired. Please tap Continue again."
                    }
                    return
                }
                isAuthenticating = true
                defer { isAuthenticating = false }
                _ = await completeAuthHandoff(
                    handoffId: returnedHandoffId,
                    codeVerifier: pending.codeVerifier,
                    maxAttempts: 3
                )
            }
            return
        }
        if let parsed = EignaAPIClient.parsePluginOAuthCallbackURL(url) {
            switch parsed {
            case .error(let err, _):
                showToast("Plugin sign-in cancelled: \(err)")
            case .handoff(let code, let provider, _):
                do {
                    let exchanged = try await api.exchangePluginOAuthHandoff(
                        auth: authCredentials,
                        provider: provider,
                        handoffCode: code
                    )
                    connectedAccounts.append(ConnectedPluginAccount(
                        providerSlug: exchanged.provider,
                        label: exchanged.accountLabel,
                        email: exchanged.accountEmail,
                        connectedAt: "Just connected"
                    ))
                    showToast("Connected \(exchanged.provider) (\(exchanged.accountLabel))")
                } catch {
                    showToast(error.localizedDescription)
                }
            }
        }
    }

    public func addMCPPreset(_ preset: MCPPreset) async {
        if mcpServers.contains(where: { $0.endpointUrl == preset.endpointUrl }) {
            showToast("\(preset.name) already added")
            return
        }
        let server = CustomMCPServer(
            name: preset.name,
            endpointUrl: preset.endpointUrl,
            enabled: true,
            tools: [],
            status: "Discovering..."
        )
        mcpServers.append(server)
        await discoverMCPServer(id: server.id)
    }

    public func addCustomMCPServer(name: String, endpointUrl: String) async {
        let cleanName = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let cleanURL = endpointUrl.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleanName.isEmpty, cleanURL.hasPrefix("http") else {
            showToast("Enter a name and http(s) MCP endpoint URL.")
            return
        }
        let server = CustomMCPServer(name: cleanName, endpointUrl: cleanURL, status: "Discovering...")
        mcpServers.append(server)
        await discoverMCPServer(id: server.id)
    }

    public func discoverMCPServer(id: String) async {
        guard let idx = mcpServers.firstIndex(where: { $0.id == id }) else { return }
        if activeFixtureScreen != nil {
            mcpServers[idx].status = "MCP 2025-03-26 · Connected"
            return
        }
        do {
            let tools = try await api.discoverMCPTools(endpointUrl: mcpServers[idx].endpointUrl)
            mcpServers[idx].tools = tools
            mcpServers[idx].status = "\(tools.count) tools ready"
        } catch {
            mcpServers[idx].status = "Offline"
            showToast(error.localizedDescription)
        }
    }

    public func addOnePasswordRef(_ raw: String) -> String? {
        do {
            let parsed = try OnePasswordRef.parse(raw)
            if !onePasswordRefs.contains(parsed) {
                onePasswordRefs.append(parsed)
            }
            showToast("Added 1Password reference")
            return nil
        } catch {
            return error.localizedDescription
        }
    }

    // MARK: - Approvals ("Needs You")

    public func decideApproval(id: String, decision: ApprovalDecision) {
        guard let idx = approvals.firstIndex(where: { $0.id == id }) else { return }
        approvals[idx].decision = decision
        showToast(decision == .approved ? "Approved action" : "Denied action")
    }

    // MARK: - Billing Portal (B18)

    public func openBillingPortal() async {
        if activeFixtureScreen != nil {
            showToast("Stripe Customer Portal opens in Safari")
            return
        }
        do {
            let res = try await api.createBillingPortalSession(auth: authCredentials)
            guard let url = URL(string: res.portalUrl) else {
                throw EignaAPIError.invalidURL(res.portalUrl)
            }
            safariURL = url
        } catch {
            if let fallback = URL(string: "https://app.eigna.ai/billing/cloud") {
                safariURL = fallback
            } else {
                showToast(error.localizedDescription)
            }
        }
    }

    // MARK: - Theme & Vault

    public func setThemePreference(_ pref: ThemePreference) {
        themePreference = pref
        UserDefaults.standard.set(pref.rawValue, forKey: "eigna.theme.preference")
    }

    public func applyBrandPreset(_ preset: BrandPreset) async {
        let previous = orgBrandTheme
        orgBrandTheme = preset.palette
        guard activeFixtureScreen == nil, authCredentials.hasCredentials else { return }
        _ = try? await api.updateOrgTheme(auth: authCredentials, theme: preset.palette, expected: previous)
    }

    private func restoreVaultEntries() {
        guard let raw = secrets.string(forKey: KeychainKey.vaultSecretsJSON.rawValue),
              let data = raw.data(using: .utf8),
              let dict = try? JSONDecoder().decode([String: String].self, from: data) else {
            return
        }
        vaultSecrets = dict.keys.sorted().map { key in
            let val = dict[key] ?? ""
            let isOp = OnePasswordRef.isValid(val)
            return VaultSecretEntry(
                key: key,
                maskedPreview: isOp ? val : String(repeating: "•", count: min(12, max(6, val.count))),
                isOnePasswordRef: isOp
            )
        }
    }

    public func saveVaultSecret(key: String, value: String) {
        let normalizedKey = key.trimmingCharacters(in: .whitespacesAndNewlines)
            .replacingOccurrences(of: "-", with: "_")
            .replacingOccurrences(of: " ", with: "_")
            .uppercased()
        let cleanVal = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !normalizedKey.isEmpty, !cleanVal.isEmpty else { return }

        var dict: [String: String] = [:]
        if let raw = secrets.string(forKey: KeychainKey.vaultSecretsJSON.rawValue),
           let data = raw.data(using: .utf8),
           let existing = try? JSONDecoder().decode([String: String].self, from: data) {
            dict = existing
        }
        dict[normalizedKey] = cleanVal
        if let encoded = try? JSONEncoder().encode(dict),
           let str = String(data: encoded, encoding: .utf8) {
            try? secrets.set(str, forKey: KeychainKey.vaultSecretsJSON.rawValue)
        }
        restoreVaultEntries()
        showToast("Sealed \(normalizedKey) in Keychain Vault")
    }

    public func deleteVaultSecret(key: String) {
        var dict: [String: String] = [:]
        if let raw = secrets.string(forKey: KeychainKey.vaultSecretsJSON.rawValue),
           let data = raw.data(using: .utf8),
           let existing = try? JSONDecoder().decode([String: String].self, from: data) {
            dict = existing
        }
        dict.removeValue(forKey: key)
        if let encoded = try? JSONEncoder().encode(dict),
           let str = String(data: encoded, encoding: .utf8) {
            try? secrets.set(str, forKey: KeychainKey.vaultSecretsJSON.rawValue)
        }
        restoreVaultEntries()
    }

    // MARK: - Toast Helper

    public func showToast(_ message: String) {
        toastMessage = message
        Task {
            try? await Task.sleep(for: .seconds(3))
            if toastMessage == message {
                toastMessage = nil
            }
        }
    }

    private static func shortTimeNow() -> String {
        let fmt = DateFormatter()
        fmt.dateFormat = "HH:mm"
        return fmt.string(from: Date())
    }

    // MARK: - Simulator Visual QA Fixture Loader (Explicit Launch Arg Only)

    private func applyFixtureState(screen: FixtureLaunchScreen, themeOverride: String?) {
        self.activeFixtureScreen = screen
        self.onboardingCompleted = true
        self.showOnboardingSheet = false
        if themeOverride == "light" {
            self.themePreference = .light
        } else if themeOverride == "dark" {
            self.themePreference = .dark
        } else if screen == .settings {
            self.themePreference = .light
        } else {
            self.themePreference = .dark
        }

        if screen == .login {
            self.account = nil
            return
        }

        self.account = EignaAccount(
            userId: "usr_fixture_01",
            email: "alex@acme.example",
            name: "Alex Rivera",
            role: "owner",
            orgId: "org_eigna_labs",
            orgSlug: "eigna-labs",
            orgName: "Eigna Labs",
            approved: true,
            memberships: [
                EignaMembership(orgId: "org_eigna_labs", orgSlug: "eigna-labs", orgDisplayName: "Eigna Labs", orgSector: "AI Systems", role: "owner"),
                EignaMembership(orgId: "org_helvetia_lab", orgSlug: "helvetia-lab", orgDisplayName: "Helvetia Lab", orgSector: "Finance", role: "admin"),
            ]
        )

        self.billingStatus = CloudBillingStatus(
            orgId: "org_eigna_labs",
            plan: "pro",
            displayName: "Pro Cloud",
            isUnlimited: false,
            isTrial: true,
            grantSource: "trial",
            trialEndsAt: "2026-12-23T00:00:00Z",
            trialDaysRemaining: 14,
            hasStripeBilling: true,
            limits: CloudPlanLimits(maxCloudVms: 4, monthlyVmHoursCap: 240, sustainedConcurrency: 6, burstConcurrency: 12, rpmCap: 180, monthlyTrainingGpuHoursCap: 12, priceEurCents: 4900, exclVat: true, allowIncludedDedicated48gb: false)
        )

        self.models = [
            EignaModelItem(id: "eigna-base", name: "Eigna Base", kind: "base", status: .ready, version: "v3", tier: .base, protocolUri: "eigna://base/eigna-base"),
            EignaModelItem(id: "eigna-coding-v4", name: "Eigna Coding Specialist", kind: "coding", status: .ready, version: "v4.2", tier: .company, protocolUri: "eigna://org/eigna-labs/model/eigna-coding-v4"),
            EignaModelItem(id: "eigna-finance-v2", name: "Eigna Finance & Ops", kind: "finance", status: .ready, version: "v2.1", tier: .company, protocolUri: "eigna://org/eigna-labs/model/eigna-finance-v2"),
            EignaModelItem(id: "eigna-legal-eu", name: "EU Legal Counsel", kind: "legal", status: .warming, version: "v1.8", tier: .company, protocolUri: "eigna://org/eigna-labs/model/eigna-legal-eu"),
        ]

        let opsBot = BotProfile(
            id: "bot-ops-lead",
            name: "Operations Bot",
            role: "Inbox triage, Cloud VM workflows, and 24/7 reporting",
            modelId: "eigna-coding-v4",
            systemPrompt: "Automate operations safely and gate external messages.",
            runtimeMode: .cloud,
            cloudVMState: "awake",
            isOrchestrator: false,
            pinned: true,
            unreadCount: 2,
            voiceId: "eigna-aria",
            reasoningEffort: .high,
            skills: ["gmail-triage", "cloud-vm-zed", "calendar-brief"],
            avatarSymbol: "bolt.shield.fill"
        )
        let marketsBot = BotProfile(
            id: "bot-markets",
            name: "Finance Analyst Bot",
            role: "Treasury digests, Stripe MRR, and risk briefings",
            modelId: "eigna-finance-v2",
            systemPrompt: "Track treasury metrics and require human approval for capital actions.",
            runtimeMode: .cloud,
            cloudVMState: "awake",
            isOrchestrator: false,
            pinned: true,
            unreadCount: 0,
            voiceId: "eigna-atlas",
            reasoningEffort: .medium,
            skills: ["stripe-mrr", "edel-markets"],
            avatarSymbol: "chart.bar.doc.horizontal.fill"
        )
        self.bots = [Self.defaultOrchestratorBot(), opsBot, marketsBot]
        self.groups = [
            BotGroup(id: "grp-exec", name: "Executive Morning Brief", memberBotIds: ["bot-ops-lead", "bot-markets"], pinned: true, unreadCount: 1),
        ]

        self.messagesByBot["bot-ops-lead"] = [
            ChatMessage(
                role: "user",
                content: "Check our 24/7 routines and summarize today's release readiness for iOS v0.18.0.",
                timestamp: "09:14"
            ),
            ChatMessage(
                role: "assistant",
                content: """
All **3 Cloud routines** completed overnight with zero errors. Here is the current release summary:

| Surface | Status | Target |
| --- | --- | --- |
| Native iOS SwiftUI | Ready | v0.18.0 (Build 22) |
| Multi-Account OAuth | Ready | 9 providers |
| 24/7 Cloud Scheduler | Active | 15m floor |

```swift
let pt = CloudVMPointerMath
  .scaleCloudVMPointerContain(
    localX: 195, localY: 160,
    renderedWidth: 390,
    renderedHeight: 320,
    vmWidth: 1280, vmHeight: 800
  )
```

I also prepared a WhatsApp launch update for the partner channel and placed it in **Needs You** for your approval.
""",
                timestamp: "09:14",
                senderBotName: "Operations Bot",
                modelBadge: "eigna-coding-v4"
            ),
        ]

        let fixtureVM = CloudVMView(
            vmId: "vm-ops-eu-01",
            botId: "bot-ops-lead",
            region: "eu-central",
            runtime: "isolated_microvm",
            powerState: "awake",
            idleAutoPauseSecs: 900,
            lastActivityAt: "2026-12-09T09:14:00Z"
        )
        self.cloudVMs["bot-ops-lead"] = fixtureVM
        self.vmTakeoverActive["bot-ops-lead"] = true
        self.vmScreens["bot-ops-lead"] = CloudVMScreenSnapshot(
            imageB64: Self.renderFixtureVMFramebufferBase64(),
            width: 1280,
            height: 800,
            url: "zed:///workspace/eigna-bots/mobile-ios",
            title: "Zed · EignaBots.xcodeproj",
            hasBrowser: true,
            hasTerminal: true,
            cwd: "/workspace/eigna-bots",
            vm: fixtureVM
        )
        self.vmFiles["bot-ops-lead"] = [
            CloudVMFileEntry(name: "mobile-ios", isDir: true, size: 4096),
            CloudVMFileEntry(name: "README.md", isDir: false, size: 6240),
            CloudVMFileEntry(name: "release-notes-0.18.0.md", isDir: false, size: 3180),
        ]
        self.vmTerminalLog["bot-ops-lead"] = "$ eigna-vm-ctl status\nmicroVM awake · Zed editor active · /workspace/eigna-bots\n"

        self.routines = [
            BotRoutine(
                id: "rt-morning-brief",
                botId: "bot-ops-lead",
                botName: "Operations Bot",
                groupId: nil,
                title: "Weekday Gmail & Calendar Brief",
                instruction: "Review work and founder Gmail inboxes plus Google Calendar and post a concise morning summary.",
                cron: "30 8 * * 1-5",
                intervalMinutes: nil,
                timezone: "Europe/Madrid",
                enabled: true,
                runWhenOffline: true,
                model: "eigna-base",
                targetVmId: "vm-ops-eu-01",
                lastRunAt: "Today 08:30",
                lastRunStatus: "succeeded",
                lastOutputPreview: "3 priority threads drafted, 2 calendar conflicts flagged.",
                nextRunAt: "Tomorrow 08:30",
                updatedAt: "2026-12-09T08:30:12Z"
            ),
            BotRoutine(
                id: "rt-stripe-pulse",
                botId: "bot-markets",
                botName: "Finance Analyst Bot",
                groupId: nil,
                title: "Hourly Stripe & Trial Conversion Check",
                instruction: "Track new zero-card trials and Stripe subscription conversions.",
                cron: "0 * * * *",
                intervalMinutes: nil,
                timezone: "Europe/Madrid",
                enabled: true,
                runWhenOffline: true,
                model: "eigna-base",
                targetVmId: nil,
                lastRunAt: "Today 09:00",
                lastRunStatus: "succeeded",
                lastOutputPreview: "4 new Pro Cloud trials active, 0 failed renewals.",
                nextRunAt: "Today 10:00",
                updatedAt: "2026-12-09T09:00:05Z"
            ),
        ]

        self.connectedAccounts = [
            ConnectedPluginAccount(providerSlug: "google-workspace", label: "Work", email: "alex@acme.example", connectedAt: "Connected"),
            ConnectedPluginAccount(providerSlug: "gmail", label: "Work", email: "alex@acme.example", connectedAt: "Connected"),
            ConnectedPluginAccount(providerSlug: "gmail", label: "Founder", email: "founder@eigna.ai", connectedAt: "Connected"),
            ConnectedPluginAccount(providerSlug: "github", label: "EignaLabs", email: "alexrivera", connectedAt: "Connected"),
            ConnectedPluginAccount(providerSlug: "stripe", label: "Eigna Billing", email: "billing@eigna.ai", connectedAt: "Connected"),
            ConnectedPluginAccount(providerSlug: "edel-markets", label: "MainNet", email: "mcp.edel-api.xyz", connectedAt: "Connected"),
        ]

        self.mcpServers = [
            CustomMCPServer(
                name: "Eigna HQ MCP",
                endpointUrl: "https://api.eigna.ai/v1/mcp",
                enabled: true,
                tools: [
                    MCPToolDescriptor(name: "hq_list_models", description: "List released org models"),
                    MCPToolDescriptor(name: "hq_trial_status", description: "Read trial status"),
                ],
                status: "2 tools ready"
            ),
            CustomMCPServer(
                name: "Edel Markets",
                endpointUrl: "https://mcp.edel-api.xyz/mcp",
                enabled: true,
                tools: [
                    MCPToolDescriptor(name: "markets_forecast", description: "Run regime forecast"),
                    MCPToolDescriptor(name: "markets_propose_trade", description: "Propose order (human gated)", destructiveHint: true),
                ],
                status: "2 tools ready"
            ),
        ]

        if let op1 = try? OnePasswordRef.parse("op://Engineering/Stripe-Live/credential"),
           let op2 = try? OnePasswordRef.parse("op://Messaging/WhatsApp-Business/access-token") {
            self.onePasswordRefs = [op1, op2]
        }

        self.vaultSecrets = [
            VaultSecretEntry(key: "STRIPE_RESTRICTED_KEY", maskedPreview: "op://Engineering/Stripe-Live/credential", isOnePasswordRef: true),
            VaultSecretEntry(key: "WHATSAPP_CLOUD_TOKEN", maskedPreview: "••••••••••••", isOnePasswordRef: false),
        ]

        self.approvals = [
            ApprovalItem(
                id: "apr-wa-1",
                botId: "bot-ops-lead",
                botName: "Operations Bot",
                channel: "WhatsApp Business",
                title: "Send launch update to Partner Group",
                recipientOrTarget: "+41 79 ••• 4812 · Design Partners",
                payloadPreview: "Eigna Bots v0.18.0 native iOS build is ready for TestFlight with 24/7 Cloud Routines and multi-account Google Workspace.",
                riskNote: "External WhatsApp message requires human approval before delivery.",
                createdAt: "2m ago"
            ),
            ApprovalItem(
                id: "apr-cal-2",
                botId: "bot-ops-lead",
                botName: "Operations Bot",
                channel: "Google Calendar",
                title: "Schedule Design Review with 4 guests",
                recipientOrTarget: "Tomorrow · 10:30 CET · 30m",
                payloadPreview: "Agenda: Native iOS UX sign-off, 1-click plugin OAuth telemetry, and Trial portal conversion review.",
                riskNote: "Calendar invite notifies external attendees.",
                createdAt: "11m ago"
            ),
        ]

        self.vmChannelsByBot["bot-ops-lead"] = [
            ChannelState(
                channel: "whatsapp",
                status: "awaiting_scan",
                qr: "2@EignaV0190NativeQRPairingPayload9f4a8b2c7d1e6f3a0b5c8d2e,ios-fixture,2",
                qrVersion: 2,
                linkedIdentity: nil,
                dmPolicy: "pairing",
                allowFrom: ["+34 600 112 233", "+41 78 555 0190"],
                pairingRequests: [
                    ChannelPairingRequest(
                        code: "K7M4P2",
                        senderId: "+34 612 001 442",
                        senderLabel: "Elena Navarro",
                        requestedAt: "2026-12-09T02:30:00Z"
                    ),
                    ChannelPairingRequest(
                        code: "R9T2W8",
                        senderId: "+41 79 310 8821",
                        senderLabel: "Marco Silva",
                        requestedAt: "2026-12-09T02:31:15Z"
                    ),
                ],
                lastError: nil,
                updatedAt: "2026-12-09T02:31:30Z"
            ),
            ChannelState(
                channel: "signal",
                status: "connected",
                qr: nil,
                qrVersion: 1,
                linkedIdentity: "+41 79 555 0142",
                dmPolicy: "pairing",
                allowFrom: ["+41 79 555 0142"],
                pairingRequests: [],
                lastError: nil,
                updatedAt: "2026-12-09T02:28:00Z"
            ),
            ChannelState(
                channel: "telegram",
                status: "connected",
                qr: nil,
                qrVersion: 0,
                linkedIdentity: "@eigna_ops_bot",
                dmPolicy: "allowlist",
                allowFrom: ["@alex_ops"],
                pairingRequests: [],
                lastError: nil,
                updatedAt: "2026-12-09T02:25:00Z"
            ),
        ]

        switch screen {
        case .login:
            break
        case .chat:
            self.selectedTab = .chats
            self.selectedBotId = "bot-ops-lead"
        case .vmFullscreen:
            self.selectedTab = .chats
            self.selectedBotId = "bot-ops-lead"
            self.vmTakeoverActive["bot-ops-lead"] = true
            self.showVMFullscreenForBotId = "bot-ops-lead"
        case .plugins:
            self.selectedTab = .plugins
        case .channelPairing:
            self.selectedTab = .plugins
            self.channelPairingSelectedChannel = "whatsapp"
            self.channelPairingBotId = "bot-ops-lead"
        case .settings:
            self.selectedTab = .settings
        case .whatsNew:
            self.selectedTab = .chats
            self.showWhatsNewModal = true
        }
    }

    /// Generates a crisp 1280x800 Cloud microVM framebuffer preview strictly for fixture QA screenshots.
    private static func renderFixtureVMFramebufferBase64() -> String {
        let size = CGSize(width: 1280, height: 800)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1.0
        let renderer = UIGraphicsImageRenderer(size: size, format: format)
        let image = renderer.image { ctx in
            let cg = ctx.cgContext
            // Desktop background
            UIColor(red: 0.05, green: 0.06, blue: 0.08, alpha: 1).setFill()
            cg.fill(CGRect(origin: .zero, size: size))

            // Top microVM bar
            UIColor(red: 0.09, green: 0.10, blue: 0.13, alpha: 1).setFill()
            cg.fill(CGRect(x: 0, y: 0, width: 1280, height: 42))

            let barAttrs: [NSAttributedString.Key: Any] = [
                .font: UIFont.monospacedSystemFont(ofSize: 15, weight: .semibold),
                .foregroundColor: UIColor(white: 0.90, alpha: 1),
            ]
            NSString(string: "Eigna Cloud microVM  ·  Zed Editor  ·  /workspace/eigna-bots").draw(at: CGPoint(x: 24, y: 11), withAttributes: barAttrs)

            // Zed window frame
            let winRect = CGRect(x: 32, y: 66, width: 1216, height: 696)
            UIColor(red: 0.08, green: 0.09, blue: 0.11, alpha: 1).setFill()
            UIBezierPath(roundedRect: winRect, cornerRadius: 14).fill()
            UIColor(red: 0.17, green: 0.19, blue: 0.24, alpha: 1).setStroke()
            let border = UIBezierPath(roundedRect: winRect, cornerRadius: 14)
            border.lineWidth = 2
            border.stroke()

            // Sidebar tree
            UIColor(red: 0.065, green: 0.075, blue: 0.095, alpha: 1).setFill()
            cg.fill(CGRect(x: 34, y: 112, width: 250, height: 648))

            // Window title bar
            UIColor(red: 0.11, green: 0.125, blue: 0.155, alpha: 1).setFill()
            cg.fill(CGRect(x: 34, y: 68, width: 1212, height: 44))
            NSString(string: "Zed  —  CloudVMPointerMath.swift  ·  EignaBots").draw(at: CGPoint(x: 56, y: 80), withAttributes: barAttrs)

            let treeAttrs: [NSAttributedString.Key: Any] = [
                .font: UIFont.monospacedSystemFont(ofSize: 14, weight: .regular),
                .foregroundColor: UIColor(white: 0.72, alpha: 1),
            ]
            let files = [
                "v mobile-ios/",
                "  project.yml",
                "  v Sources/",
                "    v Core/",
                "      EignaAPIClient.swift",
                "    > CloudVMPointerMath.swift",
                "      WhatsNewStore.swift",
                "      OnePasswordRef.swift",
                "    v Views/",
                "      ChatDetailView.swift",
                "      PluginsView.swift",
                "      SettingsView.swift",
            ]
            for (idx, line) in files.enumerated() {
                let attrs: [NSAttributedString.Key: Any] = line.contains(">")
                    ? [.font: UIFont.monospacedSystemFont(ofSize: 14, weight: .bold), .foregroundColor: UIColor(red: 0.43, green: 0.90, blue: 0.72, alpha: 1)]
                    : treeAttrs
                NSString(string: line).draw(at: CGPoint(x: 48, y: 130 + idx * 28), withAttributes: attrs)
            }

            // Code pane
            let codeAttrs: [NSAttributedString.Key: Any] = [
                .font: UIFont.monospacedSystemFont(ofSize: 16, weight: .regular),
                .foregroundColor: UIColor(white: 0.92, alpha: 1),
            ]
            let codeLines = [
                "public static func scaleCloudVMPointerContain(",
                "    localX: Double, localY: Double,",
                "    renderedWidth: Double, renderedHeight: Double,",
                "    vmWidth: Double, vmHeight: Double",
                ") -> CloudVMPoint? {",
                "    guard let rect = containFitRect(",
                "        renderedWidth: renderedWidth,",
                "        renderedHeight: renderedHeight,",
                "        vmWidth: vmWidth, vmHeight: vmHeight",
                "    ) else { return nil }",
                "",
                "    let nx = (localX - rect.offsetX) / rect.drawWidth",
                "    let ny = (localY - rect.offsetY) / rect.drawHeight",
                "    return CloudVMPoint(",
                "        x: Int((nx * (vmWidth - 1)).rounded()),",
                "        y: Int((ny * (vmHeight - 1)).rounded())",
                "    )",
                "}",
            ]
            for (idx, line) in codeLines.enumerated() {
                NSString(string: String(format: "%2d  %@", idx + 42, line)).draw(
                    at: CGPoint(x: 310, y: 132 + idx * 24),
                    withAttributes: codeAttrs
                )
            }

            // Bottom integrated terminal panel
            UIColor(red: 0.055, green: 0.065, blue: 0.08, alpha: 1).setFill()
            cg.fill(CGRect(x: 286, y: 586, width: 960, height: 174))
            UIColor(red: 0.16, green: 0.18, blue: 0.22, alpha: 1).setFill()
            cg.fill(CGRect(x: 286, y: 586, width: 960, height: 2))

            let termGreen: [NSAttributedString.Key: Any] = [
                .font: UIFont.monospacedSystemFont(ofSize: 15, weight: .semibold),
                .foregroundColor: UIColor(red: 0.43, green: 0.90, blue: 0.72, alpha: 1),
            ]
            NSString(string: "TERMINAL  ·  /workspace/eigna-bots").draw(at: CGPoint(x: 310, y: 602), withAttributes: barAttrs)
            NSString(string: "$ xcodebuild test -scheme EignaBots -destination 'iPhone 17 Pro'").draw(at: CGPoint(x: 310, y: 636), withAttributes: codeAttrs)
            NSString(string: "✓ Test Suite 'EignaBotsTests' passed — 0 failures · 100% offline mocks").draw(at: CGPoint(x: 310, y: 668), withAttributes: termGreen)
            NSString(string: "✓ Cloud microVM awake · Letterbox-aware pointer scaling active").draw(at: CGPoint(x: 310, y: 698), withAttributes: termGreen)
        }
        return image.pngData()?.base64EncodedString() ?? ""
    }
}
