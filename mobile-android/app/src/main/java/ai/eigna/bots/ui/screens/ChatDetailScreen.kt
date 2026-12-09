package ai.eigna.bots.ui.screens

import android.Manifest
import android.graphics.BitmapFactory
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.rounded.AddPhotoAlternate
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Fullscreen
import androidx.compose.material.icons.rounded.FullscreenExit
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.ScrollableTabRow
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import ai.eigna.bots.core.AssistantTurnSanitizer
import ai.eigna.bots.core.BotProfile
import ai.eigna.bots.core.BotTopology
import ai.eigna.bots.core.ChatMessageItem
import ai.eigna.bots.core.CloudRoutine
import ai.eigna.bots.core.EignaUiState
import ai.eigna.bots.core.EignaViewModel
import ai.eigna.bots.core.I18n
import ai.eigna.bots.ui.components.BotAvatarBadge
import ai.eigna.bots.ui.components.MarkdownView
import ai.eigna.bots.ui.components.StatusPill
import ai.eigna.bots.ui.theme.LocalEignaColors
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChatDetailScreen(
    bot: BotProfile,
    state: EignaUiState,
    viewModel: EignaViewModel,
    onBack: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val messages = state.messagesByBot[bot.id].orEmpty()
    val listState = rememberLazyListState()

    var composerText by remember { mutableStateOf("") }
    val pendingImages = remember { mutableStateListOf<String>() }
    var showInspector by remember { mutableStateOf(false) }
    var showFullscreenVm by remember { mutableStateOf(false) }

    val imagePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.PickMultipleVisualMedia(maxItems = 4),
    ) { uris ->
        scope.launch {
            uris.forEach { uri ->
                val dataUri = viewModel.encodeImageUriToDataUri(context, uri)
                if (dataUri != null && pendingImages.size < 4) {
                    pendingImages += dataUri
                }
            }
        }
    }

    LaunchedEffect(messages.size) {
        if (messages.isNotEmpty()) {
            listState.animateScrollToItem(messages.lastIndex)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.canvas)
            .imePadding(),
    ) {
        // Top header bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(colors.surface1)
                .padding(horizontal = 8.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                    contentDescription = "Back",
                    tint = colors.ink,
                )
            }
            BotAvatarBadge(
                name = bot.name,
                isGroup = bot.isGroup,
                isOrchestrator = bot.isOrchestrator,
                size = 36.dp,
            )
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = bot.name,
                    style = MaterialTheme.typography.titleMedium,
                    color = colors.ink,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = if (bot.isGroup) {
                        "Group · No VM"
                    } else {
                        val subCount = BotTopology.subBotsFor(state.bots, bot.id).size
                        val suffix = if (subCount > 0) " · $subCount sub-bot${if (subCount == 1) "" else "s"}" else ""
                        "${bot.modelId} · ${if (bot.duplexEnabled) "Duplex Voice" else bot.role}$suffix"
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = colors.muted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            IconButton(onClick = { viewModel.toggleBotDuplexVoice(bot.id) }) {
                Icon(
                    imageVector = Icons.Rounded.GraphicEq,
                    contentDescription = "Toggle Duplex Voice",
                    tint = if (bot.duplexEnabled) colors.okInk else colors.muted,
                )
            }
            IconButton(onClick = { showInspector = true }) {
                Icon(
                    imageVector = Icons.Rounded.Tune,
                    contentDescription = "Bot Inspector",
                    tint = colors.ink,
                )
            }
        }
        HorizontalDivider(color = colors.hairline)

        // Messages thread
        LazyColumn(
            state = listState,
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            items(messages, key = { it.id }) { msg ->
                MessageBubble(
                    message = msg,
                    onPlayVoice = { viewModel.previewVoice(bot.voiceId) },
                )
            }
        }

        // Pending image attachments strip
        if (pendingImages.isNotEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(colors.surface1)
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                pendingImages.forEachIndexed { idx, dataUri ->
                    val bmp = remember(dataUri) { decodeDataUriBitmap(dataUri) }
                    Box(
                        modifier = Modifier
                            .size(58.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .border(1.dp, colors.hairlineStrong, RoundedCornerShape(10.dp)),
                    ) {
                        if (bmp != null) {
                            Image(
                                bitmap = bmp,
                                contentDescription = "Attachment",
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize(),
                            )
                        }
                        IconButton(
                            onClick = { pendingImages.removeAt(idx) },
                            modifier = Modifier
                                .align(Alignment.TopEnd)
                                .size(22.dp)
                                .clip(CircleShape)
                                .background(colors.canvas.copy(alpha = 0.8f)),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Close,
                                contentDescription = "Remove image",
                                tint = colors.ink,
                                modifier = Modifier.size(13.dp),
                            )
                        }
                    }
                }
            }
        }

        // Composer bar
        HorizontalDivider(color = colors.hairline)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(colors.surface1)
                .navigationBarsPadding()
                .padding(horizontal = 10.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            IconButton(
                onClick = {
                    imagePicker.launch(
                        PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly),
                    )
                },
            ) {
                Icon(
                    imageVector = Icons.Rounded.AddPhotoAlternate,
                    contentDescription = "Attach image",
                    tint = colors.soft,
                )
            }
            OutlinedTextField(
                value = composerText,
                onValueChange = { composerText = it },
                placeholder = {
                    Text(
                        text = if (bot.duplexEnabled) "Speak or type for Duplex Voice..." else "Message ${bot.name}...",
                        color = colors.muted,
                    )
                },
                maxLines = 4,
                modifier = Modifier.weight(1f),
                shape = RoundedCornerShape(16.dp),
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = colors.hairlineStrong,
                    unfocusedBorderColor = colors.hairline,
                    focusedTextColor = colors.ink,
                    unfocusedTextColor = colors.ink,
                    focusedContainerColor = colors.surface2,
                    unfocusedContainerColor = colors.surface2,
                ),
            )
            IconButton(
                onClick = {
                    val text = composerText
                    val imgs = pendingImages.toList()
                    if (text.isNotBlank() || imgs.isNotEmpty()) {
                        composerText = ""
                        pendingImages.clear()
                        viewModel.sendMessage(bot.id, text, imgs)
                    }
                },
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .background(colors.accent),
            ) {
                Icon(
                    imageVector = Icons.AutoMirrored.Rounded.Send,
                    contentDescription = "Send",
                    tint = colors.accentInk,
                    modifier = Modifier.size(20.dp),
                )
            }
        }
    }

    if (showInspector) {
        val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        ModalBottomSheet(
            onDismissRequest = { showInspector = false },
            sheetState = sheetState,
            containerColor = colors.surface1,
        ) {
            BotInspectorSheetContent(
                bot = bot,
                state = state,
                viewModel = viewModel,
                onOpenFullscreenVm = {
                    showFullscreenVm = true
                },
            )
        }
    }

    if (showFullscreenVm) {
        FullscreenCloudVmDialog(
            bot = bot,
            state = state,
            viewModel = viewModel,
            onDismiss = { showFullscreenVm = false },
        )
    }
}

