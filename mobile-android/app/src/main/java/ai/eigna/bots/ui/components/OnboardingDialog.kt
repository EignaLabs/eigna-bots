package ai.eigna.bots.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Cloud
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material.icons.rounded.Language
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import ai.eigna.bots.core.AppLanguage
import ai.eigna.bots.core.I18n
import ai.eigna.bots.core.MobileRuntimeChoice
import ai.eigna.bots.core.OnboardingFlowState
import ai.eigna.bots.ui.theme.LocalEignaColors

/**
 * Dedicated 3-step Mobile-native Eigna Bots Onboarding dialog:
 * Step 1: Language -> Step 2: Cloud Bots or Tailscale Computer Bridge -> Step 3: Ready.
 */
@Composable
fun OnboardingDialog(
    language: AppLanguage,
    flow: OnboardingFlowState,
    onSelectLanguage: (AppLanguage) -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
    onSelectRuntime: (MobileRuntimeChoice) -> Unit,
    onUpdateComputerDraft: (name: String, hostPort: String, token: String) -> Unit,
    onTestAndPairComputer: () -> Unit,
    onToggleBiometric: (Boolean) -> Unit,
    onToggleNotifications: (Boolean) -> Unit,
    onComplete: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val step = flow.step.coerceIn(0, OnboardingFlowState.TOTAL_STEPS - 1)
    fun tr(key: String, args: Map<String, String> = emptyMap()): String = I18n.t(language, key, args)

    Dialog(
        onDismissRequest = { /* Guided walkthrough: use Skip or Complete */ },
        properties = DialogProperties(
            usePlatformDefaultWidth = false,
            dismissOnBackPress = false,
            dismissOnClickOutside = false,
        ),
    ) {
        Surface(
            modifier = Modifier.fillMaxSize(),
            color = colors.canvas,
        ) {
            Column(modifier = Modifier.fillMaxSize()) {
                // Progress header
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        StatusPill(
                            text = tr(
                                "onboarding.stepProgress",
                                mapOf(
                                    "step" to "${step + 1}",
                                    "total" to "${OnboardingFlowState.TOTAL_STEPS}",
                                ),
                            ),
                            background = colors.surface1,
                            foreground = colors.soft,
                        )
                        TextButton(onClick = onComplete) {
                            Text(tr("common.skipForNow"), color = colors.muted)
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        repeat(OnboardingFlowState.TOTAL_STEPS) { idx ->
                            Box(
                                modifier = Modifier
                                    .weight(1f)
                                    .height(4.dp)
                                    .clip(RoundedCornerShape(999.dp))
                                    .background(if (idx <= step) colors.accent else colors.surface2),
                            )
                        }
                    }
                }

                // Step content
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 18.dp, vertical = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    when (step) {
                        0 -> Step1LanguageContent(
                            language = language,
                            onSelectLanguage = onSelectLanguage,
                        )
                        1 -> Step2MobileRuntimeContent(
                            flow = flow,
                            onSelectRuntime = onSelectRuntime,
                            onUpdateComputerDraft = onUpdateComputerDraft,
                            onTestAndPairComputer = onTestAndPairComputer,
                            onSkipToReady = {
                                onSelectRuntime(MobileRuntimeChoice.CLOUD)
                                onNext()
                            },
                        )
                        else -> Step3ReadyContent(
                            flow = flow,
                            onToggleBiometric = onToggleBiometric,
                            onToggleNotifications = onToggleNotifications,
                        )
                    }
                    Spacer(modifier = Modifier.height(12.dp))
                }

                // Footer navigation
                HorizontalDivider(color = colors.hairline)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(colors.surface1)
                        .padding(horizontal = 18.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (step > 0) {
                        OutlinedButton(
                            onClick = onPrev,
                            shape = RoundedCornerShape(999.dp),
                        ) {
                            Text(tr("common.back"), color = colors.ink)
                        }
                    } else {
                        Spacer(modifier = Modifier.size(1.dp))
                    }

                    if (step + 1 < OnboardingFlowState.TOTAL_STEPS) {
                        Button(
                            onClick = onNext,
                            shape = RoundedCornerShape(999.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = colors.accent,
                                contentColor = colors.accentInk,
                            ),
                        ) {
                            Text(tr("common.continue"))
                        }
                    } else {
                        Button(
                            onClick = onComplete,
                            shape = RoundedCornerShape(999.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = colors.accent,
                                contentColor = colors.accentInk,
                            ),
                        ) {
                            Text("Open My Bots")
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Step1LanguageContent(
    language: AppLanguage,
    onSelectLanguage: (AppLanguage) -> Unit,
) {
    val colors = LocalEignaColors.current
    Row(
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Rounded.Language, contentDescription = null, tint = colors.infoInk, modifier = Modifier.size(16.dp))
        Text(I18n.t(language, "onboarding.step1.badge"), style = MaterialTheme.typography.labelMedium, color = colors.infoInk)
    }
    Text(I18n.t(language, "onboarding.step1.title"), style = MaterialTheme.typography.headlineSmall, color = colors.ink)
    Text(I18n.t(language, "onboarding.step1.subtitle"), style = MaterialTheme.typography.bodyMedium, color = colors.muted)

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        AppLanguage.entries.forEach { option ->
            val selected = language == option
            val descKey = when (option) {
                AppLanguage.EN -> "onboarding.step1.enDesc"
                AppLanguage.ES -> "onboarding.step1.esDesc"
                AppLanguage.DE -> "onboarding.step1.deDesc"
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.surface1)
                    .border(
                        width = if (selected) 1.5.dp else 1.dp,
                        color = if (selected) colors.accent else colors.hairline,
                        shape = RoundedCornerShape(16.dp),
                    )
                    .clickable { onSelectLanguage(option) }
                    .padding(14.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(38.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(if (selected) colors.accent else colors.surface2),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = option.shortBadge,
                        style = MaterialTheme.typography.labelMedium.copy(fontFamily = FontFamily.Monospace),
                        color = if (selected) colors.accentInk else colors.ink,
                    )
                }
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(option.nativeName, style = MaterialTheme.typography.titleMedium, color = colors.ink)
                    Text(I18n.t(language, descKey), style = MaterialTheme.typography.bodySmall, color = colors.muted)
                }
                Icon(
                    imageVector = if (selected) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked,
                    contentDescription = null,
                    tint = if (selected) colors.accent else colors.muted,
                )
            }
        }
    }
}

@Composable
private fun Step2MobileRuntimeContent(
    flow: OnboardingFlowState,
    onSelectRuntime: (MobileRuntimeChoice) -> Unit,
    onUpdateComputerDraft: (String, String, String) -> Unit,
    onTestAndPairComputer: () -> Unit,
    onSkipToReady: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val isCloud = flow.selectedRuntime == MobileRuntimeChoice.CLOUD
    val isComputer = flow.selectedRuntime == MobileRuntimeChoice.COMPUTER

    Text("MOBILE RUNTIME", style = MaterialTheme.typography.labelMedium, color = colors.infoInk)
    Text("How your Bots run on Mobile", style = MaterialTheme.typography.headlineSmall, color = colors.ink)
    Text(
        "Run always-on Eigna Cloud Bots or connect directly to your Mac or Windows computer over Tailscale.",
        style = MaterialTheme.typography.bodyMedium,
        color = colors.muted,
    )

    // Option 1: Eigna Cloud Bots
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(colors.surface1)
            .border(
                width = if (isCloud) 1.5.dp else 1.dp,
                color = if (isCloud) colors.accent else colors.hairline,
                shape = RoundedCornerShape(16.dp),
            )
            .clickable { onSelectRuntime(MobileRuntimeChoice.CLOUD) }
            .padding(14.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Box(
            modifier = Modifier
                .size(38.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(if (isCloud) colors.accent else colors.surface2),
            contentAlignment = Alignment.Center,
        ) {
            Icon(Icons.Rounded.Cloud, contentDescription = null, tint = if (isCloud) colors.accentInk else colors.ink)
        }
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("Eigna Cloud Bots", style = MaterialTheme.typography.titleMedium, color = colors.ink)
                StatusPill("Ready", background = colors.okBg, foreground = colors.okInk)
            }
            Text(
                "24/7 always-on Cloud Bots and isolated microVMs on your account. Ready right away.",
                style = MaterialTheme.typography.bodySmall,
                color = colors.muted,
            )
        }
        Icon(
            imageVector = if (isCloud) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked,
            contentDescription = null,
            tint = if (isCloud) colors.accent else colors.muted,
        )
    }

    // Option 2: Connect to Your Computer (Tailscale / Direct)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(colors.surface1)
            .border(
                width = if (isComputer) 1.5.dp else 1.dp,
                color = if (isComputer) colors.accent else colors.hairline,
                shape = RoundedCornerShape(16.dp),
            )
            .clickable { onSelectRuntime(MobileRuntimeChoice.COMPUTER) }
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.Top,
        ) {
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(if (isComputer) colors.accent else colors.surface2),
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.Rounded.Computer, contentDescription = null, tint = if (isComputer) colors.accentInk else colors.ink)
            }
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("Connect to Your Computer", style = MaterialTheme.typography.titleMedium, color = colors.ink)
                Text(
                    "Direct Tailscale or LAN connection to your Mac or Windows running Eigna Bots to view and control local Bots.",
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.muted,
                )
            }
            Icon(
                imageVector = if (isComputer) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked,
                contentDescription = null,
                tint = if (isComputer) colors.accent else colors.muted,
            )
        }

        if (isComputer) {
            HorizontalDivider(color = colors.hairline)
            OutlinedTextField(
                value = flow.computerNameDraft,
                onValueChange = { onUpdateComputerDraft(it, flow.computerHostPortDraft, flow.computerTokenDraft) },
                label = { Text("Computer Name (e.g. MacBook Pro)") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = flow.computerHostPortDraft,
                onValueChange = { onUpdateComputerDraft(flow.computerNameDraft, it, flow.computerTokenDraft) },
                label = { Text("Tailscale Host:Port (e.g. 100.64.0.10:17945)") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = flow.computerTokenDraft,
                onValueChange = { onUpdateComputerDraft(flow.computerNameDraft, flow.computerHostPortDraft, it) },
                label = { Text("256-bit ACP Token") },
                singleLine = true,
                visualTransformation = PasswordVisualTransformation(),
                modifier = Modifier.fillMaxWidth(),
            )
            flow.computerTestStatus?.let { status ->
                Text(
                    text = status,
                    style = MaterialTheme.typography.bodySmall,
                    color = if (status.startsWith("Connected")) colors.okInk else colors.warnInk,
                )
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Button(
                    onClick = onTestAndPairComputer,
                    shape = RoundedCornerShape(999.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = colors.accent,
                        contentColor = colors.accentInk,
                    ),
                ) {
                    Text("Test & Pair")
                }
                TextButton(onClick = onSkipToReady) {
                    Text("Skip for now · Use Cloud Bots", color = colors.muted)
                }
            }
        }
    }
}

