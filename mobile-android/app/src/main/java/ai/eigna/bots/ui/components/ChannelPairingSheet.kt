package ai.eigna.bots.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.QrCode2
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import ai.eigna.bots.core.ChannelActionRequest
import ai.eigna.bots.core.ChannelPairingUiState
import ai.eigna.bots.core.ChannelState
import ai.eigna.bots.ui.theme.LocalEignaColors
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import com.google.zxing.qrcode.decoder.ErrorCorrectionLevel
import kotlinx.coroutines.delay

/**
 * Pure-JVM QR matrix encoder backed by ZXing core (Apache-2.0, zero camera deps).
 * Returns a square matrix of dark module booleans (without quiet zone; the Compose canvas adds
 * a crisp 4-module white quiet zone around the modules for reliable scanning).
 */
fun encodeQrMatrix(payload: String): List<BooleanArray>? {
    val trimmed = payload.trim()
    if (trimmed.isEmpty()) return null
    return runCatching {
        val hints = mapOf(
            EncodeHintType.ERROR_CORRECTION to ErrorCorrectionLevel.M,
            EncodeHintType.MARGIN to 0,
            EncodeHintType.CHARACTER_SET to "UTF-8",
        )
        val bitMatrix = QRCodeWriter().encode(trimmed, BarcodeFormat.QR_CODE, 0, 0, hints)
        List(bitMatrix.height) { y ->
            BooleanArray(bitMatrix.width) { x -> bitMatrix.get(x, y) }
        }
    }.getOrNull()
}

@Composable
fun NativeQrCodeBox(
    payload: String,
    modifier: Modifier = Modifier,
) {
    val matrix = remember(payload) { encodeQrMatrix(payload) }
    val colors = LocalEignaColors.current
    if (matrix == null || matrix.isEmpty()) {
        Box(
            modifier = modifier
                .size(212.dp)
                .clip(RoundedCornerShape(14.dp))
                .background(colors.surface2)
                .border(1.dp, colors.hairline, RoundedCornerShape(14.dp)),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Rounded.QrCode2,
                contentDescription = "QR unavailable",
                tint = colors.muted,
                modifier = Modifier.size(40.dp),
            )
        }
        return
    }

    Box(
        modifier = modifier
            .size(220.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(Color.White)
            .border(1.dp, colors.hairlineStrong, RoundedCornerShape(16.dp))
            .padding(14.dp),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.size(192.dp)) {
            val rows = matrix.size
            val cols = matrix.first().size
            val quiet = 2
            val cellW = size.width / (cols + quiet * 2)
            val cellH = size.height / (rows + quiet * 2)
            drawRect(color = Color.White, size = size)
            val dark = Color(0xFF0A0A0A)
            for (y in 0 until rows) {
                val row = matrix[y]
                for (x in 0 until cols) {
                    if (row[x]) {
                        drawRect(
                            color = dark,
                            topLeft = Offset((x + quiet) * cellW, (y + quiet) * cellH),
                            size = Size(cellW + 0.35f, cellH + 0.35f),
                        )
                    }
                }
            }
        }
    }
}