@Composable
private fun MessageBubble(
    message: ChatMessageItem,
    onPlayVoice: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val isUser = message.role == "user"
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = if (isUser) Arrangement.End else Arrangement.Start,
    ) {
        Column(
            modifier = Modifier
                .widthIn(max = 310.dp)
                .clip(
                    RoundedCornerShape(
                        topStart = 16.dp,
                        topEnd = 16.dp,
                        bottomStart = if (isUser) 16.dp else 4.dp,
                        bottomEnd = if (isUser) 4.dp else 16.dp,
                    ),
                )
                .background(if (isUser) colors.accent else colors.surface1)
                .border(
                    width = 1.dp,
                    color = if (isUser) colors.accent else colors.hairline,
                    shape = RoundedCornerShape(
                        topStart = 16.dp,
                        topEnd = 16.dp,
                        bottomStart = if (isUser) 16.dp else 4.dp,
                        bottomEnd = if (isUser) 4.dp else 16.dp,
                    ),
                )
                .padding(horizontal = 13.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (message.attachedImageDataUris.isNotEmpty()) {
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    message.attachedImageDataUris.forEach { uri ->
                        val bmp = remember(uri) { decodeDataUriBitmap(uri) }
                        if (bmp != null) {
                            Image(
                                bitmap = bmp,
                                contentDescription = "Sent image",
                                contentScale = ContentScale.Crop,
                                modifier = Modifier
                                    .size(92.dp)
                                    .clip(RoundedCornerShape(10.dp)),
                            )
                        }
                    }
                }
            }

            val sanitized = remember(isUser, message.content, message.reasoningContent) {
                if (isUser) null else AssistantTurnSanitizer.sanitize(message.content, message.reasoningContent)
            }
            val reasoningText = if (isUser) message.reasoningContent else sanitized?.reasoningContent
            var showThinking by remember(message.id) { mutableStateOf(false) }

            if (!reasoningText.isNullOrBlank()) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(colors.surface2)
                        .border(1.dp, colors.hairline, RoundedCornerShape(10.dp))
                        .clickable { showThinking = !showThinking }
                        .padding(horizontal = 10.dp, vertical = 7.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        text = if (showThinking) "▾ Thinking" else "▸ Thinking",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.muted,
                    )
                    if (showThinking) {
                        Text(
                            text = reasoningText,
                            style = MaterialTheme.typography.bodySmall,
                            color = colors.muted,
                        )
                    }
                }
            }

            if (isUser) {
                Text(
                    text = message.content,
                    style = MaterialTheme.typography.bodyMedium,
                    color = colors.accentInk,
                )
            } else {
                val cleanedContent = sanitized?.content.orEmpty()
                val displayText = if (message.isStreaming && cleanedContent.isBlank()) {
                    "Thinking..."
                } else if (message.isStreaming) {
                    "$cleanedContent ▍"
                } else {
                    cleanedContent
                }
                if (displayText.isNotBlank()) {
                    MarkdownView(markdown = displayText, textColor = colors.ink)
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = if (message.isStreaming) "Streaming..." else message.timestampLabel,
                    style = MaterialTheme.typography.labelSmall,
                    color = if (isUser) colors.accentInk.copy(alpha = 0.72f) else colors.muted,
                )
                if (!isUser && !message.isStreaming) {
                    Text(
                        text = "Speak",
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.infoInk,
                        modifier = Modifier.clickable(onClick = onPlayVoice),
                    )
                }
            }
        }
    }
}

