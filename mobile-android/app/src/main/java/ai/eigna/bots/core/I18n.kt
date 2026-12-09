package ai.eigna.bots.core

import android.content.Context
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.util.concurrent.ConcurrentHashMap

enum class AppLanguage(
    val code: String,
    val shortBadge: String,
    val nativeName: String,
) {
    EN("en", "EN", "English"),
    ES("es", "ES", "Español"),
    DE("de", "DE", "Deutsch");

    companion object {
        fun fromCode(raw: String?): AppLanguage {
            val primary = raw
                ?.trim()
                ?.split('-', '_')
                ?.firstOrNull()
                ?.lowercase()
                ?: return EN
            return entries.firstOrNull { it.code == primary } ?: EN
        }
    }
}

data class OnboardingHarnessItem(
    val id: String,
    val name: String,
) {
    companion object {
        val ALL: List<OnboardingHarnessItem> = listOf(
            OnboardingHarnessItem("claude-code", "Claude Code"),
            OnboardingHarnessItem("codex", "Codex"),
            OnboardingHarnessItem("antigravity", "Antigravity (AGY)"),
            OnboardingHarnessItem("cursor", "Cursor"),
            OnboardingHarnessItem("gemini-cli", "Gemini CLI"),
            OnboardingHarnessItem("ollama-lmstudio", "Ollama / LM Studio"),
        )
    }
}

data class OnboardingQuickPluginItem(
    val slug: String,
    val label: String,
) {
    companion object {
        val ALL: List<OnboardingQuickPluginItem> = listOf(
            OnboardingQuickPluginItem("gmail", "Gmail"),
            OnboardingQuickPluginItem("figma", "Figma"),
            OnboardingQuickPluginItem("blender", "Blender"),
            OnboardingQuickPluginItem("whatsapp-business", "WhatsApp / Telegram"),
        )
    }
}

data class OnboardingFocusItem(
    val id: String,
    val titleKey: String,
    val bodyKey: String,
) {
    companion object {
        val ALL: List<OnboardingFocusItem> = listOf(
            OnboardingFocusItem(
                id = "designer",
                titleKey = "onboarding.step5.focusDesignerTitle",
                bodyKey = "onboarding.step5.focusDesignerBody",
            ),
            OnboardingFocusItem(
                id = "founder",
                titleKey = "onboarding.step5.focusFounderTitle",
                bodyKey = "onboarding.step5.focusFounderBody",
            ),
            OnboardingFocusItem(
                id = "developer",
                titleKey = "onboarding.step5.focusDeveloperTitle",
                bodyKey = "onboarding.step5.focusDeveloperBody",
            ),
            OnboardingFocusItem(
                id = "personal",
                titleKey = "onboarding.step5.focusPersonalTitle",
                bodyKey = "onboarding.step5.focusPersonalBody",
            ),
        )
    }
}

/**
 * Pure 5-step Language-First Onboarding state machine (lockstep with Desktop & iOS).
 */
data class OnboardingFlowState(
    val step: Int = 0,
    val enabledHarnesses: Set<String> = emptySet(),
    val skippedHarnesses: Set<String> = emptySet(),
    val pendingPluginSlug: String? = null,
    val selectedFocus: String? = null,
) {
    fun nextStep(): OnboardingFlowState =
        if (step + 1 < TOTAL_STEPS) copy(step = step + 1) else this

    fun prevStep(): OnboardingFlowState =
        copy(step = (step - 1).coerceAtLeast(0))

    fun toggleEnableHarness(id: String): OnboardingFlowState =
        if (enabledHarnesses.contains(id)) {
            copy(enabledHarnesses = enabledHarnesses - id)
        } else {
            copy(
                enabledHarnesses = enabledHarnesses + id,
                skippedHarnesses = skippedHarnesses - id,
            )
        }

    fun toggleSkipHarness(id: String): OnboardingFlowState =
        if (skippedHarnesses.contains(id)) {
            copy(skippedHarnesses = skippedHarnesses - id)
        } else {
            copy(
                skippedHarnesses = skippedHarnesses + id,
                enabledHarnesses = enabledHarnesses - id,
            )
        }

    fun toggleQuickPlugin(slug: String): OnboardingFlowState =
        copy(pendingPluginSlug = if (pendingPluginSlug == slug) null else slug)

    fun selectFocus(focusId: String): OnboardingFlowState =
        copy(selectedFocus = if (selectedFocus == focusId) null else focusId)

    companion object {
        const val TOTAL_STEPS: Int = 5
    }
}

/**
 * Lightweight 1-JSON-per-language i18n catalog (`assets/i18n/{en,es,de}.json`) with English fallback.
 */
object I18n {
    private val jsonParser = Json { ignoreUnknownKeys = true }
    private val catalogs = ConcurrentHashMap<AppLanguage, Map<String, String>>()

    fun init(context: Context) {
        val assetManager = context.applicationContext.assets
        for (lang in AppLanguage.entries) {
            runCatching {
                assetManager.open("i18n/${lang.code}.json").bufferedReader().use { it.readText() }
            }.onSuccess { raw ->
                catalogs[lang] = parseLanguageJson(raw)
            }
        }
    }

    fun loadRawCatalogs(rawByLang: Map<AppLanguage, String>) {
        rawByLang.forEach { (lang, raw) ->
            catalogs[lang] = parseLanguageJson(raw)
        }
    }

    fun parseLanguageJson(raw: String): Map<String, String> {
        val root = jsonParser.parseToJsonElement(raw)
        val out = LinkedHashMap<String, String>()
        flatten("", root, out)
        return out
    }

    private fun flatten(prefix: String, element: JsonElement, out: MutableMap<String, String>) {
        when (element) {
            is JsonObject -> {
                for ((k, v) in element) {
                    val nextKey = if (prefix.isEmpty()) k else "$prefix.$k"
                    flatten(nextKey, v, out)
                }
            }
            is JsonPrimitive -> {
                if (element.isString) {
                    out[prefix] = element.content
                }
            }
            else -> Unit
        }
    }

    fun t(
        lang: AppLanguage,
        key: String,
        args: Map<String, String> = emptyMap(),
    ): String {
        var resolved = catalogs[lang]?.get(key)
            ?: catalogs[AppLanguage.EN]?.get(key)
            ?: key
        for ((name, value) in args) {
            resolved = resolved.replace("{$name}", value)
        }
        return resolved
    }
}