@Composable
private fun Step3ReadyContent(
    flow: OnboardingFlowState,
    onToggleBiometric: (Boolean) -> Unit,
    onToggleNotifications: (Boolean) -> Unit,
) {
    val colors = LocalEignaColors.current
    StatusPill("Ready", background = colors.okBg, foreground = colors.okInk)
    Text("You are ready to go", style = MaterialTheme.typography.headlineSmall, color = colors.ink)
    Text(
        "Your personal Bots follow you across every organization and stay protected with zero-knowledge sync.",
        style = MaterialTheme.typography.bodyMedium,
        color = colors.muted,
    )

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(colors.surface1)
            .border(1.dp, colors.hairline, RoundedCornerShape(14.dp))
            .padding(14.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text("Biometric Lock", style = MaterialTheme.typography.titleSmall, color = colors.ink)
            Text("Protect your Keystore vault and Needs you approvals.", style = MaterialTheme.typography.bodySmall, color = colors.muted)
        }
        Switch(checked = flow.biometricLockEnabled, onCheckedChange = onToggleBiometric)
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(colors.surface1)
            .border(1.dp, colors.hairline, RoundedCornerShape(14.dp))
            .padding(14.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text("Needs You & Routine Alerts", style = MaterialTheme.typography.titleSmall, color = colors.ink)
            Text("Get notified when a Bot requests approval or finishes a 24/7 Cloud Routine.", style = MaterialTheme.typography.bodySmall, color = colors.muted)
        }
        Switch(checked = flow.notificationsEnabled, onCheckedChange = onToggleNotifications)
    }
}