@Composable
private fun BotInspectorSheetContent(
    bot: BotProfile,
    state: EignaUiState,
    viewModel: EignaViewModel,
    onOpenFullscreenVm: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val subBots = remember(state.bots, bot.id) { BotTopology.subBotsFor(state.bots, bot.id) }
    var selectedTab by remember(bot.id, bot.isGroup) { mutableIntStateOf(0) }
    val subBotsTitle = I18n.t(state.language, "botPanel.tabs.subBots")
    val tabs = if (bot.isGroup) {
        listOf("Routines", "Voice", "Skills")
    } else {
        listOf(
            "Cloud VM",
            if (subBots.isNotEmpty()) "$subBotsTitle (${subBots.size})" else subBotsTitle,
            "Routines",
            "Voice",
            "Skills",
        )
    }
    val safeTab = selectedTab.coerceIn(0, tabs.lastIndex)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(bottom = 24.dp),
    ) {
        Text(
            text = "${bot.name} Inspector",
            style = MaterialTheme.typography.titleLarge,
            color = colors.ink,
            modifier = Modifier.padding(horizontal = 18.dp, vertical = 6.dp),
        )
        if (bot.isGroup) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp, vertical = 4.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(colors.surface2)
                    .border(1.dp, colors.hairline, RoundedCornerShape(10.dp))
                    .padding(horizontal = 10.dp, vertical = 8.dp),
            ) {
                Text(
                    text = I18n.t(state.language, "botPanel.subBots.groupNoVmNote"),
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.muted,
                )
            }
            TabRow(
                selectedTabIndex = safeTab,
                containerColor = colors.surface1,
                contentColor = colors.ink,
            ) {
                tabs.forEachIndexed { idx, title ->
                    Tab(
                        selected = safeTab == idx,
                        onClick = { selectedTab = idx },
                        text = { Text(title, style = MaterialTheme.typography.labelMedium) },
                    )
                }
            }
        } else {
            ScrollableTabRow(
                selectedTabIndex = safeTab,
                containerColor = colors.surface1,
                contentColor = colors.ink,
                edgePadding = 12.dp,
            ) {
                tabs.forEachIndexed { idx, title ->
                    Tab(
                        selected = safeTab == idx,
                        onClick = { selectedTab = idx },
                        text = { Text(title, style = MaterialTheme.typography.labelMedium) },
                    )
                }
            }
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .height(480.dp)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (bot.isGroup) {
                when (safeTab) {
                    0 -> BotRoutinesInspectorTab(bot = bot, state = state, viewModel = viewModel)
                    1 -> BotVoiceInspectorTab(bot = bot, state = state, viewModel = viewModel)
                    else -> BotSkillsConfigTab(bot = bot, state = state, viewModel = viewModel)
                }
            } else {
                when (safeTab) {
                    0 -> CloudVmInspectorTab(
                        bot = bot,
                        state = state,
                        viewModel = viewModel,
                        onOpenFullscreenVm = onOpenFullscreenVm,
                    )
                    1 -> SubBotsInspectorTab(bot = bot, subBots = subBots, state = state)
                    2 -> BotRoutinesInspectorTab(bot = bot, state = state, viewModel = viewModel)
                    3 -> BotVoiceInspectorTab(bot = bot, state = state, viewModel = viewModel)
                    else -> BotSkillsConfigTab(bot = bot, state = state, viewModel = viewModel)
                }
            }
        }
    }
}

