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
import androidx.compose.material.icons.rounded.ExpandLess
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.QrCode2
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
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
 * a crisp quiet zone around the modules for reliable scanning).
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
                .size(220.dp)
                .clip(RoundedCornerShape(16.dp))
                .background(colors.surface2)
                .border(1.dp, colors.hairline, RoundedCornerShape(16.dp)),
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
            .size(236.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(Color.White)
            .border(1.dp, colors.hairlineStrong, RoundedCornerShape(16.dp))
            .padding(16.dp),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.size(204.dp)) {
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
 * Clean QR-Only Channel Pairing sheet for WhatsApp, Signal, and Telegram.
 * Auto-generates QR codes immediately on open and tab switch; DM policy and allowlist controls
 * live inside a collapsed `Advanced` section.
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
    var advancedExpanded by remember(pairing.botId) { mutableStateOf(false) }

    val scanLine = when (selected) {
        "signal" -> "Open Signal -> Settings -> Linked Devices"
        "telegram" -> "Open Telegram -> Settings -> Devices -> Link Desktop Device"
        else -> "Open WhatsApp -> Linked Devices -> Link a Device"
    }

    // Auto-generate QR immediately when opening or switching to a disconnected channel tab
    LaunchedEffect(pairing.open, pairing.botId, selected) {
        if (pairing.open && current.status != "connected" && current.qr.isNullOrBlank() && !pairing.busy) {
            onStartPair(selected, false)
        }
    }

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
            // Header: Channels + Bot badge + Close
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text("Channels", style = MaterialTheme.typography.titleLarge, color = colors.ink)
                    StatusPill(text = botName, background = colors.surface2, foreground = colors.soft)
                }
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Rounded.Close, contentDescription = "Close", tint = colors.muted)
                }
            }

            // Segmented Channel Tabs: WhatsApp | Signal | Telegram
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(colors.surface2)
                    .border(1.dp, colors.hairline, RoundedCornerShape(12.dp))
                    .padding(4.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                val tabs = listOf(
                    "whatsapp" to "WhatsApp",
                    "signal" to "Signal",
                    "telegram" to "Telegram",
                )
                tabs.forEach { (slug, title) ->
                    val active = selected == slug
                    val isConnected = pairing.channels
                        .firstOrNull { it.channel.equals(slug, ignoreCase = true) }
                        ?.status == "connected"
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(9.dp))
                            .background(if (active) colors.surface1 else Color.Transparent)
                            .clickable { onSelectChannel(slug) }
                            .padding(horizontal = 8.dp, vertical = 8.dp),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = title,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                            color = if (active) colors.ink else colors.muted,
                        )
                        if (isConnected) {
                            Spacer(modifier = Modifier.size(6.dp))
                            Box(
                                modifier = Modifier
                                    .size(6.dp)
                                    .clip(CircleShape)
                                    .background(colors.okInk),
                            )
                        }
                    }
                }
            }

            // Main QR-Only Card
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.surface2)
                    .border(1.dp, colors.hairline, RoundedCornerShape(16.dp))
                    .padding(18.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (current.status == "connected") {
                    StatusPill(
                        text = "Connected",
                        background = colors.okBg,
                        foreground = colors.okInk,
                    )
                    current.linkedIdentity?.takeIf { it.isNotBlank() }?.let { id ->
                        Text(
                            text = id,
                            style = MaterialTheme.typography.bodyMedium,
                            fontWeight = FontWeight.Medium,
                            color = colors.ink,
                        )
                    }
                    Button(
                        onClick = { onAction(selected, ChannelActionRequest(action = "logout")) },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = colors.dangerBg,
                            contentColor = colors.dangerInk,
                        ),
                        shape = RoundedCornerShape(999.dp),
                    ) {
                        Text("Unlink", style = MaterialTheme.typography.labelMedium)
                    }
                } else {
                    val qrData = current.qr?.trim().orEmpty()
                    val errText = pairing.error ?: current.lastError
                    if (qrData.isNotEmpty()) {
                        NativeQrCodeBox(payload = qrData)
                    } else {
                        Box(
                            modifier = Modifier
                                .size(236.dp)
                                .clip(RoundedCornerShape(16.dp))
                                .background(colors.canvas)
                                .border(1.dp, colors.hairline, RoundedCornerShape(16.dp))
                                .padding(18.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                if (pairing.busy) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(26.dp),
                                        strokeWidth = 2.5.dp,
                                        color = colors.accent,
                                    )
                                } else {
                                    Icon(
                                        imageVector = Icons.Rounded.QrCode2,
                                        contentDescription = null,
                                        tint = colors.muted,
                                        modifier = Modifier.size(32.dp),
                                    )
                                }
                                Text(
                                    text = when {
                                        pairing.busy -> "Generating QR code..."
                                        !errText.isNullOrBlank() -> errText
                                        else -> "Waiting for QR code..."
                                    },
                                    style = MaterialTheme.typography.bodySmall,
                                    color = if (!errText.isNullOrBlank() && !pairing.busy) {
                                        colors.dangerInk
                                    } else {
                                        colors.muted
                                    },
                                    textAlign = TextAlign.Center,
                                )
                            }
                        }
                    }

                    TextButton(
                        onClick = { onStartPair(selected, true) },
                        enabled = !pairing.busy,
                    ) {
                        Text(
                            text = if (pairing.busy) "Refreshing QR..." else "Refresh QR",
                            style = MaterialTheme.typography.labelMedium,
                            color = colors.soft,
                        )
                    }

                    Text(
                        text = scanLine,
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.muted,
                        textAlign = TextAlign.Center,
                    )
                }
            }

            // Collapsed-by-default Advanced section (DM Policy, Needs you, Allowlist)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(colors.surface2)
                    .border(1.dp, colors.hairline, RoundedCornerShape(14.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { advancedExpanded = !advancedExpanded },
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(
                            text = "Advanced",
                            style = MaterialTheme.typography.labelMedium,
                            color = colors.muted,
                        )
                        if (current.pairingRequests.isNotEmpty()) {
                            StatusPill(
                                text = "${current.pairingRequests.size}",
                                background = colors.warnBg,
                                foreground = colors.warnInk,
                            )
                        }
                    }
                    Icon(
                        imageVector = if (advancedExpanded) Icons.Rounded.ExpandLess else Icons.Rounded.ExpandMore,
                        contentDescription = if (advancedExpanded) "Hide advanced" else "Show advanced",
                        tint = colors.muted,
                    )
                }

                if (advancedExpanded) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(colors.okBg)
                            .padding(10.dp),
                        verticalAlignment = Alignment.Top,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            Icons.Rounded.Lock,
                            contentDescription = null,
                            tint = colors.okInk,
                            modifier = Modifier.size(16.dp),
                        )
                        Text(
                            text = "Needs you enforced · Outbound sends always ask you first",
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.okInk,
                            modifier = Modifier.weight(1f),
                        )
                    }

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
                                    .border(
                                        1.dp,
                                        if (active) colors.accent else colors.hairline,
                                        RoundedCornerShape(999.dp),
                                    )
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

                    if (current.pairingRequests.isNotEmpty()) {
                        Text(
                            text = "PENDING REQUESTS",
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.muted,
                        )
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
                                Text(
                                    text = req.senderLabel.ifBlank { req.senderId },
                                    style = MaterialTheme.typography.labelMedium,
                                    color = colors.ink,
                                    modifier = Modifier.weight(1f),
                                )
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

                    if (current.allowFrom.isNotEmpty()) {
                        Text(
                            text = "APPROVED ALLOWLIST",
                            style = MaterialTheme.typography.labelSmall,
                            color = colors.muted,
                        )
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
            }
            Spacer(modifier = Modifier.height(6.dp))
        }
    }
}
