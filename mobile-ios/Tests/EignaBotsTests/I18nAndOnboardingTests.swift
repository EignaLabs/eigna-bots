import XCTest
@testable import EignaBots

final class I18nAndOnboardingTests: XCTestCase {
    func testAllLanguageJSONPacksHaveExactKeyParityAndNonEmptyValues() {
        let store = I18nStore.shared
        let enKeys = store.keys(for: .en)
        let esKeys = store.keys(for: .es)
        let deKeys = store.keys(for: .de)

        XCTAssertFalse(enKeys.isEmpty, "en.json must be bundled and non-empty")
        XCTAssertEqual(enKeys, esKeys, "es.json keys must match en.json 100%")
        XCTAssertEqual(enKeys, deKeys, "de.json keys must match en.json 100%")

        for lang in AppLanguage.allCases {
            for (key, value) in store.allValues(for: lang) {
                XCTAssertFalse(
                    value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
                    "\(lang.code).json has empty string for key '\(key)'"
                )
            }
        }
    }

    func testAllLanguageJSONPacksHaveZeroForbiddenTerms() {
        let forbiddenSubstrings = [
            "beta",
            "coworker",
            "connector",
            "integration",
            "integración",
            "integracion",
            "--",
            "qwen",
            "mistral",
            "deepseek",
            "gemma",
            "minimax",
            "runpod",
            "vast.ai",
            "coreweave",
            "lambda labs",
            "h100",
            "a100",
        ]
        let forbiddenWords: Set<String> = ["llama", "ergo", "kimi"]
        let store = I18nStore.shared

        for lang in AppLanguage.allCases {
            for (key, value) in store.allValues(for: lang) {
                let lc = value.lowercased()
                for forbidden in forbiddenSubstrings {
                    XCTAssertFalse(
                        lc.contains(forbidden),
                        "forbidden term '\(forbidden)' in \(lang.code).json[\(key)]: \(value)"
                    )
                }
                let words = lc.components(separatedBy: CharacterSet.alphanumerics.inverted)
                for word in words {
                    XCTAssertFalse(
                        forbiddenWords.contains(word),
                        "forbidden word '\(word)' in \(lang.code).json[\(key)]: \(value)"
                    )
                }
            }
        }
    }

    func testI18nLookupFallbackAndInterpolation() {
        let store = I18nStore.shared
        XCTAssertEqual(store.t("nav.models", lang: .en), "Models")
        XCTAssertEqual(store.t("nav.models", lang: .es), "Modelos")
        XCTAssertEqual(store.t("nav.models", lang: .de), "Modelle")

        XCTAssertEqual(store.t("onboarding.step1.title", lang: .en), "Choose your language")
        XCTAssertEqual(store.t("onboarding.step1.title", lang: .es), "Elige tu idioma")
        XCTAssertEqual(store.t("onboarding.step1.title", lang: .de), "Wähle deine Sprache")

        XCTAssertEqual(
            store.t("onboarding.stepProgress", lang: .es, args: ["step": "2", "total": "5"]),
            "Paso 2 de 5"
        )
        XCTAssertEqual(
            store.t("onboarding.stepProgress", lang: .de, args: ["step": "5", "total": "5"]),
            "Schritt 5 von 5"
        )

        // Missing key falls back cleanly
        XCTAssertEqual(store.t("missing.key", lang: .de), "missing.key")
        XCTAssertEqual(AppLanguage.fromCode("es-MX"), .es)
        XCTAssertEqual(AppLanguage.fromCode("de_AT"), .de)
        XCTAssertEqual(AppLanguage.fromCode("ja"), .en)
    }

    func testThreeStepMobileOnboardingStateTransitionsAndRuntimeChoice() {
        var flow = OnboardingState()
        XCTAssertEqual(OnboardingState.totalSteps, 3)
        XCTAssertEqual(flow.step, 0)
        XCTAssertEqual(flow.selectedRuntime, .cloud)

        flow.nextStep()
        XCTAssertEqual(flow.step, 1)
        flow.selectRuntime(.computer)
        XCTAssertEqual(flow.selectedRuntime, .computer)

        flow.nextStep()
        XCTAssertEqual(flow.step, 2)
        // Clamped at final step
        flow.nextStep()
        XCTAssertEqual(flow.step, 2)

        flow.prevStep()
        XCTAssertEqual(flow.step, 1)
    }

