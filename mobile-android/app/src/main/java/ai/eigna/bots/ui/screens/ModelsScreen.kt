package ai.eigna.bots.ui.screens

import androidx.compose.foundation.Canvas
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
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ai.eigna.bots.core.BaseModelFamily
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
    onSyncWorkspace: () -> Unit = {},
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
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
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
                        IconButton(
                            onClick = onSyncWorkspace,
                            modifier = Modifier
                                .size(34.dp)
                                .clip(RoundedCornerShape(999.dp))
                                .background(colors.accent),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Refresh,
                                contentDescription = "Sync",
                                tint = colors.accentInk,
                                modifier = Modifier.size(16.dp),
                            )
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

        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.surface1)
                    .border(1.dp, colors.hairline, RoundedCornerShape(16.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    StatusPill(
                        text = "Joined Memory · Cross-Harness",
                        background = colors.okBg,
                        foreground = colors.okInk,
                    )
                    Text(
                        text = "~320 tok own weights",
                        style = MaterialTheme.typography.labelSmall,
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.SemiBold,
                        color = colors.okInk,
                    )
                }
                Text(
                    text = "Own Model vs. Massive Context",
                    style = MaterialTheme.typography.titleMedium,
                    color = colors.ink,
                )
                Text(
                    text = "Fresh agents stuff thousands of joined tokens into every turn. Your own trained model bakes knowledge into weights via Fisher WSP + NCM for faster TTFT.",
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

        val resolvedBases = model.resolvedBaseModels
        if (resolvedBases.isNotEmpty()) {
            BaseModelsRow(baseModels = resolvedBases)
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

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun BaseModelsRow(baseModels: List<String>) {
    val colors = LocalEignaColors.current
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = "Base:",
            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Medium),
            color = colors.muted,
        )
        baseModels.forEach { baseName ->
            val family = BaseModelFamily.fromBaseModelName(baseName)
            Row(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(colors.surface2)
                    .border(1.dp, colors.hairline, CircleShape)
                    .padding(horizontal = 8.dp, vertical = 3.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                BaseModelFamilyMark(family = family, size = 12.dp)
                Text(
                    text = baseName,
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Medium),
                    color = colors.ink,
                )
            }
        }
    }
}