@Composable
private fun SubBotsInspectorTab(
    bot: BotProfile,
    subBots: List<BotProfile>,
    state: EignaUiState,
) {
    val colors = LocalEignaColors.current
    val vmKind = if (bot.cloudEnabled) "Cloud VM" else "Local VM"
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(colors.surface2)
            .border(1.dp, colors.hairline, RoundedCornerShape(12.dp))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = I18n.t(state.language, "botPanel.subBots.title"),
                style = MaterialTheme.typography.titleSmall,
                color = colors.ink,
            )
            StatusPill(
                text = "${subBots.size}",
                background = colors.surface1,
                foreground = colors.soft,
            )
            Spacer(modifier = Modifier.weight(1f))
            StatusPill(
                text = I18n.t(state.language, "botPanel.subBots.sharedVmChip"),
                background = colors.infoBg,
                foreground = colors.infoInk,
            )
        }
        Text(
            text = I18n.t(
                state.language,
                "botPanel.subBots.sharedVmBanner",
                mapOf("bot" to bot.name, "vm" to vmKind),
            ),
            style = MaterialTheme.typography.bodySmall,
            color = colors.muted,
        )
    }

    if (subBots.isEmpty()) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .background(colors.surface2)
                .border(1.dp, colors.hairline, RoundedCornerShape(12.dp))
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                text = I18n.t(state.language, "botPanel.subBots.emptyTitle"),
                style = MaterialTheme.typography.titleSmall,
                color = colors.ink,
            )
            Text(
                text = I18n.t(state.language, "botPanel.subBots.emptyBody"),
                style = MaterialTheme.typography.bodySmall,
                color = colors.muted,
            )
        }
        return
    }

    subBots.forEach { sub ->
        val normalizedStatus = sub.status.lowercase()
        val (statusLabel, statusBg, statusFg) = when (normalizedStatus) {
            "working", "running" -> Triple(
                I18n.t(state.language, "botPanel.subBots.working"),
                colors.warnBg,
                colors.warnInk,
            )
            "error" -> Triple(
                I18n.t(state.language, "botPanel.subBots.error"),
                colors.dangerBg,
                colors.dangerInk,
            )
            else -> Triple(
                I18n.t(state.language, "botPanel.subBots.idle"),
                colors.okBg,
                colors.okInk,
            )
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .background(colors.surface2)
                .border(1.dp, colors.hairline, RoundedCornerShape(12.dp))
                .padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                BotAvatarBadge(name = sub.name, isGroup = false, isOrchestrator = false, size = 32.dp)
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = sub.name,
                        style = MaterialTheme.typography.titleSmall,
                        color = colors.ink,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = sub.role,
                        style = MaterialTheme.typography.labelSmall,
                        color = colors.muted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                StatusPill(text = statusLabel, background = statusBg, foreground = statusFg)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                StatusPill(
                    text = sub.modelId,
                    background = colors.surface1,
                    foreground = colors.soft,
                )
                StatusPill(
                    text = I18n.t(state.language, "botPanel.subBots.sharedVmChip"),
                    background = colors.infoBg,
                    foreground = colors.infoInk,
                )
            }
            val snippet = sub.lastPreview.takeIf { it.isNotBlank() }
                ?: I18n.t(state.language, "botPanel.subBots.noMessagesYet")
            Text(
                text = AssistantTurnSanitizer.sanitize(snippet, null).content.ifBlank { snippet },
                style = MaterialTheme.typography.bodySmall,
                color = colors.soft,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun CloudVmInspectorTab(
    bot: BotProfile,
    state: EignaUiState,
    viewModel: EignaViewModel,
    onOpenFullscreenVm: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val vm = state.vmInspector
    var subMode by remember { mutableIntStateOf(0) } // 0=Screen, 1=Terminal, 2=Files, 3=Vault
    var terminalInput by remember { mutableStateOf("") }
    var vmTextInput by remember { mutableStateOf("") }
    var viewportSize by remember { mutableStateOf(IntSize.Zero) }

    // Power & controls toolbar
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        StatusPill(
            text = "VM: ${vm.powerState}",
            background = if (vm.powerState == "awake") colors.okBg else colors.surface2,
            foreground = if (vm.powerState == "awake") colors.okInk else colors.muted,
        )
        Spacer(modifier = Modifier.weight(1f))
        OutlinedButton(
            onClick = {
                if (vm.powerState == "awake") viewModel.pauseCloudVm(bot.id) else viewModel.wakeCloudVm(bot.id)
            },
            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
        ) {
            Text(if (vm.powerState == "awake") "Pause" else "Wake", style = MaterialTheme.typography.labelSmall)
        }
        OutlinedButton(
            onClick = { viewModel.openChannelPairing(botId = bot.id, channel = "whatsapp") },
            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
        ) {
            Text("Channels", style = MaterialTheme.typography.labelSmall)
        }
        OutlinedButton(
            onClick = { viewModel.openZedInCloudVm(bot.id) },
            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
        ) {
            Text("Open Zed", style = MaterialTheme.typography.labelSmall)
        }
    }

    // Sub-panel pills: Screen | Terminal | Files | Vault
    Row(
        modifier = Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        listOf("Screen", "Terminal", "Files", "Vault").forEachIndexed { idx, label ->
            val active = subMode == idx
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(10.dp))
                    .background(if (active) colors.accent else colors.surface2)
                    .clickable {
                        subMode = idx
                        if (idx == 0) viewModel.refreshCloudVmScreen(bot.id)
                        if (idx == 2) viewModel.listCloudVmFiles(bot.id)
                    }
                    .padding(horizontal = 12.dp, vertical = 6.dp),
            ) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelMedium,
                    color = if (active) colors.accentInk else colors.soft,
                )
            }
        }
    }

    if (!vm.statusBanner.isNullOrBlank()) {
        Text(
            text = vm.statusBanner,
            style = MaterialTheme.typography.bodySmall,
            color = colors.infoInk,
        )
    }

    when (subMode) {
        0 -> {
            // Live Cloud VM Screen + aspect-fit touch mapping + crisp emerald tap ring + Fullscreen button
            val bitmap = remember(vm.snapshot?.imageB64) {
                vm.snapshot?.imageB64?.takeIf { it.isNotBlank() }?.let(::decodeBase64Bitmap)
            }
            var tapRingOffset by remember { mutableStateOf<Offset?>(null) }
            LaunchedEffect(tapRingOffset) {
                if (tapRingOffset != null) {
                    delay(450)
                    tapRingOffset = null
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(16f / 10f)
                    .clip(RoundedCornerShape(12.dp))
                    .background(colors.canvas)
                    .border(
                        width = if (vm.takenOver) 2.dp else 1.dp,
                        color = if (vm.takenOver) colors.okInk else colors.hairlineStrong,
                        shape = RoundedCornerShape(12.dp),
                    )
                    .onSizeChanged { viewportSize = it }
                    .pointerInput(bot.id, viewportSize) {
                        detectTapGestures { offset ->
                            tapRingOffset = offset
                            viewModel.tapCloudVmScreen(
                                botId = bot.id,
                                localX = offset.x,
                                localY = offset.y,
                                viewportWidth = viewportSize.width.toFloat(),
                                viewportHeight = viewportSize.height.toFloat(),
                            )
                        }
                    },
                contentAlignment = Alignment.Center,
            ) {
                if (bitmap != null) {
                    Image(
                        bitmap = bitmap,
                        contentDescription = "Cloud VM screen",
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    Text(
                        text = "Tap Refresh or Wake to view isolated Cloud VM screen",
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.muted,
                        modifier = Modifier.padding(16.dp),
                    )
                }

                tapRingOffset?.let { ring ->
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        drawCircle(
                            color = Color(0x3810B981),
                            radius = 12.dp.toPx(),
                            center = ring,
                        )
                        drawCircle(
                            color = Color(0xFF10B981),
                            radius = 12.dp.toPx(),
                            center = ring,
                            style = Stroke(width = 2.dp.toPx()),
                        )
                    }
                }

                if (vm.sendingInput) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.BottomEnd)
                            .padding(8.dp)
                            .clip(RoundedCornerShape(999.dp))
                            .background(colors.canvas.copy(alpha = 0.85f))
                            .border(1.dp, Color(0xFF10B981), RoundedCornerShape(999.dp))
                            .padding(horizontal = 8.dp, vertical = 3.dp),
                    ) {
                        Text("Sending click...", style = MaterialTheme.typography.labelSmall, color = Color(0xFFA7F3D0))
                    }
                }

                // Floating ⤢ Fullscreen button
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(8.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(colors.canvas.copy(alpha = 0.82f))
                        .border(1.dp, colors.hairlineStrong, RoundedCornerShape(8.dp))
                        .clickable(onClick = onOpenFullscreenVm)
                        .padding(horizontal = 8.dp, vertical = 5.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Fullscreen,
                            contentDescription = "Fullscreen",
                            tint = colors.ink,
                            modifier = Modifier.size(16.dp),
                        )
                        Text("⤢ Fullscreen", style = MaterialTheme.typography.labelSmall, color = colors.ink)
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(
                    onClick = { viewModel.toggleVmTakeOver() },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (vm.takenOver) colors.okBg else colors.accent,
                        contentColor = if (vm.takenOver) colors.okInk else colors.accentInk,
                    ),
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Text(if (vm.takenOver) "Give back" else "Take over")
                }
                OutlinedButton(
                    onClick = { viewModel.refreshCloudVmScreen(bot.id) },
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Icon(Icons.Rounded.Refresh, contentDescription = "Refresh", modifier = Modifier.size(16.dp))
                }
                OutlinedButton(
                    onClick = onOpenFullscreenVm,
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("⤢ Fullscreen", style = MaterialTheme.typography.labelSmall)
                }
            }

            if (vm.takenOver) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedTextField(
                        value = vmTextInput,
                        onValueChange = { vmTextInput = it },
                        singleLine = true,
                        placeholder = { Text("Type text or https:// URL...", color = colors.muted) },
                        modifier = Modifier.weight(1f),
                        shape = RoundedCornerShape(10.dp),
                    )
                    Button(
                        onClick = {
                            val trimmed = vmTextInput.trim()
                            if (trimmed.startsWith("http://") || trimmed.startsWith("https://")) {
                                viewModel.sendCloudVmTextOrKey(bot.id, url = trimmed)
                            } else if (trimmed.isNotEmpty()) {
                                viewModel.sendCloudVmTextOrKey(bot.id, text = trimmed)
                            }
                            vmTextInput = ""
                        },
                        shape = RoundedCornerShape(10.dp),
                    ) {
                        Text("Send")
                    }
                }
            }
        }

        1 -> {
            // Terminal
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(210.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(colors.canvas)
                    .border(1.dp, colors.hairline, RoundedCornerShape(12.dp))
                    .padding(10.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                Text(
                    text = vm.terminalOutput.ifBlank { "${vm.cwd}$ Ready for shell commands." },
                    style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                    color = colors.soft,
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = terminalInput,
                    onValueChange = { terminalInput = it },
                    singleLine = true,
                    placeholder = { Text("ls -la /workspace", color = colors.muted) },
                    modifier = Modifier.weight(1f),
                    shape = RoundedCornerShape(10.dp),
                )
                Button(
                    onClick = {
                        viewModel.runCloudVmTerminal(bot.id, terminalInput)
                        terminalInput = ""
                    },
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("Run")
                }
            }
        }

        2 -> {
            // Files
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(vm.cwd, style = MaterialTheme.typography.labelMedium, color = colors.muted)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { viewModel.listCloudVmFiles(bot.id) }) {
                        Text("Refresh", style = MaterialTheme.typography.labelSmall)
                    }
                    OutlinedButton(onClick = { viewModel.wipeCloudVmFiles(bot.id) }) {
                        Text("Wipe", color = colors.dangerInk, style = MaterialTheme.typography.labelSmall)
                    }
                }
            }
            if (vm.files.isEmpty()) {
                Text("No files loaded yet. Tap Refresh to inspect /workspace.", style = MaterialTheme.typography.bodySmall, color = colors.muted)
            } else {
                vm.files.forEach { entry ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(colors.surface2)
                            .clickable {
                                if (entry.isDir) {
                                    val next = listOf(vm.currentPath, entry.name).filter { it.isNotBlank() }.joinToString("/")
                                    viewModel.listCloudVmFiles(bot.id, next)
                                } else {
                                    viewModel.readCloudVmFile(bot.id, entry.name)
                                }
                            }
                            .padding(horizontal = 12.dp, vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(Icons.Rounded.Folder, contentDescription = null, tint = colors.muted, modifier = Modifier.size(16.dp))
                        Text(entry.name, style = MaterialTheme.typography.bodyMedium, color = colors.ink, modifier = Modifier.weight(1f))
                        Text(if (entry.isDir) "dir" else "${entry.size} B", style = MaterialTheme.typography.labelSmall, color = colors.muted)
                    }
                }
            }
            if (!vm.previewFileName.isNullOrBlank()) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(colors.canvas)
                        .border(1.dp, colors.hairline, RoundedCornerShape(10.dp))
                        .padding(10.dp),
                ) {
                    Text(vm.previewFileName, style = MaterialTheme.typography.labelMedium, color = colors.ink)
                    Text(
                        text = vm.previewFileContent.orEmpty(),
                        style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                        color = colors.soft,
                    )
                }
            }
        }

        3 -> {
            // Vault sync
            Text(
                text = "Zero-Knowledge Vault (${state.vaultSecrets.size} secret(s) sealed in Android Keystore)",
                style = MaterialTheme.typography.bodyMedium,
                color = colors.soft,
            )
            Text(
                text = "Sync injects only environment keys into /run/eigna-vault.env inside this Bot's isolated microVM.",
                style = MaterialTheme.typography.bodySmall,
                color = colors.muted,
            )
            Button(
                onClick = { viewModel.syncVaultToVm(bot.id) },
                colors = ButtonDefaults.buttonColors(containerColor = colors.accent, contentColor = colors.accentInk),
                shape = RoundedCornerShape(12.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Sync Vault to Cloud VM")
            }
        }
    }
}

