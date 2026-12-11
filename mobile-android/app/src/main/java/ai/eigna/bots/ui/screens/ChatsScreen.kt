package ai.eigna.bots.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import ai.eigna.bots.core.AppLanguage
import ai.eigna.bots.core.AssistantTurnSanitizer
import ai.eigna.bots.core.BotProfile
import ai.eigna.bots.core.BotTopology
import ai.eigna.bots.core.EignaUiState
import ai.eigna.bots.core.I18n
import ai.eigna.bots.ui.components.BotAvatarBadge
import ai.eigna.bots.ui.components.StatusPill
import ai.eigna.bots.ui.theme.LocalEignaColors

@Composable
fun ChatsScreen(
    state: EignaUiState,
    onSelectBot: (String) -> Unit,
    onTogglePin: (String) -> Unit,
    onRenameBot: (String, String) -> Unit,
    onDeleteBot: (String) -> Unit,
    onToggleHideOrchestrator: (Boolean) -> Unit,
    onSwitchOrg: (String) -> Unit,
    onOpenForge: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val language = state.language
    var orgMenuExpanded by remember { mutableStateOf(false) }
    var renamingBot by remember { mutableStateOf<BotProfile?>(null) }
    var renameDraft by remember { mutableStateOf("") }

    val visibleBots = BotTopology.topLevelBots(state.bots).filter { bot ->
        val isOrch = bot.isOrchestrator || bot.id == "cw-general"
        !(!state.isOrchestratorVisibleInSidebar && isOrch)
    }
    val pinned = visibleBots.filter { it.pinned }
    val unpinned = visibleBots.filterNot { it.pinned }
    val account = state.account

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.canvas),
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 92.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box {
                        Row(
                            modifier = Modifier
                                .clip(RoundedCornerShape(10.dp))
                                .clickable { orgMenuExpanded = true }
                                .padding(horizontal = 4.dp, vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Column {
                                Text(
                                    text = "Chats",
                                    style = MaterialTheme.typography.headlineMedium,
                                    color = colors.ink,
                                )
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    ai.eigna.bots.ui.components.OrgLogoBadge(
                                        logoUrl = account?.activeOrgLogoUrl,
                                        size = 16.dp,
                                        tint = colors.ink,
                                        background = colors.surface2,
                                        border = colors.hairline,
                                    )
                                    Text(
                                        text = account?.orgName ?: "Eigna Workspace",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = colors.muted,
                                    )
                                }
                            }
                            if ((account?.memberships?.size ?: 0) > 1) {
                                Icon(
                                    imageVector = Icons.Rounded.KeyboardArrowDown,
                                    contentDescription = "Switch organization",
                                    tint = colors.muted,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }

                        DropdownMenu(
                            expanded = orgMenuExpanded,
                            onDismissRequest = { orgMenuExpanded = false },
                            modifier = Modifier.background(colors.surface2),
                        ) {
                            account?.memberships.orEmpty().forEach { membership ->
                                val isActive = membership.orgId == account?.orgId
                                DropdownMenuItem(
                                    leadingIcon = {
                                        ai.eigna.bots.ui.components.OrgLogoBadge(
                                            logoUrl = membership.orgLogoUrl,
                                            size = 18.dp,
                                            tint = if (isActive) colors.okInk else colors.ink,
                                            background = if (isActive) colors.okBg else colors.surface1,
                                            border = if (isActive) colors.okInk else colors.hairline,
                                        )
                                    },
                                    text = {
                                        Text(
                                            text = membership.orgDisplayName.ifBlank { membership.orgSlug },
                                            color = if (isActive) colors.okInk else colors.ink,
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

                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        if (state.billingStatus.isTrial) {
                            StatusPill(
                                text = "Trial · ${state.billingStatus.trialDaysRemaining}d",
                                background = colors.infoBg,
                                foreground = colors.infoInk,
                            )
                        }
                        IconButton(
                            onClick = { onToggleHideOrchestrator(!state.hideOrchestratorBot) },
                        ) {
                            Icon(
                                imageVector = if (state.hideOrchestratorBot) {
                                    Icons.Rounded.VisibilityOff
                                } else {
                                    Icons.Rounded.Visibility
                                },
                                contentDescription = if (state.hideOrchestratorBot) {
                                    "Show Orchestrator Bot"
                                } else {
                                    "Hide Orchestrator Bot"
                                },
                                tint = colors.muted,
                            )
                        }
                    }
                }
            }

            if (pinned.isNotEmpty()) {
                item {
                    Text(
                        text = "PINNED",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.muted,
                        modifier = Modifier.padding(top = 6.dp, start = 2.dp),
                    )
                }
                items(pinned, key = { "pin-${it.id}" }) { bot ->
                    BotConversationRow(
                        bot = bot,
                        language = language,
                        subBotCount = BotTopology.subBotsFor(state.bots, bot.id).size,
                        onClick = { onSelectBot(bot.id) },
                        onTogglePin = { onTogglePin(bot.id) },
                        onRequestRename = {
                            renameDraft = bot.name
                            renamingBot = bot
                        },
                        onDelete = { onDeleteBot(bot.id) },
                    )
                }
            }

            item {
                Text(
                    text = "BOTS & GROUPS",
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.muted,
                    modifier = Modifier.padding(top = 8.dp, start = 2.dp),
                )
            }

            items(unpinned, key = { it.id }) { bot ->
                BotConversationRow(
                    bot = bot,
                    language = language,
                    subBotCount = BotTopology.subBotsFor(state.bots, bot.id).size,
                    onClick = { onSelectBot(bot.id) },
                    onTogglePin = { onTogglePin(bot.id) },
                    onRequestRename = {
                        renameDraft = bot.name
                        renamingBot = bot
                    },
                    onDelete = { onDeleteBot(bot.id) },
                )
            }
        }

        FloatingActionButton(
            onClick = onOpenForge,
            containerColor = colors.accent,
            contentColor = colors.accentInk,
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .padding(18.dp),
        ) {
            Icon(imageVector = Icons.Rounded.Add, contentDescription = "Create Bot or Group")
        }

        renamingBot?.let { target ->
            AlertDialog(
                onDismissRequest = { renamingBot = null },
                containerColor = colors.surface2,
                title = {
                    Text(
                        text = I18n.t(language, "botMenu.renameTitle"),
                        color = colors.ink,
                    )
                },
                text = {
                    OutlinedTextField(
                        value = renameDraft,
                        onValueChange = { renameDraft = it },
                        singleLine = true,
                        placeholder = {
                            Text(
                                text = I18n.t(language, "botMenu.renamePlaceholder"),
                                color = colors.muted,
                            )
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                },
                confirmButton = {
                    TextButton(
                        onClick = {
                            val trimmed = renameDraft.trim()
                            if (trimmed.isNotEmpty()) {
                                onRenameBot(target.id, trimmed)
                            }
                            renamingBot = null
                        },
                    ) {
                        Text(
                            text = I18n.t(language, "botMenu.rename"),
                            color = colors.accent,
                        )
                    }
                },
                dismissButton = {
                    TextButton(onClick = { renamingBot = null }) {
                        Text(text = "Cancel", color = colors.muted)
                    }
                },
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun BotConversationRow(
    bot: BotProfile,
    language: AppLanguage,
    subBotCount: Int,
    onClick: () -> Unit,
    onTogglePin: () -> Unit,
    onRequestRename: () -> Unit,
    onDelete: () -> Unit,
) {
    val colors = LocalEignaColors.current
    var menuExpanded by remember(bot.id) { mutableStateOf(false) }
    val isImmutable = bot.isOrchestrator || bot.id == "cw-general"
    Box(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(colors.surface1)
                .border(1.dp, colors.hairline, RoundedCornerShape(16.dp))
                .combinedClickable(
                    onClick = onClick,
                    onLongClick = { menuExpanded = true },
                )
                .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        BotAvatarBadge(
            name = bot.name,
            isGroup = bot.isGroup,
            isOrchestrator = bot.isOrchestrator,
            size = 44.dp,
        )

        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = bot.name,
                    style = MaterialTheme.typography.titleMedium,
                    color = colors.ink,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (bot.isGroup) {
                    StatusPill(
                        text = "Group · No VM",
                        background = colors.infoBg,
                        foreground = colors.infoInk,
                    )
                } else {
                    if (subBotCount > 0) {
                        StatusPill(
                            text = "$subBotCount sub-${if (subBotCount == 1) "bot" else "bots"}",
                            background = colors.infoBg,
                            foreground = colors.infoInk,
                        )
                    }
                    if (bot.isRemoteComputerBot) {
                        StatusPill(
                            text = "Computer · ${bot.remoteComputerName ?: "Desktop"}",
                            background = colors.infoBg,
                            foreground = colors.infoInk,
                        )
                    } else if (bot.cloudEnabled) {
                        val awake = bot.cloudPowerState == "awake"
                        StatusPill(
                            text = if (awake) "Cloud Awake" else "Cloud",
                            background = if (awake) colors.okBg else colors.surface2,
                            foreground = if (awake) colors.okInk else colors.muted,
                        )
                    }
                }
            }
            val cleanPreview = remember(bot.lastPreview) {
                AssistantTurnSanitizer.sanitize(bot.lastPreview).content
                    .replace('\n', ' ')
                    .trim()
            }
            Text(
                text = cleanPreview.ifBlank { bot.role },
                style = MaterialTheme.typography.bodySmall,
                color = colors.muted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }

        Column(
            horizontalAlignment = Alignment.End,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                text = bot.updatedAtLabel,
                style = MaterialTheme.typography.labelSmall,
                color = colors.muted,
            )
            IconButton(
                onClick = onTogglePin,
                modifier = Modifier.size(28.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.PushPin,
                    contentDescription = if (bot.pinned) "Unpin" else "Pin",
                    tint = if (bot.pinned) colors.accent else colors.muted.copy(alpha = 0.45f),
                    modifier = Modifier.size(16.dp),
                )
            }
        }
        }

        DropdownMenu(
            expanded = menuExpanded,
            onDismissRequest = { menuExpanded = false },
            modifier = Modifier.background(colors.surface2),
        ) {
            DropdownMenuItem(
                leadingIcon = {
                    Icon(
                        imageVector = Icons.Rounded.PushPin,
                        contentDescription = null,
                        tint = if (bot.pinned) colors.accent else colors.muted,
                        modifier = Modifier.size(18.dp),
                    )
                },
                text = {
                    Text(
                        text = I18n.t(language, if (bot.pinned) "botMenu.unpin" else "botMenu.pin"),
                        color = colors.ink,
                    )
                },
                onClick = {
                    menuExpanded = false
                    onTogglePin()
                },
            )
            DropdownMenuItem(
                leadingIcon = {
                    Icon(
                        imageVector = Icons.Rounded.Edit,
                        contentDescription = null,
                        tint = colors.muted,
                        modifier = Modifier.size(18.dp),
                    )
                },
                text = {
                    Text(
                        text = I18n.t(language, "botMenu.rename"),
                        color = colors.ink,
                    )
                },
                onClick = {
                    menuExpanded = false
                    onRequestRename()
                },
            )
            if (!isImmutable) {
                HorizontalDivider(color = colors.hairline)
                DropdownMenuItem(
                    leadingIcon = {
                        Icon(
                            imageVector = Icons.Rounded.Delete,
                            contentDescription = null,
                            tint = colors.dangerInk,
                            modifier = Modifier.size(18.dp),
                        )
                    },
                    text = {
                        Text(
                            text = I18n.t(language, "botMenu.delete"),
                            color = colors.dangerInk,
                        )
                    },
                    onClick = {
                        menuExpanded = false
                        onDelete()
                    },
                )
            }
        }
    }
}
