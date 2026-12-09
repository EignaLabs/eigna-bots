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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Key
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import ai.eigna.bots.core.CustomMcpServer
import ai.eigna.bots.core.EignaUiState
import ai.eigna.bots.core.EignaViewModel
import ai.eigna.bots.core.PluginEntry
import ai.eigna.bots.core.PluginSection
import ai.eigna.bots.ui.components.StatusPill
import ai.eigna.bots.ui.theme.LocalEignaColors

@Composable
fun PluginsScreen(
    state: EignaUiState,
    viewModel: EignaViewModel,
    onNavigateToVmChat: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val context = LocalContext.current
    var manualPlugin by remember { mutableStateOf<PluginEntry?>(null) }
    var opUriInput by remember { mutableStateOf("") }
    var mcpName by remember { mutableStateOf("") }
    var mcpUrl by remember { mutableStateOf("") }
    var mcpBearer by remember { mutableStateOf("") }

    val oauthPlugins = state.plugins.filter { it.section == PluginSection.OAUTH_WORKSPACE.name }
    val messagingPlugins = state.plugins.filter { it.section == PluginSection.MESSAGING.name }
    val socialPlugins = state.plugins.filter { it.section == PluginSection.SOCIAL_CREATIVE.name }
    val financePlugins = state.plugins.filter { it.section == PluginSection.FINANCE_TRADING.name }
    val secretPlugins = state.plugins.filter { it.section == PluginSection.SECRETS.name }
    val connectedCount = state.plugins.count { it.connected } + state.customMcps.count { it.connected }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.canvas),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text("Plugins", style = MaterialTheme.typography.headlineMedium, color = colors.ink)
                    Text(
                        text = "${state.plugins.size} built-in · $connectedCount connected · 1-click OAuth & QR Channels",
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.muted,
                    )
                }
                OutlinedButton(
                    onClick = { viewModel.openChannelPairing(channel = "whatsapp") },
                    shape = RoundedCornerShape(999.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                ) {
                    Text("Channels (QR)", style = MaterialTheme.typography.labelSmall)
                }
            }
        }

        // Section 1: Google Workspace & 1-Click OAuth
        item {
            Text("1-CLICK OAUTH & WORKSPACE", style = MaterialTheme.typography.labelSmall, color = colors.muted)
        }
        items(oauthPlugins, key = { it.slug }) { plugin ->
            PluginCard(
                plugin = plugin,
                onOneClickOAuth = { viewModel.startPluginOneClickOAuth(context, plugin.slug) },
                onManualConnect = { manualPlugin = plugin },
                onDisconnect = { viewModel.disconnectPlugin(plugin.slug) },
                onOpenChannelPairing = null,
            )
        }

        // Section 2: Messaging Suite (WhatsApp, Telegram, Signal with native QR pairing + Needs you)
        item {
            Text(
                text = "MESSAGING SUITE",
                style = MaterialTheme.typography.labelSmall,
                color = colors.muted,
                modifier = Modifier.padding(top = 6.dp),
            )
        }
        items(messagingPlugins, key = { it.slug }) { plugin ->
            PluginCard(
                plugin = plugin,
                onOneClickOAuth = { manualPlugin = plugin },
                onManualConnect = { manualPlugin = plugin },
                onDisconnect = { viewModel.disconnectPlugin(plugin.slug) },
                onOpenChannelPairing = plugin.pairingChannel?.let { ch ->
                    { viewModel.openChannelPairing(channel = ch) }
                },
            )
        }

        // Section 3: Social & Creative (Zernio, X, Higgsfield)
        item {
            Text(
                text = "SOCIAL & CREATIVE",
                style = MaterialTheme.typography.labelSmall,
                color = colors.muted,
                modifier = Modifier.padding(top = 6.dp),
            )
        }
        items(socialPlugins, key = { it.slug }) { plugin ->
            PluginCard(
                plugin = plugin,
                onOneClickOAuth = {
                    if (plugin.supportsOneClickOAuth) viewModel.startPluginOneClickOAuth(context, plugin.slug)
                    else manualPlugin = plugin
                },
                onManualConnect = { manualPlugin = plugin },
                onDisconnect = { viewModel.disconnectPlugin(plugin.slug) },
                onOpenChannelPairing = null,
            )
        }

        // Section 4: Finance & Trading (Edel Markets)
        if (financePlugins.isNotEmpty()) {
            item {
                Text(
                    text = "FINANCE & TRADING",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.muted,
                    modifier = Modifier.padding(top = 6.dp),
                )
            }
            items(financePlugins, key = { it.slug }) { plugin ->
                PluginCard(
                    plugin = plugin,
                    onOneClickOAuth = { manualPlugin = plugin },
                    onManualConnect = { manualPlugin = plugin },
                    onDisconnect = { viewModel.disconnectPlugin(plugin.slug) },
                    onOpenChannelPairing = null,
                )
            }
        }

        // Section 5: 1Password (op:// metadata-only discovery)
        item {
            Text(
                text = "1PASSWORD (OP:// METADATA-ONLY)",
                style = MaterialTheme.typography.labelSmall,
                color = colors.muted,
                modifier = Modifier.padding(top = 6.dp),
            )
        }
        items(secretPlugins, key = { it.slug }) { plugin ->
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.surface1)
                    .border(1.dp, colors.hairlineStrong, RoundedCornerShape(16.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(Icons.Rounded.Key, contentDescription = null, tint = colors.infoInk, modifier = Modifier.size(18.dp))
                        Text(plugin.name, style = MaterialTheme.typography.titleMedium, color = colors.ink)
                    }
                    StatusPill(text = "Zero raw secrets", background = colors.infoBg, foreground = colors.infoInk)
                }
                Text(plugin.description, style = MaterialTheme.typography.bodySmall, color = colors.soft)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedTextField(
                        value = opUriInput,
                        onValueChange = { opUriInput = it },
                        singleLine = true,
                        placeholder = { Text("op://Vault/Item/field", color = colors.muted) },
                        modifier = Modifier.weight(1f),
                        shape = RoundedCornerShape(10.dp),
                    )
                    Button(
                        onClick = {
                            viewModel.addOnePasswordRef(opUriInput)
                            opUriInput = ""
                        },
                        colors = ButtonDefaults.buttonColors(containerColor = colors.accent, contentColor = colors.accentInk),
                        shape = RoundedCornerShape(10.dp),
                    ) {
                        Text("Add")
                    }
                }
                state.onePasswordRefs.forEach { ref ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(colors.surface2)
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = ref.canonicalUri,
                                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                                color = colors.ink,
                            )
                            Text(ref.metadataSummary, style = MaterialTheme.typography.labelSmall, color = colors.muted)
                        }
                        IconButton(onClick = { viewModel.removeOnePasswordRef(ref.canonicalUri) }) {
                            Icon(Icons.Rounded.Delete, contentDescription = "Remove reference", tint = colors.dangerInk, modifier = Modifier.size(16.dp))
                        }
                    }
                }
            }
        }

        // Section 5: Custom Streamable HTTP MCP Manager (MCP 2025-03-26) + 1-Click Presets
        item {
            Text(
                text = "STREAMABLE HTTP MCP (2025-03-26)",
                style = MaterialTheme.typography.labelSmall,
                color = colors.muted,
                modifier = Modifier.padding(top = 6.dp),
            )
        }
        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.surface1)
                    .border(1.dp, colors.hairlineStrong, RoundedCornerShape(16.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text("1-Click MCP Presets", style = MaterialTheme.typography.titleMedium, color = colors.ink)
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    EignaViewModel.MCP_PRESETS.forEach { preset ->
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(10.dp))
                                .background(colors.surface2)
                                .border(1.dp, colors.hairline, RoundedCornerShape(10.dp))
                                .clickable {
                                    mcpName = preset.name
                                    mcpUrl = preset.defaultUrl
                                    viewModel.addOrProbeCustomMcp(preset.name, preset.defaultUrl)
                                }
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                        ) {
                            Column {
                                Text(preset.name, style = MaterialTheme.typography.labelMedium, color = colors.ink)
                                Text(preset.badge, style = MaterialTheme.typography.labelSmall, color = colors.infoInk)
                            }
                        }
                    }
                }

                OutlinedTextField(
                    value = mcpName,
                    onValueChange = { mcpName = it },
                    singleLine = true,
                    placeholder = { Text("Server name (e.g. Custom MCP)", color = colors.muted) },
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                )
                OutlinedTextField(
                    value = mcpUrl,
                    onValueChange = { mcpUrl = it },
                    singleLine = true,
                    placeholder = { Text("https://mcp.company.com/mcp", color = colors.muted) },
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                )
                OutlinedTextField(
                    value = mcpBearer,
                    onValueChange = { mcpBearer = it },
                    singleLine = true,
                    placeholder = { Text("Optional bearer token (sealed locally)", color = colors.muted) },
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                )
                Button(
                    onClick = {
                        viewModel.addOrProbeCustomMcp(mcpName, mcpUrl, mcpBearer.takeIf { it.isNotBlank() })
                        mcpBearer = ""
                    },
                    enabled = mcpUrl.isNotBlank(),
                    modifier = Modifier.fillMaxWidth(),
                    colors = ButtonDefaults.buttonColors(containerColor = colors.accent, contentColor = colors.accentInk),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("Connect & Probe MCP")
                }
            }
        }

        items(state.customMcps, key = { it.slug }) { mcp ->
            CustomMcpCard(
                server = mcp,
                onProbe = { viewModel.addOrProbeCustomMcp(mcp.name, mcp.endpointUrl) },
                onRemove = { viewModel.removeCustomMcp(mcp.slug) },
            )
        }
    }

    manualPlugin?.let { plugin ->
        ManualPluginConnectDialog(
            plugin = plugin,
            onDismiss = { manualPlugin = null },
            onSave = { label, token ->
                viewModel.connectPluginManual(plugin.slug, label, token)
                manualPlugin = null
            },
        )
    }
}