@Composable
private fun FullscreenCloudVmDialog(
    bot: BotProfile,
    state: EignaUiState,
    viewModel: EignaViewModel,
    onDismiss: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val vm = state.vmInspector
    var viewportSize by remember { mutableStateOf(IntSize.Zero) }
    var tapRingOffset by remember { mutableStateOf<Offset?>(null) }
    val bitmap = remember(vm.snapshot?.imageB64) {
        vm.snapshot?.imageB64?.takeIf { it.isNotBlank() }?.let(::decodeBase64Bitmap)
    }

    LaunchedEffect(bot.id) {
        viewModel.enableVmTakeOver()
    }
    LaunchedEffect(tapRingOffset) {
        if (tapRingOffset != null) {
            delay(450)
            tapRingOffset = null
        }
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(colors.canvas)
                .padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "${bot.name} · Fullscreen Cloud VM",
                    style = MaterialTheme.typography.titleMedium,
                    color = colors.ink,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { viewModel.openZedInCloudVm(bot.id) }) {
                        Text("Open Zed", style = MaterialTheme.typography.labelSmall)
                    }
                    IconButton(onClick = onDismiss) {
                        Icon(Icons.Rounded.FullscreenExit, contentDescription = "Exit Fullscreen", tint = colors.ink)
                    }
                }
            }

            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(colors.surface1)
                    .border(
                        width = if (vm.takenOver) 2.dp else 1.dp,
                        color = if (vm.takenOver) colors.okInk else colors.hairlineStrong,
                        shape = RoundedCornerShape(12.dp),
                    )
                    .onSizeChanged { viewportSize = it }
                    .pointerInput(bot.id, viewportSize) {
                        detectTapGestures { offset ->
                            tapRingOffset = offset
                            viewModel.tapCloudVmScreen(
                                botId = bot.id,
                                localX = offset.x,
                                localY = offset.y,
                                viewportWidth = viewportSize.width.toFloat(),
                                viewportHeight = viewportSize.height.toFloat(),
                            )
                        }
                    },
                contentAlignment = Alignment.Center,
            ) {
                if (bitmap != null) {
                    Image(
                        bitmap = bitmap,
                        contentDescription = "Fullscreen Cloud VM",
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    Text("Cloud VM framebuffer loading...", color = colors.muted)
                }

                tapRingOffset?.let { ring ->
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        drawCircle(
                            color = Color(0x3810B981),
                            radius = 12.dp.toPx(),
                            center = ring,
                        )
                        drawCircle(
                            color = Color(0xFF10B981),
                            radius = 12.dp.toPx(),
                            center = ring,
                            style = Stroke(width = 2.dp.toPx()),
                        )
                    }
                }

                if (vm.sendingInput) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .padding(10.dp)
                            .clip(RoundedCornerShape(999.dp))
                            .background(colors.canvas.copy(alpha = 0.85f))
                            .border(1.dp, Color(0xFF10B981), RoundedCornerShape(999.dp))
                            .padding(horizontal = 10.dp, vertical = 4.dp),
                    ) {
                        Text("Sending click...", style = MaterialTheme.typography.labelSmall, color = Color(0xFFA7F3D0))
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(
                    onClick = { viewModel.toggleVmTakeOver() },
                    modifier = Modifier.weight(1f),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (vm.takenOver) colors.okBg else colors.accent,
                        contentColor = if (vm.takenOver) colors.okInk else colors.accentInk,
                    ),
                ) {
                    Text(if (vm.takenOver) "Give back" else "Take over")
                }
                OutlinedButton(onClick = { viewModel.refreshCloudVmScreen(bot.id) }) {
                    Text("Refresh")
                }
                OutlinedButton(onClick = onDismiss) {
                    Text("Exit")
                }
            }
        }
    }
}

