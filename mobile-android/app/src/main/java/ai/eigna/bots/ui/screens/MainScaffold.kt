package ai.eigna.bots.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.ChatBubbleOutline
import androidx.compose.material.icons.rounded.Extension
import androidx.compose.material.icons.rounded.NotificationsActive
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import ai.eigna.bots.core.EignaUiState
import ai.eigna.bots.core.EignaViewModel
import ai.eigna.bots.core.I18n
import ai.eigna.bots.ui.components.ChannelPairingSheet
import ai.eigna.bots.ui.components.OnboardingDialog
import ai.eigna.bots.ui.components.WhatsNewDialog
import ai.eigna.bots.ui.theme.LocalEignaColors

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainScaffold(
    state: EignaUiState,
    viewModel: EignaViewModel,
) {
    val colors = LocalEignaColors.current
    var selectedTab by remember { mutableIntStateOf(0) }
    var showForgeSheet by remember { mutableStateOf(false) }
    var forgeInitialModelId by remember { mutableStateOf("eigna-base") }
    val snackbarHostState = remember { SnackbarHostState() }

    LaunchedEffect(state.toastMessage) {
        val msg = state.toastMessage
        if (!msg.isNullOrBlank()) {
            snackbarHostState.showSnackbar(msg)
            viewModel.clearToast()
        }
    }

    val activeBot = state.selectedBotId?.let { id -> state.bots.firstOrNull { it.id == id } }

    if (activeBot != null) {
        ChatDetailScreen(
            bot = activeBot,
            state = state,
            viewModel = viewModel,
            onBack = { viewModel.selectBot(null) },
        )
    } else {
        Scaffold(
            containerColor = colors.canvas,
            snackbarHost = { SnackbarHost(hostState = snackbarHostState) },
            bottomBar = {
                NavigationBar(
                    containerColor = colors.surface1,
                    tonalElevation = 0.dp,
                ) {
                    val navItemColors = NavigationBarItemDefaults.colors(
                        selectedIconColor = colors.accentInk,
                        selectedTextColor = colors.ink,
                        indicatorColor = colors.accent,
                        unselectedIconColor = colors.muted,
                        unselectedTextColor = colors.muted,
                    )
                    val lang = state.language
                    NavigationBarItem(
                        selected = selectedTab == 0,
                        onClick = { selectedTab = 0 },
                        icon = { Icon(Icons.Rounded.ChatBubbleOutline, contentDescription = I18n.t(lang, "nav.chats")) },
                        label = { Text(I18n.t(lang, "nav.chats"), style = MaterialTheme.typography.labelSmall) },
                        colors = navItemColors,
                    )
                    NavigationBarItem(
                        selected = selectedTab == 1,
                        onClick = { selectedTab = 1 },
                        icon = { Icon(Icons.Rounded.AutoAwesome, contentDescription = I18n.t(lang, "nav.models")) },
                        label = { Text(I18n.t(lang, "nav.models"), style = MaterialTheme.typography.labelSmall) },
                        colors = navItemColors,
                    )
                    NavigationBarItem(
                        selected = selectedTab == 2,
                        onClick = { selectedTab = 2 },
                        icon = { Icon(Icons.Rounded.Extension, contentDescription = I18n.t(lang, "nav.plugins")) },
                        label = { Text(I18n.t(lang, "nav.plugins"), style = MaterialTheme.typography.labelSmall) },
                        colors = navItemColors,
                    )
                    NavigationBarItem(
                        selected = selectedTab == 3,
                        onClick = { selectedTab = 3 },
                        icon = {
                            BadgedBox(
                                badge = {
                                    if (state.pendingApprovalsCount > 0) {
                                        Badge { Text("${state.pendingApprovalsCount}") }
                                    }
                                },
                            ) {
                                Icon(Icons.Rounded.NotificationsActive, contentDescription = I18n.t(lang, "nav.needsYou"))
                            }
                        },
                        label = { Text(I18n.t(lang, "nav.needsYou"), style = MaterialTheme.typography.labelSmall) },
                        colors = navItemColors,
                    )
                    NavigationBarItem(
                        selected = selectedTab == 4,
                        onClick = { selectedTab = 4 },
                        icon = { Icon(Icons.Rounded.Settings, contentDescription = I18n.t(lang, "nav.settings")) },
                        label = { Text(I18n.t(lang, "nav.settings"), style = MaterialTheme.typography.labelSmall) },
                        colors = navItemColors,
                    )
                }
            },
        ) { innerPadding ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding),
            ) {
                when (selectedTab) {
                    0 -> ChatsScreen(
                        state = state,
                        onSelectBot = { viewModel.selectBot(it) },
                        onTogglePin = { viewModel.toggleBotPin(it) },
                        onRenameBot = { id, name -> viewModel.renameBot(id, name) },
                        onDeleteBot = { viewModel.deleteBot(it) },
                        onToggleHideOrchestrator = { viewModel.toggleHideOrchestrator(it) },
                        onSwitchOrg = { viewModel.switchOrganization(it) },
                        onOpenForge = {
                            forgeInitialModelId = "eigna-base"
                            showForgeSheet = true
                        },
                    )
                    1 -> ModelsScreen(
                        state = state,
                        onSwitchOrg = { viewModel.switchOrganization(it) },
                        onSyncWorkspace = { viewModel.refreshWorkspaceData() },
                        onCreateBotForModel = { model ->
                            forgeInitialModelId = model.id
                            showForgeSheet = true
                        },
                    )
                    2 -> PluginsScreen(
                        state = state,
                        viewModel = viewModel,
                        onNavigateToVmChat = { selectedTab = 0 },
                    )
                    3 -> ApprovalsScreen(
                        state = state,
                        onDecide = { id, approve -> viewModel.decideApproval(id, approve) },
                    )
                    4 -> SettingsScreen(
                        state = state,
                        viewModel = viewModel,
                    )
                }
            }
        }
    }

    // New Bot / Group Forge sheet
    if (showForgeSheet) {
        val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        ModalBottomSheet(
            onDismissRequest = { showForgeSheet = false },
            sheetState = sheetState,
            containerColor = colors.surface1,
        ) {
            BotForgeSheetContent(
                state = state,
                initialModelId = forgeInitialModelId,
                onCreate = { name, role, modelId, prompt, cloudEnabled, isGroup ->
                    viewModel.createBot(
                        name = name,
                        role = role,
                        modelId = modelId,
                        systemPrompt = prompt,
                        cloudEnabled = cloudEnabled,
                        isGroup = isGroup,
                    )
                    showForgeSheet = false
                },
            )
        }
    }

    // Native QR Channel Pairing Sheet (WhatsApp, Signal, Telegram + OpenClaw Pairing Security)
    if (state.channelPairing.open) {
        val pairBotName = state.bots.firstOrNull { it.id == state.channelPairing.botId }?.name ?: "Cloud Bot"
        ChannelPairingSheet(
            pairing = state.channelPairing,
            botName = pairBotName,
            onDismiss = { viewModel.closeChannelPairing() },
            onSelectChannel = { viewModel.selectPairingChannel(it) },
            onRefreshChannels = { viewModel.refreshChannels() },
            onStartPair = { ch, force -> viewModel.startChannelPair(ch, force) },
            onAction = { ch, req -> viewModel.sendChannelAction(ch, req) },
        )
    }

    // 3-step Mobile-native Onboarding (shown after sign-in, never collides with Spotlight)
    if (state.showOnboardingDialog) {
        OnboardingDialog(
            language = state.language,
            flow = state.onboardingFlow,
            onSelectLanguage = { viewModel.setLanguage(it) },
            onNext = { viewModel.onboardingNextStep() },
            onPrev = { viewModel.onboardingPrevStep() },
            onSelectRuntime = { viewModel.onboardingSelectRuntime(it) },
            onUpdateComputerDraft = { name, hostPort, token ->
                viewModel.onboardingUpdateComputerDraft(name, hostPort, token)
            },
            onTestAndPairComputer = { viewModel.onboardingTestAndPairComputer() },
            onToggleBiometric = { viewModel.onboardingToggleBiometric(it) },
            onToggleNotifications = { viewModel.onboardingToggleNotifications(it) },
            onComplete = { viewModel.completeOnboarding() },
        )
    }

    // Strict SemVer #185 What's New Spotlight Modal (ONLY after sign-in and onboarding, ONLY for Minor/Major)
    if (!state.showOnboardingDialog) {
        state.activeWhatsNewSpotlight?.let { spotlight ->
            WhatsNewDialog(
                spotlight = spotlight,
                language = state.language,
                onDismiss = { viewModel.dismissWhatsNewModal() },
                onOpenChangelog = {
                    selectedTab = 4
                    viewModel.setShowChangelogDialog(true)
                },
            )
        }
    }
}