/**
 * OpenClaw-style Native QR Channel Pairing modal sheet for WhatsApp, Signal, and Telegram.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChannelPairingSheet(
    pairing: ChannelPairingUiState,
    botName: String,
    onDismiss: () -> Unit,
    onSelectChannel: (String) -> Unit,
    onRefreshChannels: () -> Unit,
    onStartPair: (channel: String, forceRefresh: Boolean) -> Unit,
    onAction: (channel: String, request: ChannelActionRequest) -> Unit,
) {
    val colors = LocalEignaColors.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val selected = pairing.selectedChannel
    val current = pairing.channels.firstOrNull { it.channel.equals(selected, ignoreCase = true) }
        ?: ChannelState(channel = selected)
    val isQrChannel = selected == "whatsapp" || selected == "signal"

    // Auto-refresh every 3s while awaiting QR scan
    LaunchedEffect(pairing.open, pairing.botId, selected, current.status) {
        while (pairing.open && current.status == "awaiting_scan") {
            delay(3_000)
            onRefreshChannels()
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = colors.surface1,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 18.dp, vertical = 8.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            // Header
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text("Channel Pairing", style = MaterialTheme.typography.titleLarge, color = colors.ink)
                    Text(
                        text = "$botName · Isolated microVM",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.muted,
                    )
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = onRefreshChannels) {
                        Icon(Icons.Rounded.Refresh, contentDescription = "Sync channels", tint = colors.ink)
                    }
                    IconButton(onClick = onDismiss) {
                        Icon(Icons.Rounded.Close, contentDescription = "Close", tint = colors.muted)
                    }
                }
            }

            // Channel selector pills
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                val tabs = listOf(
                    Triple("whatsapp", "WhatsApp", "QR Device"),
                    Triple("signal", "Signal", "QR Device"),
                    Triple("telegram", "Telegram", "Bot Pair"),
                )
                tabs.forEach { (slug, title, sub) ->
                    val active = selected == slug
                    val st = pairing.channels.firstOrNull { it.channel.equals(slug, ignoreCase = true) }?.status ?: "disconnected"
                    val dotColor = when (st) {
                        "connected" -> colors.okInk
                        "awaiting_scan" -> colors.warnInk
                        "error" -> colors.dangerInk
                        else -> colors.muted
                    }
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(12.dp))
                            .background(if (active) colors.accent else colors.surface2)
                            .border(
                                1.dp,
                                if (active) colors.accent else colors.hairline,
                                RoundedCornerShape(12.dp),
                            )
                            .clickable { onSelectChannel(slug) }
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = title,
                                style = MaterialTheme.typography.labelMedium,
                                color = if (active) colors.accentInk else colors.ink,
                            )
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(dotColor),
                            )
                        }
                        Text(
                            text = sub,
                            style = MaterialTheme.typography.labelSmall,
                            color = if (active) colors.accentInk.copy(alpha = 0.8f) else colors.muted,
                        )
                    }
                }
            }

            val errText = pairing.error ?: current.lastError
            if (!errText.isNullOrBlank()) {
                Text(
                    text = errText,
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.dangerInk,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(colors.dangerBg)
                        .padding(10.dp),
                )
            }

            // Device Pairing Card
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.surface2)
                    .border(1.dp, colors.hairline, RoundedCornerShape(16.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val (pillText, pillBg, pillFg) = when (current.status) {
                        "connected" -> Triple(
                            current.linkedIdentity?.takeIf { it.isNotBlank() }?.let { "Linked · $it" } ?: "Linked",
                            colors.okBg,
                            colors.okInk,
                        )
                        "awaiting_scan" -> Triple(
                            if (current.qrVersion > 0) "Awaiting scan · QR v${current.qrVersion}" else "Awaiting scan",
                            colors.warnBg,
                            colors.warnInk,
                        )
                        "error" -> Triple("Error", colors.dangerBg, colors.dangerInk)
                        else -> Triple("Disconnected", colors.canvas, colors.muted)
                    }
                    StatusPill(text = pillText, background = pillBg, foreground = pillFg)
                    if (current.status == "connected") {
                        TextButton(
                            onClick = { onAction(selected, ChannelActionRequest(action = "logout")) },
                        ) {
                            Text("Unlink device", color = colors.dangerInk, style = MaterialTheme.typography.labelSmall)
                        }
                    }
                }

                if (isQrChannel) {
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        val qrData = current.qr?.trim().orEmpty()
                        if (qrData.isNotEmpty()) {
                            NativeQrCodeBox(payload = qrData)
                        } else {
                            Box(
                                modifier = Modifier
                                    .size(210.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(colors.canvas)
                                    .border(1.dp, colors.hairline, RoundedCornerShape(14.dp))
                                    .padding(16.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Column(
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    verticalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.QrCode2,
                                        contentDescription = null,
                                        tint = if (current.status == "connected") colors.okInk else colors.muted,
                                        modifier = Modifier.size(36.dp),
                                    )
                                    Text(
                                        text = if (current.status == "connected") {
                                            "Linked and active inside your Bot's microVM."
                                        } else {
                                            "Generate a fresh QR code to pair your device directly."
                                        },
                                        style = MaterialTheme.typography.bodySmall,
                                        color = colors.muted,
                                    )
                                }
                            }
                        }

                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Button(
                                onClick = { onStartPair(selected, true) },
                                enabled = !pairing.busy,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = colors.accent,
                                    contentColor = colors.accentInk,
                                ),
                                shape = RoundedCornerShape(999.dp),
                            ) {
                                Text(
                                    if (pairing.busy) {
                                        "Generating..."
                                    } else if (current.status == "awaiting_scan") {
                                        "Refresh QR"
                                    } else {
                                        "Generate QR Code"
                                    },
                                )
                            }
                            if (current.status == "awaiting_scan") {
                                Text("Auto-syncs every 3s", style = MaterialTheme.typography.labelSmall, color = colors.muted)
                            }
                        }
                    }

                    Text(
                        text = if (selected == "signal") {
                            "1. Open Signal -> 2. Settings -> Linked Devices -> 3. Tap Link New Device and scan."
                        } else {
                            "1. Open WhatsApp -> 2. Settings -> Linked Devices -> 3. Tap Link a Device and scan."
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.soft,
                    )

                    if (selected == "whatsapp") {
                        Text(
                            text = "Enterprise WhatsApp accounts can also use WhatsApp Business Tools MCP & Cloud API in Plugins.",
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.muted,
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(colors.canvas)
                                .padding(10.dp),
                        )
                    }
                } else {
                    Text("Telegram Bot Pairing", style = MaterialTheme.typography.titleMedium, color = colors.ink)
                    Text(
                        text = "Configure your BotFather token in Plugins. Incoming senders follow the DM Policy and sender approval queue below.",
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.soft,
                    )
                }
            }

            // OpenClaw-Style Pairing Security Panel
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.surface2)
                    .border(1.dp, colors.hairline, RoundedCornerShape(16.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(colors.okBg)
                        .padding(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(Icons.Rounded.Lock, contentDescription = null, tint = colors.okInk, modifier = Modifier.size(16.dp))
                    Text(
                        text = "Needs you enforced · Outbound sends always ask you first",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.okInk,
                    )
                }

                // DM Policy Selector
                Text("DM POLICY", style = MaterialTheme.typography.labelSmall, color = colors.muted)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf(
                        "pairing" to "Pairing",
                        "allowlist" to "Allowlist",
                        "disabled" to "Disabled",
                    ).forEach { (policyVal, label) ->
                        val active = current.dmPolicy.equals(policyVal, ignoreCase = true)
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(999.dp))
                                .background(if (active) colors.accent else colors.canvas)
                                .border(1.dp, if (active) colors.accent else colors.hairline, RoundedCornerShape(999.dp))
                                .clickable {
                                    onAction(
                                        selected,
                                        ChannelActionRequest(
                                            action = "set_policy",
                                            dmPolicy = policyVal,
                                            allowFrom = current.allowFrom,
                                        ),
                                    )
                                }
                                .padding(vertical = 7.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = label,
                                style = MaterialTheme.typography.labelSmall,
                                color = if (active) colors.accentInk else colors.soft,
                            )
                        }
                    }
                }

                // Pending Pairing Requests
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("PENDING PAIRING REQUESTS", style = MaterialTheme.typography.labelSmall, color = colors.muted)
                    StatusPill(
                        text = "${current.pairingRequests.size} pending",
                        background = if (current.pairingRequests.isNotEmpty()) colors.warnBg else colors.canvas,
                        foreground = if (current.pairingRequests.isNotEmpty()) colors.warnInk else colors.muted,
                    )
                }

                if (current.pairingRequests.isEmpty()) {
                    Text(
                        text = "No pending requests. Unknown senders receive a 6-character code to approve here.",
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.muted,
                    )
                } else {
                    current.pairingRequests.forEach { req ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(colors.canvas)
                                .border(1.dp, colors.hairline, RoundedCornerShape(10.dp))
                                .padding(10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                text = req.code,
                                style = MaterialTheme.typography.labelMedium.copy(
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Bold,
                                ),
                                color = colors.infoInk,
                                modifier = Modifier
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(colors.infoBg)
                                    .padding(horizontal = 7.dp, vertical = 4.dp),
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = req.senderLabel.ifBlank { req.senderId },
                                    style = MaterialTheme.typography.labelMedium,
                                    color = colors.ink,
                                )
                                Text(
                                    text = req.senderId,
                                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                                    color = colors.muted,
                                )
                            }
                            Button(
                                onClick = {
                                    onAction(selected, ChannelActionRequest(action = "approve", code = req.code))
                                },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = colors.okBg,
                                    contentColor = colors.okInk,
                                ),
                                shape = RoundedCornerShape(999.dp),
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                            ) {
                                Text("Approve", style = MaterialTheme.typography.labelSmall)
                            }
                            OutlinedButton(
                                onClick = {
                                    onAction(selected, ChannelActionRequest(action = "dismiss", code = req.code))
                                },
                                shape = RoundedCornerShape(999.dp),
                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                            ) {
                                Text("Dismiss", color = colors.dangerInk, style = MaterialTheme.typography.labelSmall)
                            }
                        }
                    }
                }

                // Approved Allowlist
                Text(
                    text = "APPROVED ALLOWLIST (${current.allowFrom.size})",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.muted,
                )
                if (current.allowFrom.isEmpty()) {
                    Text("No approved senders yet.", style = MaterialTheme.typography.bodySmall, color = colors.muted)
                } else {
                    Row(
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        current.allowFrom.forEach { sender ->
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(999.dp))
                                    .background(colors.canvas)
                                    .border(1.dp, colors.hairline, RoundedCornerShape(999.dp))
                                    .clickable {
                                        val next = current.allowFrom.filterNot { it == sender }
                                        onAction(
                                            selected,
                                            ChannelActionRequest(
                                                action = "set_policy",
                                                dmPolicy = current.dmPolicy,
                                                allowFrom = next,
                                            ),
                                        )
                                    }
                                    .padding(horizontal = 10.dp, vertical = 5.dp),
                            ) {
                                Text(
                                    text = "$sender ×",
                                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                                    color = colors.ink,
                                )
                            }
                        }
                    }
                }
            }
            Spacer(modifier = Modifier.height(6.dp))
        }
    }
}
