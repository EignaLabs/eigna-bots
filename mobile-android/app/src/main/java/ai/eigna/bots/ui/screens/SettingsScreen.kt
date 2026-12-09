package ai.eigna.bots.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.OpenInNew
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import ai.eigna.bots.core.EignaUiState
import ai.eigna.bots.core.EignaViewModel
import ai.eigna.bots.core.ReleaseKind
import ai.eigna.bots.core.WhatsNewStore
import ai.eigna.bots.ui.components.StatusPill
import ai.eigna.bots.ui.theme.LocalEignaColors
import ai.eigna.bots.ui.theme.parseHexColorOrNull

@Composable
fun SettingsScreen(
    state: EignaUiState,
    viewModel: EignaViewModel,
) {
    val colors = LocalEignaColors.current
    val context = LocalContext.current
    var secretKeyInput by remember { mutableStateOf("") }
    var secretValInput by remember { mutableStateOf("") }
    var accentHexInput by remember(state.orgBrandTheme?.accent) {
        mutableStateOf(state.orgBrandTheme?.accent ?: "#FFFFFF")
    }

    val accentSwatches = listOf("#FFFFFF", "#9DB6CC", "#93ADA4", "#E6B86E", "#C98982", "#A994E0")

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.canvas),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item {
            Text("Settings", style = MaterialTheme.typography.headlineMedium, color = colors.ink)
        }

        // Profile & Organization Switcher
        item {
            SettingsCard(title = "Workspace & Account") {
                val acct = state.account
                Text(acct?.displayName ?: "Signed in", style = MaterialTheme.typography.titleMedium, color = colors.ink)
                Text("${acct?.email.orEmpty()} · ${acct?.role ?: "member"}", style = MaterialTheme.typography.bodySmall, color = colors.muted)

                if ((acct?.memberships?.size ?: 0) > 1) {
                    Text("ORGANIZATIONS", style = MaterialTheme.typography.labelSmall, color = colors.muted)
                    Row(
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        acct?.memberships.orEmpty().forEach { org ->
                            val active = org.orgSlug == acct?.orgSlug
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(if (active) colors.accent else colors.surface2)
                                    .clickable { viewModel.switchOrganization(org.orgSlug) }
                                    .padding(horizontal = 12.dp, vertical = 7.dp),
                            ) {
                                Text(
                                    text = org.orgDisplayName.ifBlank { org.orgSlug },
                                    style = MaterialTheme.typography.labelMedium,
                                    color = if (active) colors.accentInk else colors.soft,
                                )
                            }
                        }
                    }
                }
            }
        }

        // Cloud Billing & Free Trial (B18) + Manage billing (Stripe Portal via Chrome Custom Tabs)
        item {
            SettingsCard(title = "Cloud Plan & Billing") {
                val billing = state.billingStatus
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(billing.planDisplayLabel, style = MaterialTheme.typography.titleMedium, color = colors.ink)
                    if (billing.isTrial) {
                        StatusPill(
                            text = billing.trialBadgeCopy,
                            background = colors.okBg,
                            foreground = colors.okInk,
                        )
                    } else {
                        StatusPill(
                            text = billing.status.replaceFirstChar { it.uppercase() },
                            background = colors.infoBg,
                            foreground = colors.infoInk,
                        )
                    }
                }
                Text(
                    text = if (billing.isTrial) {
                        "Your workspace includes full Cloud Bot VMs and 24/7 Cloud Routines during your trial with zero credit card required."
                    } else {
                        "Active Cloud microVMs: ${billing.cloudVmsActive} / ${billing.cloudVmsLimit.coerceAtLeast(1)}."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.muted,
                )
                Button(
                    onClick = { viewModel.openStripeBillingPortal(context) },
                    enabled = !state.billingBusy,
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(12.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = colors.accent,
                        contentColor = colors.accentInk,
                    ),
                ) {
                    if (state.billingBusy) {
                        CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp, color = colors.accentInk)
                    } else {
                        Text("Manage billing")
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.OpenInNew,
                            contentDescription = null,
                            modifier = Modifier
                                .padding(start = 6.dp)
                                .size(15.dp),
                        )
                    }
                }
            }
        }

        // Appearance & Organization Brand Theme
        item {
            SettingsCard(title = "Appearance & Org Brand Theme") {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column {
                        Text("Obsidian Dark Mode", style = MaterialTheme.typography.bodyMedium, color = colors.ink)
                        Text("#0B0C0E dark / #F7F8FA daylight", style = MaterialTheme.typography.bodySmall, color = colors.muted)
                    }
                    Switch(checked = state.darkTheme, onCheckedChange = { viewModel.setDarkTheme(it) })
                }

                HorizontalDivider(color = colors.hairline)

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Apply Org Brand Accent", style = MaterialTheme.typography.bodyMedium, color = colors.ink)
                    Switch(checked = state.applyOrgBrandTheme, onCheckedChange = { viewModel.toggleApplyOrgBrandTheme(it) })
                }

                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    accentSwatches.forEach { hex ->
                        val c = parseHexColorOrNull(hex) ?: Color.White
                        Box(
                            modifier = Modifier
                                .size(30.dp)
                                .clip(CircleShape)
                                .background(c)
                                .border(2.dp, colors.hairlineStrong, CircleShape)
                                .clickable {
                                    accentHexInput = hex
                                    viewModel.saveOrgBrandAccent(hex)
                                },
                        )
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedTextField(
                        value = accentHexInput,
                        onValueChange = { accentHexInput = it },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                        shape = RoundedCornerShape(10.dp),
                    )
                    OutlinedButton(onClick = { viewModel.saveOrgBrandAccent(accentHexInput) }) {
                        Text("Apply")
                    }
                    TextButton(onClick = { viewModel.resetOrgBrandTheme() }) {
                        Text("Reset", color = colors.muted)
                    }
                }
            }
        }

        // Zero-Knowledge Vault (Android Keystore)
        item {
            SettingsCard(title = "Zero-Knowledge Vault") {
                Text(
                    text = "Secrets are sealed in Android Keystore AES256-GCM and never written to logs or chat transcripts.",
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.muted,
                )
                OutlinedTextField(
                    value = secretKeyInput,
                    onValueChange = { secretKeyInput = it },
                    singleLine = true,
                    placeholder = { Text("KEY_NAME (e.g. STRIPE_API_KEY)", color = colors.muted) },
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                )
                OutlinedTextField(
                    value = secretValInput,
                    onValueChange = { secretValInput = it },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    placeholder = { Text("Secret value", color = colors.muted) },
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                )
                Button(
                    onClick = {
                        viewModel.saveVaultSecret(secretKeyInput, secretValInput)
                        secretKeyInput = ""
                        secretValInput = ""
                    },
                    enabled = secretKeyInput.isNotBlank() && secretValInput.isNotBlank(),
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = colors.accent, contentColor = colors.accentInk),
                ) {
                    Text("Seal Secret in Keystore")
                }

                state.vaultSecrets.forEach { secret ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(colors.surface2)
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(secret.key, style = MaterialTheme.typography.labelMedium.copy(fontFamily = FontFamily.Monospace), color = colors.ink)
                            Text("••••••••••••", style = MaterialTheme.typography.labelSmall, color = colors.muted)
                        }
                        IconButton(onClick = { viewModel.deleteVaultSecret(secret.key) }) {
                            Icon(Icons.Rounded.Delete, contentDescription = "Delete secret", tint = colors.dangerInk, modifier = Modifier.size(16.dp))
                        }
                    }
                }
            }
        }

        // Release Info, What's New & Changelog
        item {
            SettingsCard(title = "About & Releases") {
                Text(
                    text = "Eigna Bots v${WhatsNewStore.CURRENT_APP_VERSION} · Pure Native Kotlin & Jetpack Compose",
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.soft,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(
                        onClick = { viewModel.openWhatsNewManually() },
                        modifier = Modifier.weight(1f),
                        shape = RoundedCornerShape(10.dp),
                    ) {
                        Text("What's New")
                    }
                    OutlinedButton(
                        onClick = { viewModel.setShowChangelogDialog(true) },
                        modifier = Modifier.weight(1f),
                        shape = RoundedCornerShape(10.dp),
                    ) {
                        Text("Changelog")
                    }
                }
                OutlinedButton(
                    onClick = { viewModel.signOut() },
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("Sign out", color = colors.dangerInk)
                }
            }
        }
    }

    if (state.showChangelogDialog) {
        ReleaseChangelogDialog(onDismiss = { viewModel.setShowChangelogDialog(false) })
    }
}

