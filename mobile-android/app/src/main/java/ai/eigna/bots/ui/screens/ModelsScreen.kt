package ai.eigna.bots.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import ai.eigna.bots.core.EignaModelItem
import ai.eigna.bots.core.EignaUiState
import ai.eigna.bots.ui.components.EignaMark
import ai.eigna.bots.ui.components.StatusPill
import ai.eigna.bots.ui.theme.LocalEignaColors

@Composable
fun ModelsScreen(
    state: EignaUiState,
    onCreateBotForModel: (EignaModelItem) -> Unit,
) {
    val colors = LocalEignaColors.current
    val baseModels = state.models.filter { it.tier == "base" }
    val orgSpecialists = state.models.filterNot { it.tier == "base" }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.canvas),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("Models", style = MaterialTheme.typography.headlineMedium, color = colors.ink)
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
                Text(model.name, style = MaterialTheme.typography.titleMedium, color = colors.ink)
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
