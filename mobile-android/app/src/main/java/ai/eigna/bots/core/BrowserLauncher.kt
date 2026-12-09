package ai.eigna.bots.core

import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import androidx.browser.customtabs.CustomTabColorSchemeParams
import androidx.browser.customtabs.CustomTabsIntent

/**
 * Launches 1-click OAuth flows and Stripe Customer Portal inside Chrome Custom Tabs
 * (falling back cleanly to standard ACTION_VIEW if Custom Tabs is unavailable).
 */
object BrowserLauncher {
    fun openUrl(context: Context, url: String) {
        val uri = Uri.parse(url.trim())
        val darkToolbar = CustomTabColorSchemeParams.Builder()
            .setToolbarColor(Color.parseColor("#0B0C0E"))
            .setNavigationBarColor(Color.parseColor("#0B0C0E"))
            .build()
        val intent = CustomTabsIntent.Builder()
            .setDefaultColorSchemeParams(darkToolbar)
            .setColorScheme(CustomTabsIntent.COLOR_SCHEME_DARK)
            .setShowTitle(true)
            .build()
        runCatching {
            intent.launchUrl(context, uri)
        }.onFailure {
            val fallback = Intent(Intent.ACTION_VIEW, uri).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            runCatching { context.startActivity(fallback) }
        }
    }
}