@Composable
private fun SettingsCard(
    title: String,
    content: @Composable () -> Unit,
) {
    val colors = LocalEignaColors.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(colors.surface1)
            .border(1.dp, colors.hairline, RoundedCornerShape(16.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(title, style = MaterialTheme.typography.titleMedium, color = colors.ink)
        content()
    }
}

@Composable
private fun ReleaseChangelogDialog(onDismiss: () -> Unit) {
    val colors = LocalEignaColors.current
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Release Changelog") },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                WhatsNewStore.RELEASE_CHANGELOG.forEach { entry ->
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("v${entry.version}", style = MaterialTheme.typography.titleMedium, color = colors.ink)
                            StatusPill(
                                text = if (entry.kind == ReleaseKind.FEATURE) "Feature" else "Fix",
                                background = if (entry.kind == ReleaseKind.FEATURE) colors.infoBg else colors.surface2,
                                foreground = if (entry.kind == ReleaseKind.FEATURE) colors.infoInk else colors.muted,
                            )
                            Text(entry.date, style = MaterialTheme.typography.labelSmall, color = colors.muted)
                        }
                        Text(entry.title, style = MaterialTheme.typography.labelMedium, color = colors.soft)
                        entry.bullets.forEach { bullet ->
                            Text("• $bullet", style = MaterialTheme.typography.bodySmall, color = colors.muted)
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(onClick = onDismiss) { Text("Close") }
        },
    )
}