    @MainActor
    func testAppStoreOnboardingReplayAndNonCollidingSpotlightGate() {
        let suite = UserDefaults.standard
        let origLang = suite.string(forKey: I18nStore.languageStorageKey)
        let origOnb = suite.object(forKey: I18nStore.onboardingCompletedStorageKey)
        let origSeen = suite.string(forKey: WhatsNewStore.lastSeenStorageKey)
        defer {
            if let origLang { suite.set(origLang, forKey: I18nStore.languageStorageKey) } else { suite.removeObject(forKey: I18nStore.languageStorageKey) }
            if let origOnb { suite.set(origOnb, forKey: I18nStore.onboardingCompletedStorageKey) } else { suite.removeObject(forKey: I18nStore.onboardingCompletedStorageKey) }
            if let origSeen { suite.set(origSeen, forKey: WhatsNewStore.lastSeenStorageKey) } else { suite.removeObject(forKey: WhatsNewStore.lastSeenStorageKey) }
        }

        suite.removeObject(forKey: I18nStore.languageStorageKey)
        suite.set(false, forKey: I18nStore.onboardingCompletedStorageKey)
        suite.removeObject(forKey: WhatsNewStore.lastSeenStorageKey)

        let store = AppStore(secrets: InMemorySecretStore(), launchArguments: [])
        XCTAssertEqual(store.language, .en)
        XCTAssertFalse(store.onboardingCompleted)

        // Signed-in fresh user -> Onboarding opens first, What's New does not collide
        store.account = EignaAccount(
            userId: "u1",
            email: "test@eigna.ai",
            name: "Test",
            role: "owner",
            orgId: "o1",
            orgSlug: "eigna",
            orgName: "Eigna",
            approved: true,
            memberships: []
        )
        store.checkWhatsNewGate()
        XCTAssertTrue(store.showOnboardingSheet)
        XCTAssertFalse(store.showWhatsNewModal)

        // Switching language updates store immediately
        store.setLanguage(.es)
        XCTAssertEqual(store.language, .es)
        XCTAssertEqual(store.t("nav.settings"), "Configuración")

        // Completing onboarding marks Spotlight seen
        store.completeOnboarding()
        XCTAssertTrue(store.onboardingCompleted)
        XCTAssertFalse(store.showOnboardingSheet)
        XCTAssertEqual(suite.string(forKey: WhatsNewStore.lastSeenStorageKey), WhatsNewStore.currentAppVersion)

        // Settings replay opens onboarding at step 0
        store.onboardingState.step = 2
        store.openOnboardingReplay()
        XCTAssertTrue(store.showOnboardingSheet)
        XCTAssertEqual(store.onboardingState.step, 0)
    }

    @MainActor
    func testPerAccountIsolationAndSwitchAccountHandoffURL() async {
        XCTAssertEqual(
            AppStore.buildHandoffURL(
                authorizationUrl: "https://app.eigna.ai/app?handoff_id=h1",
                provider: "google",
                switchAccount: true
            ),
            "https://app.eigna.ai/app?handoff_id=h1&provider=google&switch_account=1"
        )
        XCTAssertEqual(
            AppStore.buildHandoffURL(
                authorizationUrl: "https://app.eigna.ai/app?handoff_id=h1&switch_account=1",
                provider: nil,
                switchAccount: true
            ),
            "https://app.eigna.ai/app?handoff_id=h1&switch_account=1"
        )

        let secrets = InMemorySecretStore()
        let store = AppStore(secrets: secrets, launchArguments: [])
        let aliceOrg1 = EignaAccount(
            userId: "u-alice",
            email: "alice@example.com",
            name: "Alice",
            role: "owner",
            orgId: "org-1",
            orgSlug: "acme",
            orgName: "Acme",
            approved: true,
            memberships: []
        )
        let aliceOrg2 = EignaAccount(
            userId: "u-alice",
            email: "Alice@Example.com",
            name: "Alice",
            role: "owner",
            orgId: "org-2",
            orgSlug: "labs",
            orgName: "Labs",
            approved: true,
            memberships: []
        )
        let bob = EignaAccount(
            userId: "u-bob",
            email: "bob@example.com",
            name: "Bob",
            role: "owner",
            orgId: "org-3",
            orgSlug: "beta",
            orgName: "Beta",
            approved: true,
            memberships: []
        )

        store.applySignedInAccount(aliceOrg1, cookie: "cookie-alice")
        store.bots.append(BotProfile(id: "cw-pathology", name: "Pathology expert", role: "Med"))
        store.messagesByBot["cw-general"] = [
            ChatMessage(role: "user", content: "Alice secret", timestamp: "Now")
        ]

        // Same person switching org keeps all Bots and messages
        store.applySignedInAccount(aliceOrg2, cookie: "cookie-alice-2")
        XCTAssertTrue(store.bots.contains(where: { $0.id == "cw-pathology" }))
        XCTAssertEqual(store.messagesByBot["cw-general"]?.count, 1)

        // Sign out clears Bots & messages and arms switch_account=1
        await store.signOut()
        XCTAssertTrue(store.forceSwitchAccountHandoff)
        XCTAssertEqual(store.bots.map(\.id), ["cw-general"])
        XCTAssertTrue(store.messagesByBot.isEmpty)

        // New account Bob gets clean Orchestrator Bot only
        store.applySignedInAccount(bob, cookie: "cookie-bob")
        XCTAssertFalse(store.forceSwitchAccountHandoff)
        XCTAssertEqual(store.accountOwnerEmail, "bob@example.com")
        XCTAssertEqual(store.bots.map(\.id), ["cw-general"])
        XCTAssertTrue(store.messagesByBot.isEmpty)
    }
}
