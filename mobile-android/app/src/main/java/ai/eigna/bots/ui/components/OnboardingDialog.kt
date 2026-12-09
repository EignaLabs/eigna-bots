package ai.eigna.bots.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Code
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material.icons.rounded.DesignServices
import androidx.compose.material.icons.rounded.Language
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.material.icons.rounded.RocketLaunch
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import ai.eigna.bots.core.AppLanguage
import ai.eigna.bots.core.I18n
import ai.eigna.bots.core.OnboardingFlowState
import ai.eigna.bots.core.OnboardingFocusItem
import ai.eigna.bots.core.OnboardingHarnessItem
import ai.eigna.bots.core.OnboardingQuickPluginItem
import ai.eigna.bots.ui.theme.LocalEignaColors

/**
 * 5-step Language-First Interactive Eigna Bots Onboarding dialog (lockstep with Desktop & iOS).
 */
@Composable
fun OnboardingDialog(
    language: AppLanguage,
    flow: OnboardingFlowState,
    onSelectLanguage: (AppLanguage) -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
    onToggleEnableHarness: (String) -> Unit,
    onToggleSkipHarness: (String) -> Unit,
    onToggleQuickPlugin: (String) -> Unit,
    onSelectFocus: (String) -> Unit,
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
                        1 -> Step2MeetBotsContent(language = language)
                        2 -> Step3NeedsYouContent(language = language)
                        3 -> Step4HarnessesContent(
                            language = language,
                            flow = flow,
                            onToggleEnableHarness = onToggleEnableHarness,
                            onToggleSkipHarness = onToggleSkipHarness,
                            onToggleQuickPlugin = onToggleQuickPlugin,
                        )
                        else -> Step5FocusContent(
                            language = language,
                            selectedFocus = flow.selectedFocus,
                            onSelectFocus = onSelectFocus,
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
                            Text(tr("onboarding.step5.startCta"))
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
private fun Step2MeetBotsContent(language: AppLanguage) {
    val colors = LocalEignaColors.current
    Text(I18n.t(language, "onboarding.step2.badge"), style = MaterialTheme.typography.labelMedium, color = colors.infoInk)
    Text(I18n.t(language, "onboarding.step2.title"), style = MaterialTheme.typography.headlineSmall, color = colors.ink)
    Text(I18n.t(language, "onboarding.step2.subtitle"), style = MaterialTheme.typography.bodyMedium, color = colors.muted)

    OnboardingPointCard(
        icon = Icons.Rounded.Computer,
        title = I18n.t(language, "onboarding.step2.point1Title"),
        body = I18n.t(language, "onboarding.step2.point1Body"),
    )
    OnboardingPointCard(
        icon = Icons.Rounded.AutoAwesome,
        title = I18n.t(language, "onboarding.step2.point2Title"),
        body = I18n.t(language, "onboarding.step2.point2Body"),
    )
    OnboardingPointCard(
        icon = Icons.Rounded.Lock,
        title = I18n.t(language, "onboarding.step2.point3Title"),
        body = I18n.t(language, "onboarding.step2.point3Body"),
    )
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(colors.surface2)
            .border(1.dp, colors.hairline, RoundedCornerShape(12.dp))
            .padding(horizontal = 12.dp, vertical = 10.dp),
    ) {
        Text(
            text = I18n.t(language, "onboarding.step2.vmTopologyNote"),
            style = MaterialTheme.typography.bodySmall,
            color = colors.soft,
        )
    }
}

@Composable
private fun OnboardingPointCard(
    icon: ImageVector,
    title: String,
    body: String,
) {
    val colors = LocalEignaColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(colors.surface1)
            .border(1.dp, colors.hairline, RoundedCornerShape(14.dp))
            .padding(14.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Box(
            modifier = Modifier
                .size(34.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(colors.surface2),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, tint = colors.ink, modifier = Modifier.size(18.dp))
        }
        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(title, style = MaterialTheme.typography.titleSmall, color = colors.ink)
            Text(body, style = MaterialTheme.typography.bodySmall, color = colors.muted)
        }
    }
}