@Composable
private fun BotRoutinesInspectorTab(
    bot: BotProfile,
    state: EignaUiState,
    viewModel: EignaViewModel,
) {
    val colors = LocalEignaColors.current
    var instruction by remember { mutableStateOf("") }
    var selectedCron by remember { mutableStateOf("0 9 * * 1-5") }
    var runInCloud by remember { mutableStateOf(true) }

    val botRoutines = state.routines.filter { it.botId == bot.id || it.groupId == bot.id }
    val presets = listOf(
        "Every 30m" to "*/30 * * * *",
        "Hourly" to "0 * * * *",
        "Daily 9:00" to "0 9 * * *",
        "Weekdays 8:30" to "30 8 * * 1-5",
    )

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(colors.surface2)
            .border(1.dp, colors.hairline, RoundedCornerShape(14.dp))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text("Schedule 24/7 Cloud Routine", style = MaterialTheme.typography.titleMedium, color = colors.ink)
        OutlinedTextField(
            value = instruction,
            onValueChange = { instruction = it },
            placeholder = { Text("Check Gmail and summarize urgent threads", color = colors.muted) },
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(10.dp),
        )
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            presets.forEach { (label, cron) ->
                val active = selectedCron == cron
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .background(if (active) colors.accent else colors.surface1)
                        .border(1.dp, colors.hairline, RoundedCornerShape(999.dp))
                        .clickable { selectedCron = cron }
                        .padding(horizontal = 10.dp, vertical = 5.dp),
                ) {
                    Text(label, style = MaterialTheme.typography.labelSmall, color = if (active) colors.accentInk else colors.soft)
                }
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("24/7 Cloud execution", style = MaterialTheme.typography.bodyMedium, color = colors.soft)
            Switch(checked = runInCloud, onCheckedChange = { runInCloud = it })
        }
        Button(
            onClick = {
                viewModel.createRoutine(
                    botId = bot.id,
                    title = instruction.take(44),
                    instruction = instruction,
                    cron = selectedCron,
                    runInCloud = runInCloud,
                )
                instruction = ""
            },
            enabled = instruction.isNotBlank(),
            modifier = Modifier.fillMaxWidth(),
            colors = ButtonDefaults.buttonColors(containerColor = colors.accent, contentColor = colors.accentInk),
            shape = RoundedCornerShape(10.dp),
        ) {
            Text("Save Routine")
        }
    }

    botRoutines.forEach { routine ->
        RoutineCardRow(
            routine = routine,
            onToggleCloud = { viewModel.toggleRoutineCloud(routine) },
            onToggleEnabled = { viewModel.toggleRoutineEnabled(routine) },
            onRunNow = { viewModel.runRoutineNow(routine.id) },
            onDelete = { viewModel.deleteRoutine(routine.id) },
        )
    }

    if (state.routineRuns.isNotEmpty()) {
        Text("RECENT RUNS", style = MaterialTheme.typography.labelSmall, color = colors.muted)
        state.routineRuns.take(5).forEach { run ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(colors.surface2)
                    .padding(10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(run.summary.ifBlank { run.routineId }, style = MaterialTheme.typography.bodySmall, color = colors.ink, modifier = Modifier.weight(1f))
                StatusPill(text = run.status, background = colors.okBg, foreground = colors.okInk)
            }
        }
    }
}

