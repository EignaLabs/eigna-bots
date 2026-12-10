package ai.eigna.bots.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import ai.eigna.bots.core.EignaUiState
import ai.eigna.bots.core.WhatsNewStore
import ai.eigna.bots.ui.components.EignaMark
import ai.eigna.bots.ui.components.OAuthBrandIcon
import ai.eigna.bots.ui.components.OAuthProvider
import ai.eigna.bots.ui.theme.LocalEignaColors

/**
 * Mandatory sign-in gate supporting native OAuth handoff for Google, Apple, Microsoft, and GitHub
 * plus email verification code sign-in.
 */
@Composable
fun LoginScreen(
    state: EignaUiState,
    onRequestEmailCode: (String) -> Unit,
    onVerifyEmailCode: (String) -> Unit,
    onResetEmailChallenge: () -> Unit,
    onLaunchOAuth: (provider: String) -> Unit,
) {
    val colors = LocalEignaColors.current
    var email by remember { mutableStateOf(state.pendingEmail) }
    var code by remember { mutableStateOf("") }
    val awaitingCode = !state.emailChallengeId.isNullOrBlank()

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.canvas)
            .safeDrawingPadding()
            .imePadding(),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp, vertical = 32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            EignaMark(height = 54.dp, tint = colors.ink)

            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = "Eigna Bots",
                    style = MaterialTheme.typography.headlineMedium,
                    color = colors.ink,
                )
                Text(
                    text = "Sign in with your Eigna workspace to access Bots, 24/7 Cloud Routines, and private models.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.muted,
                    textAlign = TextAlign.Center,
                )
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.surface1)
                    .border(1.dp, colors.hairlineStrong, RoundedCornerShape(18.dp))
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                OAuthProvider.entries.forEach { provider ->
                    OAuthProviderButton(
                        provider = provider,
                        enabled = !state.authBusy,
                        onClick = { onLaunchOAuth(provider.id) },
                    )
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    HorizontalDivider(modifier = Modifier.weight(1f), color = colors.hairline)
                    Text("or continue with email", style = MaterialTheme.typography.labelSmall, color = colors.muted)
                    HorizontalDivider(modifier = Modifier.weight(1f), color = colors.hairline)
                }

                if (!awaitingCode) {
                    Text(
                        text = "Work email",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.soft,
                    )
                    OutlinedTextField(
                        value = email,
                        onValueChange = { email = it },
                        singleLine = true,
                        placeholder = { Text("you@company.com", color = colors.muted) },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(12.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedBorderColor = colors.accent,
                            unfocusedBorderColor = colors.hairlineStrong,
                            focusedTextColor = colors.ink,
                            unfocusedTextColor = colors.ink,
                            focusedContainerColor = colors.surface2,
                            unfocusedContainerColor = colors.surface2,
                        ),
                    )
                    Button(
                        onClick = { onRequestEmailCode(email) },
                        enabled = !state.authBusy,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(48.dp),
                        shape = RoundedCornerShape(12.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = colors.accent,
                            contentColor = colors.accentInk,
                        ),
                    ) {
                        if (state.authBusy) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(18.dp),
                                strokeWidth = 2.dp,
                                color = colors.accentInk,
                            )
                        } else {
                            Text("Send sign-in code")
                        }
                    }
                } else {
                    Text(
                        text = "Verification code sent to ${state.pendingEmail}",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.soft,
                    )
                    OutlinedTextField(
                        value = code,
                        onValueChange = { code = it },
                        singleLine = true,
                        placeholder = { Text("Enter 6-digit code", color = colors.muted) },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(12.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedBorderColor = colors.accent,
                            unfocusedBorderColor = colors.hairlineStrong,
                            focusedTextColor = colors.ink,
                            unfocusedTextColor = colors.ink,
                            focusedContainerColor = colors.surface2,
                            unfocusedContainerColor = colors.surface2,
                        ),
                    )
                    Button(
                        onClick = { onVerifyEmailCode(code) },
                        enabled = !state.authBusy,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(48.dp),
                        shape = RoundedCornerShape(12.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = colors.accent,
                            contentColor = colors.accentInk,
                        ),
                    ) {
                        if (state.authBusy) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(18.dp),
                                strokeWidth = 2.dp,
                                color = colors.accentInk,
                            )
                        } else {
                            Text("Verify & Sign in")
                        }
                    }
                    TextButton(
                        onClick = {
                            code = ""
                            onResetEmailChallenge()
                        },
                        modifier = Modifier.align(Alignment.CenterHorizontally),
                    ) {
                        Text("Use another email", color = colors.muted)
                    }
                }

                if (!state.authError.isNullOrBlank()) {
                    Text(
                        text = state.authError,
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.dangerInk,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(colors.dangerBg)
                            .padding(10.dp),
                    )
                }
            }

            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = "Eigna Bots v${WhatsNewStore.CURRENT_APP_VERSION} · Android Keystore Protected",
                style = MaterialTheme.typography.labelSmall,
                color = colors.muted,
            )
        }
    }
}

@Composable
private fun OAuthProviderButton(
    provider: OAuthProvider,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val colors = LocalEignaColors.current
    OutlinedButton(
        onClick = onClick,
        enabled = enabled,
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp),
        shape = RoundedCornerShape(12.dp),
        border = androidx.compose.foundation.BorderStroke(1.dp, colors.hairlineStrong),
        colors = ButtonDefaults.outlinedButtonColors(
            containerColor = colors.surface2,
            contentColor = colors.ink,
        ),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            OAuthBrandIcon(provider = provider, size = 20.dp, tint = colors.ink)
            Text(provider.buttonLabel, style = MaterialTheme.typography.labelMedium)
        }
    }
}
