@file:Suppress("DEPRECATION")

package ai.eigna.bots.core

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import java.util.concurrent.ConcurrentHashMap

interface KeyValueStorage {
    fun getString(key: String): String?
    fun putString(key: String, value: String)
    fun remove(key: String)
    fun clearAll()
}

/**
 * In-memory implementation strictly for offline unit tests.
 */
class InMemorySecureStore : KeyValueStorage {
    private val map = ConcurrentHashMap<String, String>()
    override fun getString(key: String): String? = map[key]
    override fun putString(key: String, value: String) {
        map[key] = value
    }

    override fun remove(key: String) {
        map.remove(key)
    }

    override fun clearAll() {
        map.clear()
    }
}

/**
 * Android Keystore AES256-GCM EncryptedSharedPreferences vault storing session tokens,
 * active organization state, zero-knowledge Vault entries, and user preferences.
 */
class SecureStore(context: Context) : KeyValueStorage {
    private val prefs: SharedPreferences = createEncryptedPrefs(context.applicationContext)

    override fun getString(key: String): String? = prefs.getString(key, null)

    override fun putString(key: String, value: String) {
        prefs.edit().putString(key, value).apply()
    }

    override fun remove(key: String) {
        prefs.edit().remove(key).apply()
    }

    override fun clearAll() {
        prefs.edit().clear().apply()
    }

    var sessionCookie: String?
        get() = getString(KEY_SESSION_COOKIE)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_SESSION_COOKIE) else putString(KEY_SESSION_COOKIE, value)
        }

    var apiKey: String?
        get() = getString(KEY_API_KEY)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_API_KEY) else putString(KEY_API_KEY, value)
        }

    var activeOrgSlug: String?
        get() = getString(KEY_ACTIVE_ORG_SLUG)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_ACTIVE_ORG_SLUG) else putString(KEY_ACTIVE_ORG_SLUG, value)
        }

    var cachedAccountJson: String?
        get() = getString(KEY_CACHED_ACCOUNT)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_CACHED_ACCOUNT) else putString(KEY_CACHED_ACCOUNT, value)
        }

    var connectedComputersJson: String?
        get() = getString("connected_computers_json")
        set(value) {
            if (value.isNullOrBlank()) remove("connected_computers_json") else putString("connected_computers_json", value)
        }

    var lastSeenFeatureModalVersion: String?
        get() = getString(WhatsNewStore.PREF_KEY_LAST_SEEN)
        set(value) {
            if (value.isNullOrBlank()) remove(WhatsNewStore.PREF_KEY_LAST_SEEN)
            else putString(WhatsNewStore.PREF_KEY_LAST_SEEN, value)
        }

    var themeMode: String
        get() = getString(KEY_THEME_MODE) ?: "dark"
        set(value) = putString(KEY_THEME_MODE, value)

    var hideOrchestratorBot: Boolean
        get() = getString(KEY_HIDE_ORCHESTRATOR) == "true"
        set(value) = putString(KEY_HIDE_ORCHESTRATOR, value.toString())

    var language: String
        get() = getString(KEY_LANGUAGE) ?: "en"
        set(value) = putString(KEY_LANGUAGE, value)

    var onboardingCompleted: Boolean
        get() = getString(KEY_ONBOARDING_COMPLETED) == "true"
        set(value) = putString(KEY_ONBOARDING_COMPLETED, value.toString())

    var onboardingFocus: String?
        get() = getString(KEY_ONBOARDING_FOCUS)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_ONBOARDING_FOCUS) else putString(KEY_ONBOARDING_FOCUS, value)
        }

    var onboardingHarnessesCsv: String?
        get() = getString(KEY_ONBOARDING_HARNESSES)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_ONBOARDING_HARNESSES) else putString(KEY_ONBOARDING_HARNESSES, value)
        }

    var vaultSecretsJson: String?
        get() = getString(KEY_VAULT_SECRETS)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_VAULT_SECRETS) else putString(KEY_VAULT_SECRETS, value)
        }

    var customMcpsJson: String?
        get() = getString(KEY_CUSTOM_MCPS)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_CUSTOM_MCPS) else putString(KEY_CUSTOM_MCPS, value)
        }

    var onePasswordRefsJson: String?
        get() = getString(KEY_ONEPASSWORD_REFS)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_ONEPASSWORD_REFS) else putString(KEY_ONEPASSWORD_REFS, value)
        }

    var brandThemeJson: String?
        get() = getString(KEY_BRAND_THEME)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_BRAND_THEME) else putString(KEY_BRAND_THEME, value)
        }

    var pluginTokensJson: String?
        get() = getString(KEY_PLUGIN_TOKENS)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_PLUGIN_TOKENS) else putString(KEY_PLUGIN_TOKENS, value)
        }

    var accountOwnerEmail: String?
        get() = getString(KEY_ACCOUNT_OWNER_EMAIL)
        set(value) {
            if (value.isNullOrBlank()) remove(KEY_ACCOUNT_OWNER_EMAIL)
            else putString(KEY_ACCOUNT_OWNER_EMAIL, value.trim().lowercase())
        }

    fun clearAccountScopedData() {
        remove(KEY_VAULT_SECRETS)
        remove(KEY_CUSTOM_MCPS)
        remove(KEY_ONEPASSWORD_REFS)
        remove(KEY_BRAND_THEME)
        remove(KEY_PLUGIN_TOKENS)
        remove(KEY_HIDE_ORCHESTRATOR)
        remove(KEY_ACCOUNT_OWNER_EMAIL)
    }

    fun clearSession() {
        remove(KEY_SESSION_COOKIE)
        remove(KEY_API_KEY)
        remove(KEY_CACHED_ACCOUNT)
        remove(KEY_ACTIVE_ORG_SLUG)
        clearAccountScopedData()
    }

    companion object {
        private const val FILE_NAME = "eigna_bots_secure_vault"
        private const val KEY_SESSION_COOKIE = "session_cookie"
        private const val KEY_API_KEY = "api_key"
        private const val KEY_ACTIVE_ORG_SLUG = "active_org_slug"
        private const val KEY_CACHED_ACCOUNT = "cached_account_json"
        private const val KEY_ACCOUNT_OWNER_EMAIL = "account_owner_email"
        private const val KEY_THEME_MODE = "theme_mode"
        private const val KEY_HIDE_ORCHESTRATOR = "hide_orchestrator_bot"
        private const val KEY_LANGUAGE = "app_language"
        private const val KEY_ONBOARDING_COMPLETED = "onboarding_completed"
        private const val KEY_ONBOARDING_FOCUS = "onboarding_focus"
        private const val KEY_ONBOARDING_HARNESSES = "onboarding_harnesses"
        private const val KEY_VAULT_SECRETS = "vault_secrets_json"
        private const val KEY_CUSTOM_MCPS = "custom_mcps_json"
        private const val KEY_ONEPASSWORD_REFS = "onepassword_refs_json"
        private const val KEY_BRAND_THEME = "brand_theme_json"
        private const val KEY_PLUGIN_TOKENS = "plugin_tokens_json"

        private fun createEncryptedPrefs(context: Context): SharedPreferences {
            val masterKey = MasterKey.Builder(context)
                .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
                .build()
            return EncryptedSharedPreferences.create(
                context,
                FILE_NAME,
                masterKey,
                EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
                EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
            )
        }
    }
}