@Composable
private fun RoutineCardRow(
    routine: CloudRoutine,
    onToggleCloud: () -> Unit,
    onToggleEnabled: () -> Unit,
    onRunNow: () -> Unit,
    onDelete: () -> Unit,
) {
    val colors = LocalEignaColors.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(colors.surface2)
            .border(1.dp, colors.hairline, RoundedCornerShape(14.dp))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(routine.title, style = MaterialTheme.typography.titleMedium, color = colors.ink, modifier = Modifier.weight(1f))
            StatusPill(
                text = if (routine.runInCloud) "24/7 Cloud" else "Local",
                background = if (routine.runInCloud) colors.infoBg else colors.surface1,
                foreground = if (routine.runInCloud) colors.infoInk else colors.muted,
                modifier = Modifier.clickable(onClick = onToggleCloud),
            )
        }
        Text(routine.instruction, style = MaterialTheme.typography.bodySmall, color = colors.soft)
        Text("Schedule: ${routine.cron} · ${routine.nextRunAt ?: "Active"}", style = MaterialTheme.typography.labelSmall, color = colors.muted)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onRunNow, contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)) {
                Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(14.dp))
                Text(" Run now", style = MaterialTheme.typography.labelSmall)
            }
            OutlinedButton(onClick = onToggleEnabled, contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)) {
                Text(if (routine.enabled) "Pause" else "Resume", style = MaterialTheme.typography.labelSmall)
            }
            IconButton(onClick = onDelete, modifier = Modifier.size(32.dp)) {
                Icon(Icons.Rounded.Delete, contentDescription = "Delete routine", tint = colors.dangerInk, modifier = Modifier.size(16.dp))
            }
        }
    }
}

