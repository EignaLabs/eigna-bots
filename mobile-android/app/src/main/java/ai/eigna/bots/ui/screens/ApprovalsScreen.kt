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
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import ai.eigna.bots.core.ApprovalRequestItem
import ai.eigna.bots.core.EignaUiState
import ai.eigna.bots.ui.components.StatusPill
import ai.eigna.bots.ui.theme.LocalEignaColors

@Composable
fun ApprovalsScreen(
    state: EignaUiState,
    onDecide: (id: String, approve: Boolean) -> Unit,
) {
    val colors = LocalEignaColors.current
    val pending = state.approvals.filter { it.status == "pending" }
    val resolved = state.approvals.filterNot { it.status == "pending" }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.canvas),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("Needs You", style = MaterialTheme.typography.headlineMedium, color = colors.ink)
                Text(
                    text = "${pending.size} action(s) waiting for your approval before execution.",
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.muted,
                )
            }
        }

        if (pending.isEmpty()) {
            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(colors.surface1)
                        .border(1.dp, colors.hairline, RoundedCornerShape(16.dp))
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text("All caught up", style = MaterialTheme.typography.titleMedium, color = colors.ink)
                    Text(
                        text = "Sensitive plugin actions, external messages, and pairing confirmations appear here for one-tap review.",
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.muted,
                    )
                }
            }
        } else {
            items(pending, key = { it.id }) { item ->
                ApprovalCard(item = item, onDecide = onDecide)
            }
        }

        if (resolved.isNotEmpty()) {
            item {
                Text(
                    text = "RECENT DECISIONS",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.muted,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }
            items(resolved, key = { it.id }) { item ->
                ApprovalCard(item = item, onDecide = onDecide)
            }
        }
    }
}

@Composable
private fun ApprovalCard(
    item: ApprovalRequestItem,
    onDecide: (id: String, approve: Boolean) -> Unit,
) {
    val colors = LocalEignaColors.current
    val isPending = item.status == "pending"
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(colors.surface1)
            .border(1.dp, if (isPending) colors.hairlineStrong else colors.hairline, RoundedCornerShape(16.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(item.title, style = MaterialTheme.typography.titleMedium, color = colors.ink)
                Text("${item.botName} · ${item.pluginSlug} · ${item.requestedAt}", style = MaterialTheme.typography.labelSmall, color = colors.muted)
            }
            val (bg, fg, label) = when (item.status) {
                "approved" -> Triple(colors.okBg, colors.okInk, "Approved")
                "denied" -> Triple(colors.dangerBg, colors.dangerInk, "Denied")
                else -> if (item.riskLevel == "high") {
                    Triple(colors.dangerBg, colors.dangerInk, "High impact")
                } else {
                    Triple(colors.warnBg, colors.warnInk, "Needs you")
                }
            }
            StatusPill(text = label, background = bg, foreground = fg)
        }

        Text(item.summary, style = MaterialTheme.typography.bodySmall, color = colors.soft)

        // Payload preview
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(10.dp))
                .background(colors.canvas)
                .border(1.dp, colors.hairline, RoundedCornerShape(10.dp))
                .padding(10.dp),
        ) {
            Text(
                text = item.payloadPreview,
                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                color = colors.soft,
            )
        }

        if (isPending) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                OutlinedButton(
                    onClick = { onDecide(item.id, false) },
                    modifier = Modifier.weight(1f),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("Deny", color = colors.dangerInk)
                }
                Button(
                    onClick = { onDecide(item.id, true) },
                    modifier = Modifier.weight(1f),
                    shape = RoundedCornerShape(10.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = colors.accent,
                        contentColor = colors.accentInk,
                    ),
                ) {
                    Text("Approve")
                }
            }
        }
    }
}
