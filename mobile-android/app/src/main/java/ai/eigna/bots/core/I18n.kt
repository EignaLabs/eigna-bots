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

enum class MobileRuntimeChoice {
    CLOUD,
    COMPUTER,
}

/**
 * Pure 3-step Mobile-native Onboarding state machine (Language -> Cloud/Tailscale Runtime -> Ready).
 * Mobile Bots run exclusively via Eigna Cloud Bots or a direct Tailscale/LAN bridge to the user's computer.
 */
data class OnboardingFlowState(
    val step: Int = 0,
    val selectedRuntime: MobileRuntimeChoice = MobileRuntimeChoice.CLOUD,
    val computerNameDraft: String = "",
    val computerHostPortDraft: String = "",
    val computerTokenDraft: String = "",
    val computerTestStatus: String? = null,
    val biometricLockEnabled: Boolean = true,
    val notificationsEnabled: Boolean = true,
) {
    fun nextStep(): OnboardingFlowState =
        if (step + 1 < TOTAL_STEPS) copy(step = step + 1) else this

    fun prevStep(): OnboardingFlowState =
        copy(step = (step - 1).coerceAtLeast(0))

    fun selectRuntime(choice: MobileRuntimeChoice): OnboardingFlowState =
        copy(selectedRuntime = choice)

    companion object {
        const val TOTAL_STEPS: Int = 3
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
