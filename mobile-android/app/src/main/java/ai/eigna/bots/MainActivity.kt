package ai.eigna.bots

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import ai.eigna.bots.core.EignaViewModel
import ai.eigna.bots.ui.screens.LoginScreen
import ai.eigna.bots.ui.screens.MainScaffold
import ai.eigna.bots.ui.theme.EignaTheme

class MainActivity : ComponentActivity() {
    private val viewModel: EignaViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        intent?.data?.let { viewModel.handleIncomingDeepLink(it) }

        setContent {
            val uiState by viewModel.state.collectAsStateWithLifecycle()
            EignaTheme(
                darkTheme = uiState.darkTheme,
                orgBrandTheme = uiState.orgBrandTheme,
                applyOrgBrandTheme = uiState.applyOrgBrandTheme,
            ) {
                if (!uiState.isLoggedIn) {
                    LoginScreen(
                        state = uiState,
                        onRequestEmailCode = { viewModel.requestEmailCode(it) },
                        onVerifyEmailCode = { viewModel.verifyEmailCode(it) },
                        onResetEmailChallenge = { viewModel.resetEmailChallenge() },
                        onLaunchOAuth = { provider -> viewModel.launchOAuthSignIn(this, provider) },
                    )
                } else {
                    MainScaffold(
                        state = uiState,
                        viewModel = viewModel,
                    )
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        intent.data?.let { viewModel.handleIncomingDeepLink(it) }
    }
}
