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

    func testFiveStepOnboardingStateTransitionsAndHarnessToggles() {
        var flow = OnboardingState()
        XCTAssertEqual(OnboardingState.totalSteps, 5)
        XCTAssertEqual(OnboardingHarnessItem.all.count, 6)
        XCTAssertEqual(OnboardingFocusItem.all.count, 4)
        XCTAssertEqual(OnboardingQuickPluginItem.all.count, 4)
        XCTAssertEqual(flow.step, 0)

        flow.nextStep()
        XCTAssertEqual(flow.step, 1)
        flow.nextStep()
        flow.nextStep()
        XCTAssertEqual(flow.step, 3)

        // Step 4: enable and skip harnesses + quick-jump plugin
        flow.toggleEnableHarness("claude-code")
        XCTAssertTrue(flow.enabledHarnesses.contains("claude-code"))
        XCTAssertFalse(flow.skippedHarnesses.contains("claude-code"))

        flow.toggleSkipHarness("claude-code")
        XCTAssertFalse(flow.enabledHarnesses.contains("claude-code"))
        XCTAssertTrue(flow.skippedHarnesses.contains("claude-code"))

        flow.toggleQuickPlugin("figma")
        XCTAssertEqual(flow.pendingPluginSlug, "figma")

        // Step 5: select focus & clamp bounds
        flow.nextStep()
        XCTAssertEqual(flow.step, 4)
        flow.nextStep()
        XCTAssertEqual(flow.step, 4)

        flow.selectFocus("designer")
        XCTAssertEqual(flow.selectedFocus, "designer")
        flow.prevStep()
        XCTAssertEqual(flow.step, 3)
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

        // Completing onboarding with a quick-jump plugin switches to Plugins tab & marks Spotlight seen
        store.onboardingState.toggleQuickPlugin("blender")
        store.completeOnboarding()
        XCTAssertTrue(store.onboardingCompleted)
        XCTAssertFalse(store.showOnboardingSheet)
        XCTAssertEqual(store.selectedTab, .plugins)
        XCTAssertEqual(suite.string(forKey: WhatsNewStore.lastSeenStorageKey), WhatsNewStore.currentAppVersion)

        // Settings replay opens onboarding at step 0
        store.onboardingState.step = 3
        store.openOnboardingReplay()
        XCTAssertTrue(store.showOnboardingSheet)
        XCTAssertEqual(store.onboardingState.step, 0)
    }
}