@Composable
private fun BotVoiceInspectorTab(
    bot: BotProfile,
    state: EignaUiState,
    viewModel: EignaViewModel,
) {
    val colors = LocalEignaColors.current
    var cloneName by remember { mutableStateOf("") }
    val micPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) {
            viewModel.startRecordingVoiceClone(cloneName)
        }
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(colors.surface2)
            .padding(14.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text("Duplex Voice Mode", style = MaterialTheme.typography.titleMedium, color = colors.ink)
            Text("Powered by kata-voice-duplex-v1", style = MaterialTheme.typography.bodySmall, color = colors.muted)
        }
        Switch(checked = bot.duplexEnabled, onCheckedChange = { viewModel.toggleBotDuplexVoice(bot.id) })
    }

    Text("BOT VOICE", style = MaterialTheme.typography.labelSmall, color = colors.muted)
    state.voices.forEach { voice ->
        val selected = bot.voiceId == voice.id
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .background(if (selected) colors.surface3 else colors.surface2)
                .border(1.dp, if (selected) colors.accent else colors.hairline, RoundedCornerShape(12.dp))
                .clickable { viewModel.selectBotVoice(bot.id, voice.id) }
                .padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(voice.name, style = MaterialTheme.typography.titleMedium, color = colors.ink)
                Text("${voice.description} · ${voice.language}", style = MaterialTheme.typography.bodySmall, color = colors.muted)
            }
            OutlinedButton(
                onClick = { viewModel.previewVoice(voice.id) },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text(if (state.isPlayingVoiceId == voice.id) "Playing" else "Preview", style = MaterialTheme.typography.labelSmall)
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(colors.surface2)
            .border(1.dp, colors.hairline, RoundedCornerShape(14.dp))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text("Clone Owner Voice", style = MaterialTheme.typography.titleMedium, color = colors.ink)
        OutlinedTextField(
            value = cloneName,
            onValueChange = { cloneName = it },
            singleLine = true,
            placeholder = { Text("Voice label (e.g. Executive Studio)", color = colors.muted) },
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(10.dp),
        )
        Button(
            onClick = {
                if (state.isRecordingVoice) {
                    viewModel.stopRecordingVoiceClone()
                } else {
                    micPermissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
                }
            },
            modifier = Modifier.fillMaxWidth(),
            colors = ButtonDefaults.buttonColors(
                containerColor = if (state.isRecordingVoice) colors.dangerBg else colors.accent,
                contentColor = if (state.isRecordingVoice) colors.dangerInk else colors.accentInk,
            ),
            shape = RoundedCornerShape(10.dp),
        ) {
            Icon(
                imageVector = if (state.isRecordingVoice) Icons.Rounded.Stop else Icons.Rounded.Mic,
                contentDescription = null,
                modifier = Modifier.size(16.dp),
            )
            Text(if (state.isRecordingVoice) " Stop recording" else " Record 6s sample & Clone")
        }
        if (!state.voiceStatusMessage.isNullOrBlank()) {
            Text(state.voiceStatusMessage, style = MaterialTheme.typography.bodySmall, color = colors.infoInk)
        }
    }
}

@Composable
private fun BotSkillsConfigTab(
    bot: BotProfile,
    state: EignaUiState,
    viewModel: EignaViewModel,
) {
    val colors = LocalEignaColors.current
    var selectedModel by remember(bot.id) { mutableStateOf(bot.modelId) }
    var prompt by remember(bot.id) { mutableStateOf(bot.systemPrompt) }
    var skillsRaw by remember(bot.id) { mutableStateOf(bot.skills.joinToString(", ")) }

    Text("MODEL BINDING", style = MaterialTheme.typography.labelSmall, color = colors.muted)
    Row(
        modifier = Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        state.models.forEach { model ->
            val active = selectedModel == model.id
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(999.dp))
                    .background(if (active) colors.accent else colors.surface2)
                    .clickable { selectedModel = model.id }
                    .padding(horizontal = 12.dp, vertical = 6.dp),
            ) {
                Text(model.name, style = MaterialTheme.typography.labelSmall, color = if (active) colors.accentInk else colors.soft)
            }
        }
    }

    Text("SYSTEM INSTRUCTIONS", style = MaterialTheme.typography.labelSmall, color = colors.muted)
    OutlinedTextField(
        value = prompt,
        onValueChange = { prompt = it },
        minLines = 3,
        maxLines = 5,
        placeholder = { Text("Define specialist instructions and guardrails...", color = colors.muted) },
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(10.dp),
    )

    Text("SLASH SKILLS", style = MaterialTheme.typography.labelSmall, color = colors.muted)
    OutlinedTextField(
        value = skillsRaw,
        onValueChange = { skillsRaw = it },
        singleLine = true,
        placeholder = { Text("/brief, /review, /zed", color = colors.muted) },
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(10.dp),
    )

    Button(
        onClick = {
            val skills = skillsRaw.split(',').map { it.trim() }.filter { it.isNotEmpty() }
            viewModel.updateBotConfig(bot.id, selectedModel, prompt, skills)
        },
        modifier = Modifier.fillMaxWidth(),
        colors = ButtonDefaults.buttonColors(containerColor = colors.accent, contentColor = colors.accentInk),
        shape = RoundedCornerShape(10.dp),
    ) {
        Text("Save Bot Config")
    }
}

private fun decodeDataUriBitmap(dataUri: String): ImageBitmap? {
    val clean = dataUri.substringAfter("base64,", "")
    return decodeBase64Bitmap(clean)
}

private fun decodeBase64Bitmap(rawB64: String): ImageBitmap? = runCatching {
    val bytes = Base64.decode(rawB64.trim(), Base64.DEFAULT)
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
}.getOrNull()