@Composable
private fun BotForgeSheetContent(
    state: EignaUiState,
    initialModelId: String,
    onCreate: (name: String, role: String, modelId: String, prompt: String, cloudEnabled: Boolean, isGroup: Boolean) -> Unit,
) {
    val colors = LocalEignaColors.current
    var name by remember { mutableStateOf("") }
    var role by remember { mutableStateOf("") }
    var prompt by remember { mutableStateOf("") }
    var selectedModel by remember(initialModelId) { mutableStateOf(initialModelId) }
    var cloudEnabled by remember { mutableStateOf(true) }
    var isGroup by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 18.dp, vertical = 12.dp)
            .padding(bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = if (isGroup) "Create Bot Group" else "Create New Bot",
            style = MaterialTheme.typography.titleLarge,
            color = colors.ink,
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Create as Multi-Bot Group", style = MaterialTheme.typography.bodyMedium, color = colors.soft)
            Switch(checked = isGroup, onCheckedChange = { isGroup = it })
        }

        if (!isGroup) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(colors.surface2)
                    .border(1.dp, colors.hairline, RoundedCornerShape(12.dp))
                    .clickable {
                        name = "Secretary Bot"
                        role = "Founder & CEO Second Brain — joined cross-harness memory, call notes, Telegram/LinkedIn relationship map, and daily tasks"
                    }
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        text = "Founder / CEO · Secretary Bot",
                        style = MaterialTheme.typography.labelMedium,
                        color = colors.ink,
                    )
                    Text(
                        text = "Tap to apply template · Joined cross-harness memory",
                        style = MaterialTheme.typography.bodySmall,
                        color = colors.muted,
                    )
                }
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .background(colors.okBg)
                        .padding(horizontal = 8.dp, vertical = 3.dp),
                ) {
                    Text("Template", style = MaterialTheme.typography.labelSmall, color = colors.okInk)
                }
            }
        }

        OutlinedTextField(
            value = name,
            onValueChange = { name = it },
            singleLine = true,
            placeholder = { Text(if (isGroup) "Group name (e.g. Launch War Room)" else "Bot name (e.g. Revenue Analyst)", color = colors.muted) },
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(12.dp),
        )
        OutlinedTextField(
            value = role,
            onValueChange = { role = it },
            singleLine = true,
            placeholder = { Text("Role or focus", color = colors.muted) },
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(12.dp),
        )

        Text("MODEL", style = MaterialTheme.typography.labelSmall, color = colors.muted)
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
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
                    Text(
                        text = model.name,
                        style = MaterialTheme.typography.labelSmall,
                        color = if (active) colors.accentInk else colors.soft,
                    )
                }
            }
        }

        OutlinedTextField(
            value = prompt,
            onValueChange = { prompt = it },
            minLines = 2,
            maxLines = 4,
            placeholder = { Text("Instructions (optional)", color = colors.muted) },
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(12.dp),
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Isolated 24/7 Cloud Bot VM", style = MaterialTheme.typography.bodyMedium, color = colors.soft)
            Switch(checked = cloudEnabled, onCheckedChange = { cloudEnabled = it })
        }

        Button(
            onClick = { onCreate(name, role, selectedModel, prompt, cloudEnabled, isGroup) },
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(12.dp),
            colors = ButtonDefaults.buttonColors(
                containerColor = colors.accent,
                contentColor = colors.accentInk,
            ),
        ) {
            Text(if (isGroup) "Create Group" else "Create Bot")
        }
    }
}