@Composable
private fun PluginCard(
    plugin: PluginEntry,
    onOneClickOAuth: () -> Unit,
    onManualConnect: () -> Unit,
    onDisconnect: () -> Unit,
    onOpenChannelPairing: (() -> Unit)?,
) {
    val colors = LocalEignaColors.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(colors.surface1)
            .border(1.dp, if (plugin.connected) colors.hairlineStrong else colors.hairline, RoundedCornerShape(16.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(plugin.name, style = MaterialTheme.typography.titleMedium, color = colors.ink, modifier = Modifier.weight(1f))
            if (plugin.needsYouBadge) {
                StatusPill(text = "Needs you", background = colors.warnBg, foreground = colors.warnInk)
            }
            if (!plugin.badge.isNullOrBlank()) {
                StatusPill(text = plugin.badge, background = colors.infoBg, foreground = colors.infoInk)
            }
            if (plugin.connected) {
                StatusPill(text = "Connected", background = colors.okBg, foreground = colors.okInk)
            }
        }

        Text(plugin.description, style = MaterialTheme.typography.bodySmall, color = colors.soft)

        if (plugin.connected && !plugin.accountLabel.isNullOrBlank()) {
            Text(
                text = if (plugin.accounts.size > 1) {
                    "Accounts: ${plugin.accounts.joinToString(", ")}"
                } else {
                    "Signed in as ${plugin.accountLabel}"
                },
                style = MaterialTheme.typography.labelSmall,
                color = colors.okInk,
            )
        }
        if (plugin.needsYouBadge && !plugin.needsYouHint.isNullOrBlank()) {
            Text(plugin.needsYouHint, style = MaterialTheme.typography.labelSmall, color = colors.warnInk)
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (onOpenChannelPairing != null) {
                Button(
                    onClick = onOpenChannelPairing,
                    colors = ButtonDefaults.buttonColors(containerColor = colors.accent, contentColor = colors.accentInk),
                    shape = RoundedCornerShape(10.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                ) {
                    Text(
                        if (plugin.pairingChannel == "telegram") "Configure Pairing" else "Link via QR",
                        style = MaterialTheme.typography.labelMedium,
                    )
                }
            }
            if (plugin.supportsOneClickOAuth) {
                Button(
                    onClick = onOneClickOAuth,
                    colors = ButtonDefaults.buttonColors(containerColor = colors.accent, contentColor = colors.accentInk),
                    shape = RoundedCornerShape(10.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                ) {
                    Text(
                        if (plugin.connected && plugin.slug == "gmail") "Add Gmail" else if (plugin.connected) "Reconnect" else "1-Click Connect",
                        style = MaterialTheme.typography.labelMedium,
                    )
                }
            }
            OutlinedButton(
                onClick = onManualConnect,
                shape = RoundedCornerShape(10.dp),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp),
            ) {
                Text(
                    when {
                        plugin.supportsOneClickOAuth -> "Manual"
                        plugin.pairingChannel != null -> "API Token"
                        else -> "Configure"
                    },
                    style = MaterialTheme.typography.labelSmall,
                )
            }
            if (plugin.connected) {
                TextButton(onClick = onDisconnect) {
                    Text("Disconnect", color = colors.dangerInk, style = MaterialTheme.typography.labelSmall)
                }
            }
        }
    }
}

@Composable
private fun CustomMcpCard(
    server: CustomMcpServer,
    onProbe: () -> Unit,
    onRemove: () -> Unit,
) {
    val colors = LocalEignaColors.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(colors.surface1)
            .border(1.dp, colors.hairline, RoundedCornerShape(14.dp))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(server.name, style = MaterialTheme.typography.titleMedium, color = colors.ink, modifier = Modifier.weight(1f))
            StatusPill(
                text = if (server.connected) "${server.tools.size} tools" else "MCP 2025-03-26",
                background = if (server.connected) colors.okBg else colors.surface2,
                foreground = if (server.connected) colors.okInk else colors.muted,
            )
        }
        Text(
            text = server.endpointUrl,
            style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
            color = colors.muted,
        )
        Text(server.lastStatus, style = MaterialTheme.typography.labelSmall, color = colors.infoInk)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onProbe, contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)) {
                Text("Test & Discover", style = MaterialTheme.typography.labelSmall)
            }
            TextButton(onClick = onRemove) {
                Text("Remove", color = colors.dangerInk, style = MaterialTheme.typography.labelSmall)
            }
        }
    }
}

@Composable
private fun ManualPluginConnectDialog(
    plugin: PluginEntry,
    onDismiss: () -> Unit,
    onSave: (accountLabel: String, token: String) -> Unit,
) {
    var accountLabel by remember { mutableStateOf("") }
    var token by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Configure ${plugin.name}") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text("Credentials are encrypted strictly in Android Keystore on this device.", style = MaterialTheme.typography.bodySmall)
                OutlinedTextField(
                    value = accountLabel,
                    onValueChange = { accountLabel = it },
                    singleLine = true,
                    placeholder = { Text("Account label (e.g. ops@company.com)") },
                )
                val tokenPlaceholder = when (plugin.slug) {
                    "figma" -> "figd_..., op://vault/figma/token, or desktop"
                    "blender" -> "local, 127.0.0.1:9876, or http://.../mcp"
                    else -> "API token or bot secret"
                }
                OutlinedTextField(
                    value = token,
                    onValueChange = { token = it },
                    singleLine = true,
                    placeholder = { Text(tokenPlaceholder) },
                )
            }
        },
        confirmButton = {
            Button(onClick = { onSave(accountLabel, token) }, enabled = token.isNotBlank()) {
                Text("Save")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel") }
        },
    )
}