@Composable
private fun Step3NeedsYouContent(language: AppLanguage) {
    val colors = LocalEignaColors.current
    StatusPill(
        text = I18n.t(language, "onboarding.step3.badge"),
        background = colors.warnBg,
        foreground = colors.warnInk,
    )
    Text(I18n.t(language, "onboarding.step3.title"), style = MaterialTheme.typography.headlineSmall, color = colors.ink)
    Text(I18n.t(language, "onboarding.step3.subtitle"), style = MaterialTheme.typography.bodyMedium, color = colors.muted)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(colors.surface1)
            .border(1.dp, colors.warnInk.copy(alpha = 0.6f), RoundedCornerShape(16.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(8.dp)
                        .clip(CircleShape)
                        .background(colors.warnInk),
                )
                Text(
                    I18n.t(language, "onboarding.step3.exampleHeader"),
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.warnInk,
                )
            }
            StatusPill(
                text = I18n.t(language, "nav.needsYou"),
                background = colors.warnBg,
                foreground = colors.warnInk,
            )
        }
        Text(I18n.t(language, "onboarding.step3.exampleTitle"), style = MaterialTheme.typography.titleMedium, color = colors.ink)
        Text(I18n.t(language, "onboarding.step3.exampleDetail"), style = MaterialTheme.typography.bodySmall, color = colors.muted)
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(999.dp))
                    .background(colors.accent)
                    .padding(horizontal = 14.dp, vertical = 7.dp),
            ) {
                Text(I18n.t(language, "common.approve"), style = MaterialTheme.typography.labelMedium, color = colors.accentInk)
            }
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(999.dp))
                    .background(colors.surface2)
                    .padding(horizontal = 14.dp, vertical = 7.dp),
            ) {
                Text(I18n.t(language, "common.hold"), style = MaterialTheme.typography.labelMedium, color = colors.muted)
            }
        }
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(colors.surface1)
            .border(1.dp, colors.hairline, RoundedCornerShape(12.dp))
            .padding(12.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Rounded.Lock, contentDescription = null, tint = colors.okInk, modifier = Modifier.size(16.dp))
        Text(I18n.t(language, "onboarding.step3.guardNote"), style = MaterialTheme.typography.bodySmall, color = colors.muted)
    }
}

