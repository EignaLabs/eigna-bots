package ai.eigna.bots.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ai.eigna.bots.core.EignaModelItem
import ai.eigna.bots.core.EignaUiState
import ai.eigna.bots.core.ModelHardwareTelemetry
import ai.eigna.bots.ui.components.EignaMark
import ai.eigna.bots.ui.components.StatusPill
import ai.eigna.bots.ui.theme.LocalEignaColors

@Composable
fun ModelsScreen(
    state: EignaUiState,
    onSwitchOrg: (String) -> Unit = {},
    onCreateBotForModel: (EignaModelItem) -> Unit,
) {
    val colors = LocalEignaColors.current
    val baseModels = state.models.filter { it.tier == "base" }
    val orgSpecialists = state.models.filterNot { it.tier == "base" }
    var orgMenuExpanded by remember { mutableStateOf(false) }
    val account = state.account

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.canvas),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Models", style = MaterialTheme.typography.headlineMedium, color = colors.ink)
                    if (account != null) {
                        Box {
                            Row(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(999.dp))
                                    .background(colors.surface1)
                                    .border(1.dp, colors.hairline, RoundedCornerShape(999.dp))
                                    .clickable { orgMenuExpanded = true }
                                    .padding(horizontal = 10.dp, vertical = 5.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Text(account.orgName, style = MaterialTheme.typography.labelMedium, color = colors.ink)
                                if (account.memberships.size > 1) {
                                    Icon(
                                        imageVector = Icons.Rounded.KeyboardArrowDown,
                                        contentDescription = "Switch organization",
                                        tint = colors.muted,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            }
                            DropdownMenu(
                                expanded = orgMenuExpanded,
                                onDismissRequest = { orgMenuExpanded = false },
                                modifier = Modifier.background(colors.surface2),
                            ) {
                                account.memberships.forEach { membership ->
                                    DropdownMenuItem(
                                        text = {
                                            Text(
                                                text = membership.orgDisplayName.ifBlank { membership.orgSlug },
                                                color = colors.ink,
                                            )
                                        },
                                        onClick = {
                                            orgMenuExpanded = false
                                            onSwitchOrg(membership.orgSlug)
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
                Text(
                    text = "Eigna Base and your organization's dedicated own-weight specialist models.",
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.muted,
                )
            }
        }

        if (baseModels.isNotEmpty()) {
            item {
                Text("EIGNA BASE", style = MaterialTheme.typography.labelSmall, color = colors.muted)
            }
            items(baseModels, key = { it.id }) { model ->
                ModelCard(model = model, onCreateBot = { onCreateBotForModel(model) })
            }
        }

        if (orgSpecialists.isNotEmpty()) {
            item {
                Text(
                    text = "ORGANIZATION SPECIALISTS",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.muted,
                    modifier = Modifier.padding(top = 6.dp),
                )
            }
            items(orgSpecialists, key = { it.id }) { model ->
                ModelCard(model = model, onCreateBot = { onCreateBotForModel(model) })
            }
        }
    }
}

@Composable
private fun NcmMetallicBadge() {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(999.dp))
            .background(
                Brush.linearGradient(
                    colors = listOf(
                        Color(0xFFF0E6FF),
                        Color(0xFF9B7BFF),
                        Color(0xFF3A1D7A),
                    ),
                ),
            )
            .border(
                width = 1.dp,
                brush = Brush.horizontalGradient(
                    colors = listOf(
                        Color(0xFFE6EEF9),
                        Color(0xFFC8B2FF),
                        Color(0xFF5EA8FF),
                    ),
                ),
                shape = RoundedCornerShape(999.dp),
            )
            .padding(horizontal = 8.dp, vertical = 2.dp),
    ) {
        Text(
            text = "✦ NCM",
            color = Color(0xFFFDFBFF),
            fontSize = 10.sp,
            fontWeight = FontWeight.Bold,
            letterSpacing = 0.4.sp,
        )
    }
}

@Composable
private fun ModelCard(
    model: EignaModelItem,
    onCreateBot: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val statusColors = when (model.status.lowercase()) {
        "ready" -> colors.okBg to colors.okInk
        "warming" -> colors.warnBg to colors.warnInk
        else -> colors.surface2 to colors.muted
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(colors.surface1)
            .border(1.dp, colors.hairline, RoundedCornerShape(16.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            EignaMark(height = 28.dp, tint = colors.ink)
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(model.name, style = MaterialTheme.typography.titleMedium, color = colors.ink)
                    if (model.isNcmModel) {
                        NcmMetallicBadge()
                    }
                }
                Text(
                    text = "${model.kind} · ${model.version}",
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.muted,
                )
            }
            StatusPill(
                text = model.status.replaceFirstChar { it.uppercase() },
                background = statusColors.first,
                foreground = statusColors.second,
            )
        }

        if (!model.protocolUri.isNullOrBlank()) {
            Text(
                text = model.protocolUri,
                style = MaterialTheme.typography.labelSmall,
                color = colors.infoInk,
            )
        }

        if (model.hardware != null) {
            ModelHardwareStrip(hw = model.hardware)
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                StatusPill(
                    text = if (model.tier == "base") "Eigna Base" else "Dedicated Weights",
                    background = colors.surface2,
                    foreground = colors.soft,
                )
                if (model.supportsVoice) {
                    StatusPill(text = "Duplex Voice", background = colors.infoBg, foreground = colors.infoInk)
                }
            }
            Button(
                onClick = onCreateBot,
                shape = RoundedCornerShape(10.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = colors.accent,
                    contentColor = colors.accentInk,
                ),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
            ) {
                Text("Create Bot", style = MaterialTheme.typography.labelMedium)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ModelHardwareStrip(hw: ModelHardwareTelemetry) {
    val colors = LocalEignaColors.current
    val ratio = hw.vramUsageRatio
    val barColor = when {
        ratio != null && ratio >= 0.90f -> Color(0xFFEF4444)
        ratio != null && ratio >= 0.70f -> Color(0xFFF59E0B)
        else -> Color(0xFF22C55E)
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .background(colors.surface2)
            .border(1.dp, colors.hairline, RoundedCornerShape(10.dp))
            .padding(horizontal = 12.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                text = hw.gpuName,
                style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Medium),
                color = colors.ink,
            )
            if (hw.machineId.isNotBlank()) {
                Text(
                    text = hw.machineId,
                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                    color = colors.muted,
                    modifier = Modifier
                        .clip(RoundedCornerShape(5.dp))
                        .background(colors.surface1)
                        .border(1.dp, colors.hairline, RoundedCornerShape(5.dp))
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                )
            }
            Text(
                text = hw.precisionBadge,
                style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                color = colors.infoInk,
                modifier = Modifier
                    .clip(CircleShape)
                    .background(colors.infoBg)
                    .padding(horizontal = 8.dp, vertical = 2.dp),
            )
        }

        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "VRAM",
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Medium),
                    color = colors.soft,
                )
                Text(
                    text = hw.vramReadout,
                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                    color = colors.muted,
                )
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(6.dp)
                    .clip(CircleShape)
                    .background(colors.hairline),
            ) {
                if (ratio != null) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(ratio)
                            .fillMaxHeight()
                            .clip(CircleShape)
                            .background(barColor),
                    )
                }
            }
        }
    }
}