@Composable
private fun BaseModelFamilyMark(
    family: BaseModelFamily,
    size: Dp = 12.dp,
) {
    val tint = Color(family.accentArgb)
    Canvas(modifier = Modifier.size(size)) {
        val s = minOf(this.size.width, this.size.height) / 24f
        val stroke = Stroke(width = 1.8f * s, cap = StrokeCap.Round, join = StrokeJoin.Round)
        val thinStroke = Stroke(width = 1.55f * s, cap = StrokeCap.Round, join = StrokeJoin.Round)

        when (family) {
            BaseModelFamily.QWEN -> {
                val outer = Path().apply {
                    moveTo(12f * s, 2.75f * s)
                    lineTo(19.6f * s, 7.15f * s)
                    lineTo(19.6f * s, 15.95f * s)
                    lineTo(12f * s, 20.35f * s)
                    lineTo(4.4f * s, 15.95f * s)
                    lineTo(4.4f * s, 7.15f * s)
                    close()
                }
                drawPath(outer, color = tint, style = stroke)

                val inner = Path().apply {
                    moveTo(12f * s, 6.6f * s)
                    lineTo(16.2f * s, 9.05f * s)
                    lineTo(16.2f * s, 13.95f * s)
                    lineTo(12f * s, 16.4f * s)
                    lineTo(7.8f * s, 13.95f * s)
                    lineTo(7.8f * s, 9.05f * s)
                    close()
                }
                drawPath(inner, color = tint.copy(alpha = 0.24f))
                drawLine(
                    color = tint,
                    start = Offset(13.8f * s, 13.6f * s),
                    end = Offset(18.4f * s, 18.2f * s),
                    strokeWidth = 1.95f * s,
                    cap = StrokeCap.Round,
                )
                drawCircle(color = tint, radius = 2f * s, center = Offset(12f * s, 11.5f * s))
            }

            BaseModelFamily.GEMMA, BaseModelFamily.TIMESFM -> {
                val star = Path().apply {
                    moveTo(12f * s, 2.5f * s)
                    cubicTo(13f * s, 7.4f * s, 16.6f * s, 11f * s, 21.5f * s, 12f * s)
                    cubicTo(16.6f * s, 13f * s, 13f * s, 16.6f * s, 12f * s, 21.5f * s)
                    cubicTo(11f * s, 16.6f * s, 7.4f * s, 13f * s, 2.5f * s, 12f * s)
                    cubicTo(7.4f * s, 11f * s, 11f * s, 7.4f * s, 12f * s, 2.5f * s)
                    close()
                }
                drawPath(star, color = tint.copy(alpha = 0.24f))
                drawPath(star, color = tint, style = stroke)

                val core = Path().apply {
                    moveTo(12f * s, 7.2f * s)
                    lineTo(14.4f * s, 12f * s)
                    lineTo(12f * s, 16.8f * s)
                    lineTo(9.6f * s, 12f * s)
                    close()
                }
                drawPath(core, color = tint)
            }

            BaseModelFamily.DEEPSEEK -> {
                val fin = Path().apply {
                    moveTo(4.5f * s, 14.5f * s)
                    cubicTo(6.2f * s, 9.2f * s, 10.8f * s, 6.5f * s, 16.5f * s, 6.8f * s)
                    cubicTo(15.1f * s, 9.1f * s, 15.2f * s, 11.4f * s, 17.5f * s, 13.2f * s)
                    cubicTo(14.7f * s, 15.8f * s, 10.4f * s, 17.4f * s, 6.2f * s, 16.8f * s)
                    close()
                }
                drawPath(fin, color = tint.copy(alpha = 0.22f))
                drawPath(fin, color = tint, style = stroke)
            }

            BaseModelFamily.KIMI -> {
                val moon = Path().apply {
                    moveTo(13.2f * s, 4.2f * s)
                    cubicTo(7.8f * s, 4.2f * s, 4f * s, 7.7f * s, 4f * s, 12f * s)
                    cubicTo(4f * s, 16.3f * s, 7.8f * s, 19.8f * s, 13.2f * s, 19.8f * s)
                    cubicTo(9.8f * s, 18.4f * s, 7.7f * s, 15.5f * s, 7.7f * s, 12f * s)
                    cubicTo(7.7f * s, 8.5f * s, 9.8f * s, 5.6f * s, 13.2f * s, 4.2f * s)
                    close()
                }
                drawPath(moon, color = tint.copy(alpha = 0.22f))
                drawPath(moon, color = tint, style = stroke)

                val kPath = Path().apply {
                    moveTo(12.6f * s, 7.2f * s)
                    lineTo(12.6f * s, 16.8f * s)
                    moveTo(18.8f * s, 7.2f * s)
                    lineTo(12.9f * s, 12.1f * s)
                    moveTo(14.7f * s, 10.8f * s)
                    lineTo(19.2f * s, 16.8f * s)
                }
                drawPath(kPath, color = tint, style = Stroke(width = 1.9f * s, cap = StrokeCap.Round, join = StrokeJoin.Round))
            }

            BaseModelFamily.ERGO -> {
                val wave = Path().apply {
                    moveTo(4f * s, 13.2f * s)
                    lineTo(8.2f * s, 9.2f * s)
                    lineTo(11.8f * s, 12.6f * s)
                    lineTo(16.2f * s, 7.2f * s)
                    lineTo(20f * s, 10.6f * s)
                }
                drawPath(wave, color = tint, style = stroke)

                val arc = Path().apply {
                    moveTo(5f * s, 17.2f * s)
                    cubicTo(8.2f * s, 19.3f * s, 14.8f * s, 19.3f * s, 19f * s, 16.7f * s)
                }
                drawPath(arc, color = tint, style = stroke)

                val arrow = Path().apply {
                    moveTo(17.2f * s, 16.1f * s)
                    lineTo(19.6f * s, 16.5f * s)
                    lineTo(18.7f * s, 18.8f * s)
                }
                drawPath(arrow, color = tint, style = thinStroke)
            }

            BaseModelFamily.GLM -> {
                val prism = Path().apply {
                    moveTo(12f * s, 3f * s)
                    lineTo(20f * s, 10.5f * s)
                    lineTo(12f * s, 21f * s)
                    lineTo(4f * s, 10.5f * s)
                    close()
                }
                drawPath(prism, color = tint.copy(alpha = 0.2f))
                drawPath(prism, color = tint, style = stroke)

                val facets = Path().apply {
                    moveTo(4f * s, 10.5f * s)
                    lineTo(20f * s, 10.5f * s)
                    moveTo(12f * s, 3f * s)
                    lineTo(8.8f * s, 10.5f * s)
                    lineTo(12f * s, 21f * s)
                    moveTo(12f * s, 3f * s)
                    lineTo(15.2f * s, 10.5f * s)
                    lineTo(12f * s, 21f * s)
                }
                drawPath(facets, color = tint, style = thinStroke)
            }

            BaseModelFamily.MUSE -> {
                val loop = Path().apply {
                    moveTo(5.2f * s, 15.6f * s)
                    cubicTo(3.5f * s, 15.6f * s, 2.8f * s, 13.8f * s, 3.6f * s, 11.4f * s)
                    cubicTo(4.4f * s, 8.9f * s, 6.3f * s, 7.2f * s, 8.1f * s, 7.2f * s)
                    cubicTo(9.8f * s, 7.2f * s, 11f * s, 8.8f * s, 12f * s, 10.6f * s)
                    cubicTo(13f * s, 8.8f * s, 14.2f * s, 7.2f * s, 15.9f * s, 7.2f * s)
                    cubicTo(17.7f * s, 7.2f * s, 19.6f * s, 8.9f * s, 20.4f * s, 11.4f * s)
                    cubicTo(21.2f * s, 13.8f * s, 20.5f * s, 15.6f * s, 18.8f * s, 15.6f * s)
                    cubicTo(17.1f * s, 15.6f * s, 15.7f * s, 14f * s, 14.4f * s, 12f * s)
                    cubicTo(13.6f * s, 10.8f * s, 12.8f * s, 9.6f * s, 12f * s, 8.7f * s)
                    cubicTo(11.2f * s, 9.6f * s, 10.4f * s, 10.8f * s, 9.6f * s, 12f * s)
                    cubicTo(8.3f * s, 14f * s, 6.9f * s, 15.6f * s, 5.2f * s, 15.6f * s)
                    close()
                }
                drawPath(loop, color = tint, style = Stroke(width = 1.9f * s, cap = StrokeCap.Round, join = StrokeJoin.Round))
            }

            BaseModelFamily.MISTRAL -> {
                drawRoundRect(tint, Offset(4f * s, 5f * s), Size(3.5f * s, 14f * s), CornerRadius(0.8f * s))
                drawRoundRect(tint, Offset(16.5f * s, 5f * s), Size(3.5f * s, 14f * s), CornerRadius(0.8f * s))
                drawRoundRect(tint, Offset(7.5f * s, 8.2f * s), Size(3.2f * s, 3.2f * s), CornerRadius(0.6f * s))
                drawRoundRect(tint, Offset(13.3f * s, 8.2f * s), Size(3.2f * s, 3.2f * s), CornerRadius(0.6f * s))
                drawRoundRect(tint, Offset(10.4f * s, 11.4f * s), Size(3.2f * s, 3.6f * s), CornerRadius(0.6f * s))
            }

            BaseModelFamily.NVIDIA -> {
                val eye = Path().apply {
                    moveTo(3.5f * s, 12f * s)
                    cubicTo(5.7f * s, 7.6f * s, 8.8f * s, 5.8f * s, 12.4f * s, 5.8f * s)
                    cubicTo(16.2f * s, 5.8f * s, 19f * s, 7.8f * s, 20.5f * s, 12f * s)
                    cubicTo(18.6f * s, 16.2f * s, 15.8f * s, 18.2f * s, 12.2f * s, 18.2f * s)
                    cubicTo(8.6f * s, 18.2f * s, 5.7f * s, 16.4f * s, 3.5f * s, 12f * s)
                    close()
                }
                drawPath(eye, color = tint, style = stroke)

                val spiral = Path().apply {
                    moveTo(8.4f * s, 12f * s)
                    cubicTo(9.5f * s, 9.8f * s, 11f * s, 8.8f * s, 12.6f * s, 8.8f * s)
                    cubicTo(14.7f * s, 8.8f * s, 16.2f * s, 10.3f * s, 16.2f * s, 12f * s)
                    cubicTo(16.2f * s, 13.8f * s, 14.7f * s, 15.1f * s, 12.8f * s, 15.1f * s)
                    cubicTo(11.4f * s, 15.1f * s, 10.3f * s, 14.1f * s, 10.3f * s, 12.8f * s)
                    cubicTo(10.3f * s, 11.7f * s, 11.2f * s, 11f * s, 12.2f * s, 11f * s)
                }
                drawPath(spiral, color = tint, style = stroke)
            }

            BaseModelFamily.MICROSOFT -> {
                val r = CornerRadius(1.2f * s)
                drawRoundRect(tint, Offset(4f * s, 4f * s), Size(7f * s, 7f * s), r)
                drawRoundRect(tint.copy(alpha = 0.65f), Offset(13f * s, 4f * s), Size(7f * s, 7f * s), r)
                drawRoundRect(tint.copy(alpha = 0.65f), Offset(4f * s, 13f * s), Size(7f * s, 7f * s), r)
                drawRoundRect(tint, Offset(13f * s, 13f * s), Size(7f * s, 7f * s), r)
            }

            BaseModelFamily.GENERIC -> {
                val top = Path().apply {
                    moveTo(12f * s, 4f * s)
                    lineTo(20f * s, 8.5f * s)
                    lineTo(12f * s, 13f * s)
                    lineTo(4f * s, 8.5f * s)
                    close()
                }
                drawPath(top, color = tint.copy(alpha = 0.2f))
                drawPath(top, color = tint, style = stroke)

                val layers = Path().apply {
                    moveTo(4f * s, 12.5f * s)
                    lineTo(12f * s, 17f * s)
                    lineTo(20f * s, 12.5f * s)
                    moveTo(4f * s, 16.2f * s)
                    lineTo(12f * s, 20.5f * s)
                    lineTo(20f * s, 16.2f * s)
                }
                drawPath(layers, color = tint, style = stroke)
            }
        }
    }
}