@Composable
private fun Step4HarnessesContent(
    language: AppLanguage,
    flow: OnboardingFlowState,
    onToggleEnableHarness: (String) -> Unit,
    onToggleSkipHarness: (String) -> Unit,
    onToggleQuickPlugin: (String) -> Unit,
) {
    val colors = LocalEignaColors.current
    Text(I18n.t(language, "onboarding.step4.badge"), style = MaterialTheme.typography.labelMedium, color = colors.infoInk)
    Text(I18n.t(language, "onboarding.step4.title"), style = MaterialTheme.typography.headlineSmall, color = colors.ink)
    Text(I18n.t(language, "onboarding.step4.subtitle"), style = MaterialTheme.typography.bodySmall, color = colors.muted)

    Text(
        I18n.t(language, "onboarding.step4.harnessesHeading").uppercase(),
        style = MaterialTheme.typography.labelSmall,
        color = colors.muted,
    )

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        OnboardingHarnessItem.ALL.forEach { harness ->
            val enabled = flow.enabledHarnesses.contains(harness.id)
            val skipped = flow.skippedHarnesses.contains(harness.id)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(colors.surface1)
                    .border(
                        width = 1.dp,
                        color = if (enabled) colors.okInk else colors.hairline,
                        shape = RoundedCornerShape(12.dp),
                    )
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(harness.name, style = MaterialTheme.typography.bodyMedium, color = colors.ink)
                    if (enabled) {
                        Text(I18n.t(language, "common.enabled"), style = MaterialTheme.typography.labelSmall, color = colors.okInk)
                    } else if (skipped) {
                        Text(I18n.t(language, "onboarding.step4.skipped"), style = MaterialTheme.typography.labelSmall, color = colors.muted)
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (!enabled) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(999.dp))
                                .background(colors.surface2)
                                .clickable { onToggleSkipHarness(harness.id) }
                                .padding(horizontal = 10.dp, vertical = 6.dp),
                        ) {
                            Text(I18n.t(language, "common.skip"), style = MaterialTheme.typography.labelSmall, color = colors.muted)
                        }
                    }
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(999.dp))
                            .background(if (enabled) colors.surface2 else colors.accent)
                            .clickable { onToggleEnableHarness(harness.id) }
                            .padding(horizontal = 12.dp, vertical = 6.dp),
                    ) {
                        Text(
                            text = if (enabled) I18n.t(language, "common.remove") else I18n.t(language, "common.enable"),
                            style = MaterialTheme.typography.labelSmall,
                            color = if (enabled) colors.ink else colors.accentInk,
                        )
                    }
                }
            }
        }
    }

    HorizontalDivider(color = colors.hairline)

    Text(
        I18n.t(language, "onboarding.step4.pluginsHeading").uppercase(),
        style = MaterialTheme.typography.labelSmall,
        color = colors.muted,
    )
    Text(I18n.t(language, "onboarding.step4.pluginsHint"), style = MaterialTheme.typography.bodySmall, color = colors.muted)

    Row(
        modifier = Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        OnboardingQuickPluginItem.ALL.forEach { item ->
            val selected = flow.pendingPluginSlug == item.slug
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(999.dp))
                    .background(if (selected) colors.accent else colors.surface1)
                    .border(
                        1.dp,
                        if (selected) colors.accent else colors.hairlineStrong,
                        RoundedCornerShape(999.dp),
                    )
                    .clickable { onToggleQuickPlugin(item.slug) }
                    .padding(horizontal = 12.dp, vertical = 7.dp),
            ) {
                Text(
                    text = item.label,
                    style = MaterialTheme.typography.labelMedium,
                    color = if (selected) colors.accentInk else colors.ink,
                )
            }
        }
    }
}

@Composable
private fun Step5FocusContent(
    language: AppLanguage,
    selectedFocus: String?,
    onSelectFocus: (String) -> Unit,
) {
    val colors = LocalEignaColors.current
    Text(I18n.t(language, "onboarding.step5.badge"), style = MaterialTheme.typography.labelMedium, color = colors.okInk)
    Text(I18n.t(language, "onboarding.step5.title"), style = MaterialTheme.typography.headlineSmall, color = colors.ink)
    Text(I18n.t(language, "onboarding.step5.subtitle"), style = MaterialTheme.typography.bodyMedium, color = colors.muted)

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        OnboardingFocusItem.ALL.forEach { card ->
            val selected = selectedFocus == card.id
            val icon = when (card.id) {
                "designer" -> Icons.Rounded.DesignServices
                "founder" -> Icons.Rounded.RocketLaunch
                "developer" -> Icons.Rounded.Code
                else -> Icons.Rounded.AutoAwesome
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(colors.surface1)
                    .border(
                        width = if (selected) 1.5.dp else 1.dp,
                        color = if (selected) colors.accent else colors.hairline,
                        shape = RoundedCornerShape(14.dp),
                    )
                    .clickable { onSelectFocus(card.id) }
                    .padding(14.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(34.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(if (selected) colors.accent else colors.surface2),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        icon,
                        contentDescription = null,
                        tint = if (selected) colors.accentInk else colors.ink,
                        modifier = Modifier.size(18.dp),
                    )
                }
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(I18n.t(language, card.titleKey), style = MaterialTheme.typography.titleSmall, color = colors.ink)
                    Text(I18n.t(language, card.bodyKey), style = MaterialTheme.typography.bodySmall, color = colors.muted)
                }
            }
        }
    }
}
