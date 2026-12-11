package ai.eigna.bots

import ai.eigna.bots.core.AppLanguage
import ai.eigna.bots.core.BotProfile
import ai.eigna.bots.core.ChatMessageItem
import ai.eigna.bots.core.EignaAccount
import ai.eigna.bots.core.EignaApiClient
import ai.eigna.bots.core.EignaUiState
import ai.eigna.bots.core.EignaViewModel
import ai.eigna.bots.core.I18n
import ai.eigna.bots.core.MobileRuntimeChoice
import ai.eigna.bots.core.OnboardingFlowState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class I18nAndOnboardingTest {

    private fun readAssetJson(code: String): String {
        val candidates = listOf(
            File("src/main/assets/i18n/$code.json"),
            File("app/src/main/assets/i18n/$code.json"),
        )
        val file = candidates.firstOrNull { it.exists() }
            ?: error("Could not locate i18n asset $code.json from ${File(".").absolutePath}")
        return file.readText()
    }

    @Test
    fun allLanguageJsonAssets_haveExactKeyParityAndNonEmptyValues() {
        val en = I18n.parseLanguageJson(readAssetJson("en"))
        val es = I18n.parseLanguageJson(readAssetJson("es"))
        val de = I18n.parseLanguageJson(readAssetJson("de"))

        assertTrue("en.json must not be empty", en.isNotEmpty())
        assertEquals("es.json keys must match en.json 100%", en.keys, es.keys)
        assertEquals("de.json keys must match en.json 100%", en.keys, de.keys)

        for ((name, catalog) in listOf("en" to en, "es" to es, "de" to de)) {
            for ((k, v) in catalog) {
                assertTrue("$name.json has empty value for '$k'", v.isNotBlank())
            }
        }
    }

    @Test
    fun allLanguageJsonAssets_containZeroForbiddenTerms() {
        val forbiddenSubstrings = listOf(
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
        )
        val forbiddenWords = setOf("llama", "ergo", "kimi")

        for (lang in AppLanguage.entries) {
            val map = I18n.parseLanguageJson(readAssetJson(lang.code))
            for ((key, value) in map) {
                val lc = value.lowercase()
                for (forbidden in forbiddenSubstrings) {
                    assertFalse(
                        "forbidden term '$forbidden' in ${lang.code}.json[$key]: $value",
                        lc.contains(forbidden),
                    )
                }
                val words = lc.split(Regex("[^a-z0-9]+"))
                for (word in words) {
                    assertFalse(
                        "forbidden word '$word' in ${lang.code}.json[$key]: $value",
                        forbiddenWords.contains(word),
                    )
                }
            }
        }
    }

    @Test
    fun i18nLookup_translatesFallsBackToEnglishAndInterpolates() {
        I18n.loadRawCatalogs(
            mapOf(
                AppLanguage.EN to readAssetJson("en"),
                AppLanguage.ES to readAssetJson("es"),
                AppLanguage.DE to readAssetJson("de"),
            ),
        )

        assertEquals("Models", I18n.t(AppLanguage.EN, "nav.models"))
        assertEquals("Modelos", I18n.t(AppLanguage.ES, "nav.models"))
        assertEquals("Modelle", I18n.t(AppLanguage.DE, "nav.models"))

        assertEquals("Choose your language", I18n.t(AppLanguage.EN, "onboarding.step1.title"))
        assertEquals("Elige tu idioma", I18n.t(AppLanguage.ES, "onboarding.step1.title"))
        assertEquals("Wähle deine Sprache", I18n.t(AppLanguage.DE, "onboarding.step1.title"))

        assertEquals(
            "Paso 3 de 5",
            I18n.t(AppLanguage.ES, "onboarding.stepProgress", mapOf("step" to "3", "total" to "5")),
        )
        assertEquals(
            "Schritt 4 von 5",
            I18n.t(AppLanguage.DE, "onboarding.stepProgress", mapOf("step" to "4", "total" to "5")),
        )
        assertEquals("unknown.key", I18n.t(AppLanguage.DE, "unknown.key"))

        assertEquals(AppLanguage.ES, AppLanguage.fromCode("es-AR"))
        assertEquals(AppLanguage.DE, AppLanguage.fromCode("de_DE"))
        assertEquals(AppLanguage.EN, AppLanguage.fromCode("pt"))
        assertEquals(AppLanguage.EN, AppLanguage.fromCode(null))
    }

    @Test
    fun onboardingFlowState_threeStepMobileRuntimeTransitions() {
        assertEquals(3, OnboardingFlowState.TOTAL_STEPS)

        var flow = OnboardingFlowState()
        assertEquals(0, flow.step)
        assertEquals(MobileRuntimeChoice.CLOUD, flow.selectedRuntime)

        flow = flow.nextStep()
        assertEquals(1, flow.step)
        flow = flow.selectRuntime(MobileRuntimeChoice.COMPUTER)
        assertEquals(MobileRuntimeChoice.COMPUTER, flow.selectedRuntime)

        flow = flow.nextStep()
        assertEquals(2, flow.step)
        flow = flow.nextStep() // clamped
        assertEquals(2, flow.step)

        flow = flow.prevStep()
        assertEquals(1, flow.step)
    }

    @Test
    fun perAccountIsolation_andSwitchAccountHandoffUrl() {
        assertEquals(
            "https://app.eigna.ai/app?handoff_id=h1&provider=google&switch_account=1",
            EignaApiClient.buildHandoffUrl(
                authorizationUrl = "https://app.eigna.ai/app?handoff_id=h1",
                provider = "google",
                redirectUri = null,
                switchAccount = true,
            ),
        )
        assertEquals(
            "https://app.eigna.ai/app?handoff_id=h1&switch_account=1",
            EignaApiClient.buildHandoffUrl(
                authorizationUrl = "https://app.eigna.ai/app?handoff_id=h1&switch_account=1",
                provider = null,
                redirectUri = null,
                switchAccount = true,
            ),
        )

        val aliceOrg1 = EignaAccount(
            userId = "u-alice",
            email = "alice@example.com",
            name = "Alice",
            role = "owner",
            orgId = "org-1",
            orgSlug = "acme",
            orgName = "Acme",
            approved = true,
        )
        val aliceOrg2 = aliceOrg1.copy(email = "Alice@Example.com", orgId = "org-2", orgSlug = "labs", orgName = "Labs")
        val bob = EignaAccount(
            userId = "u-bob",
            email = "bob@example.com",
            name = "Bob",
            role = "owner",
            orgId = "org-3",
            orgSlug = "beta",
            orgName = "Beta",
            approved = true,
        )

        var state = EignaViewModel.applyAccountTransition(EignaUiState(), aliceOrg1)
        state = state.copy(
            bots = state.bots + BotProfile(id = "cw-pathology", name = "Pathology expert", role = "Med"),
            messagesByBot = mapOf("cw-general" to listOf(ChatMessageItem(id = "m1", botId = "cw-general", role = "user", content = "Alice secret"))),
        )

        // Same person switching org keeps all Bots & messages
        state = EignaViewModel.applyAccountTransition(state, aliceOrg2)
        assertTrue(state.bots.any { it.id == "cw-pathology" })
        assertEquals(1, state.messagesByBot["cw-general"]?.size)

        // Switching to a different account wipes Alice's Bots & messages to clean Orchestrator Bot
        state = EignaViewModel.applyAccountTransition(state, bob)
        assertEquals("bob@example.com", state.accountOwnerEmail)
        assertEquals(listOf("cw-general"), state.bots.map { it.id })
        assertTrue(state.messagesByBot.isEmpty())
        assertFalse(state.forceSwitchAccountHandoff)
    }
}
