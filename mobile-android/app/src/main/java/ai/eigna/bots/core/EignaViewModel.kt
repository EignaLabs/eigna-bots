package ai.eigna.bots.core

import android.app.Application
import android.content.Context
import android.net.Uri
import android.util.Base64
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.UUID

data class PendingBrowserHandoff(
    val handoffId: String,
    val codeVerifier: String,
    val provider: String,
)

data class CloudVmInspectorState(
    val botId: String = "",
    val powerState: String = "sleeping",
    val snapshot: CloudVmScreenSnapshot? = null,
    val takenOver: Boolean = false,
    val isLoading: Boolean = false,
    val sendingInput: Boolean = false,
    val screenSeq: Long = 0,
    val terminalOutput: String = "",
    val cwd: String = "/workspace",
    val files: List<CloudVmFileEntry> = emptyList(),
    val currentPath: String = "",
    val previewFileName: String? = null,
    val previewFileContent: String? = null,
    val statusBanner: String? = null,
)

data class ChannelPairingUiState(
    val open: Boolean = false,
    val botId: String = "",
    val selectedChannel: String = "whatsapp",
    val loading: Boolean = false,
    val busy: Boolean = false,
    val error: String? = null,
    val channels: List<ChannelState> = emptyList(),
)

data class EignaUiState(
    val isBootstrapping: Boolean = true,
    val isLoggedIn: Boolean = false,
    val account: EignaAccount? = null,
    val accountOwnerEmail: String? = null,
    val forceSwitchAccountHandoff: Boolean = false,
    val authBusy: Boolean = false,
    val authError: String? = null,
    val emailChallengeId: String? = null,
    val pendingEmail: String = "",
    val darkTheme: Boolean = true,
    val language: AppLanguage = AppLanguage.EN,
    val onboardingCompleted: Boolean = false,
    val showOnboardingDialog: Boolean = false,
    val onboardingFlow: OnboardingFlowState = OnboardingFlowState(),
    val orgBrandTheme: BrandThemePalette? = null,
    val applyOrgBrandTheme: Boolean = true,
    val hideOrchestratorBot: Boolean = false,
    val orchestratorSessionActive: Boolean = false,
    val billingStatus: CloudBillingStatus = CloudBillingStatus(
        plan = "pro_cloud",
        status = "trialing",
        isTrial = true,
        trialDaysRemaining = 14,
        trialEndsAt = null,
        hasStripeBilling = false,
        cloudVmsLimit = 3,
        cloudVmsActive = 1,
    ),
    val billingBusy: Boolean = false,
    val models: List<EignaModelItem> = EignaViewModel.defaultModelsCatalog(),
    val bots: List<BotProfile> = EignaViewModel.defaultBotsCatalog(),
    val messagesByBot: Map<String, List<ChatMessageItem>> = EignaViewModel.defaultInitialMessages(),
    val selectedBotId: String? = null,
    val streamingBotId: String? = null,
    val vmInspector: CloudVmInspectorState = CloudVmInspectorState(),
    val channelPairing: ChannelPairingUiState = ChannelPairingUiState(),
    val routines: List<CloudRoutine> = EignaViewModel.defaultRoutinesCatalog(),
    val routineRuns: List<RoutineRunRecord> = emptyList(),
    val routinesBusy: Boolean = false,
    val voices: List<BotVoiceProfile> = EignaApiClient.BUILTIN_VOICES,
    val isRecordingVoice: Boolean = false,
    val isPlayingVoiceId: String? = null,
    val voiceStatusMessage: String? = null,
    val plugins: List<PluginEntry> = EignaViewModel.defaultPluginsCatalog(),
    val customMcps: List<CustomMcpServer> = EignaViewModel.defaultMcpServers(),
    val onePasswordRefs: List<OnePasswordReference> = emptyList(),
    val approvals: List<ApprovalRequestItem> = EignaViewModel.defaultApprovalsCatalog(),
    val vaultSecrets: List<VaultSecretItem> = emptyList(),
    val secondBrain: SecondBrainState = SecondBrainState(),
    val activeWhatsNewSpotlight: FeatureSpotlight? = null,
    val showChangelogDialog: Boolean = false,
    val toastMessage: String? = null,
    val connectedComputers: List<ConnectedComputer> = emptyList(),
    val isSwitchingOrg: Boolean = false,
) {
    val pendingApprovalsCount: Int
        get() = approvals.count { it.status == "pending" }

    val hasCustomUserBots: Boolean
        get() = bots.any { !it.isSubBot && !it.isOrchestrator && it.id != "cw-general" }

    val isOrchestratorVisibleInSidebar: Boolean
        get() = orchestratorSessionActive || (!hasCustomUserBots && !hideOrchestratorBot)
}

class EignaViewModel(application: Application) : AndroidViewModel(application) {
    private val secureStore = SecureStore(application.applicationContext)
    private val api = EignaApiClient()
    private val voiceController = VoiceAudioController(application.applicationContext)

    private val _state = MutableStateFlow(EignaUiState())
    val state: StateFlow<EignaUiState> = _state.asStateFlow()

    private var pendingBrowserHandoff: PendingBrowserHandoff? = null
    private var pendingOAuthPluginSlug: String? = null

    init {
        I18n.init(application.applicationContext)
        bootstrap()
    }

    private fun bootstrap() {
        val isDark = secureStore.themeMode != "light"
        val savedLanguage = AppLanguage.fromCode(secureStore.language)
        val onboardingDone = secureStore.onboardingCompleted
        val hideOrch = secureStore.hideOrchestratorBot
        val savedComputers = secureStore.connectedComputersJson?.let { raw ->
            runCatching { EignaApiClient.EignaJson.decodeFromString<List<ConnectedComputer>>(raw) }.getOrNull()
        }.orEmpty()
        val cachedAccount = secureStore.cachedAccountJson?.let { raw ->
            runCatching { EignaApiClient.EignaJson.decodeFromString<EignaAccount>(raw) }.getOrNull()
        }
        val savedVault = secureStore.vaultSecretsJson?.let { raw ->
            runCatching { EignaApiClient.EignaJson.decodeFromString<List<VaultSecretItem>>(raw) }.getOrNull()
        }.orEmpty()
        val savedMcps = secureStore.customMcpsJson?.let { raw ->
            runCatching { EignaApiClient.EignaJson.decodeFromString<List<CustomMcpServer>>(raw) }.getOrNull()
        } ?: defaultMcpServers()
        val savedOpUris = secureStore.onePasswordRefsJson?.let { raw ->
            runCatching { EignaApiClient.EignaJson.decodeFromString<List<String>>(raw) }.getOrNull()
        }.orEmpty().mapNotNull { OnePasswordRef.parse(it) }
        val savedBrand = secureStore.brandThemeJson?.let { raw ->
            runCatching { EignaApiClient.EignaJson.decodeFromString<BrandThemePalette>(raw) }.getOrNull()
        }

        val hasCreds = !secureStore.sessionCookie.isNullOrBlank() || !secureStore.apiKey.isNullOrBlank()
        val signedIn = hasCreds && cachedAccount != null

        _state.update {
            it.copy(
                isBootstrapping = false,
                isLoggedIn = signedIn,
                account = cachedAccount,
                accountOwnerEmail = normalizeAccountEmail(cachedAccount?.email ?: secureStore.accountOwnerEmail),
                darkTheme = isDark,
                language = savedLanguage,
                onboardingCompleted = onboardingDone,
                showOnboardingDialog = signedIn && !onboardingDone,
                onboardingFlow = OnboardingFlowState(),
                hideOrchestratorBot = hideOrch,
                connectedComputers = savedComputers,
                vaultSecrets = savedVault,
                customMcps = savedMcps,
                onePasswordRefs = savedOpUris,
                orgBrandTheme = savedBrand,
                activeWhatsNewSpotlight = computeWhatsNewSpotlight(
                    isLoggedIn = signedIn,
                    onboardingCompleted = onboardingDone,
                ),
            )
        }

        if (hasCreds) {
            refreshWorkspaceData()
        }
    }

    private fun computeWhatsNewSpotlight(
        isLoggedIn: Boolean,
        onboardingCompleted: Boolean = _state.value.onboardingCompleted,
    ): FeatureSpotlight? {
        if (!onboardingCompleted) return null
        val version = WhatsNewStore.CURRENT_APP_VERSION
        val spotlight = WhatsNewStore.activeSpotlightFor(version)
        val shouldShow = WhatsNewStore.shouldShowFeatureModal(
            currentVersion = version,
            lastSeenVersion = secureStore.lastSeenFeatureModalVersion,
            isLoggedIn = isLoggedIn,
            hasSpotlight = spotlight != null,
        )
        return if (shouldShow) spotlight else null
    }

    fun setLanguage(language: AppLanguage) {
        secureStore.language = language.code
        _state.update { it.copy(language = language) }
    }

    fun openOnboardingReplay() {
        _state.update {
            it.copy(
                activeWhatsNewSpotlight = null,
                showOnboardingDialog = true,
                onboardingFlow = it.onboardingFlow.copy(step = 0),
            )
        }
    }

    fun onboardingNextStep() {
        _state.update { it.copy(onboardingFlow = it.onboardingFlow.nextStep()) }
    }

    fun onboardingPrevStep() {
        _state.update { it.copy(onboardingFlow = it.onboardingFlow.prevStep()) }
    }

    fun onboardingSelectRuntime(choice: MobileRuntimeChoice) {
        _state.update { it.copy(onboardingFlow = it.onboardingFlow.selectRuntime(choice)) }
    }

    fun onboardingUpdateComputerDraft(name: String, hostPort: String, token: String) {
        _state.update {
            it.copy(
                onboardingFlow = it.onboardingFlow.copy(
                    computerNameDraft = name,
                    computerHostPortDraft = hostPort,
                    computerTokenDraft = token,
                ),
            )
        }
    }

    fun onboardingToggleBiometric(enabled: Boolean) {
        _state.update { it.copy(onboardingFlow = it.onboardingFlow.copy(biometricLockEnabled = enabled)) }
    }

    fun onboardingToggleNotifications(enabled: Boolean) {
        _state.update { it.copy(onboardingFlow = it.onboardingFlow.copy(notificationsEnabled = enabled)) }
    }

    fun onboardingTestAndPairComputer() {
        val flow = _state.value.onboardingFlow
        val comp = ConnectedComputer(
            name = flow.computerNameDraft.trim().ifEmpty { "My Computer" },
            hostPort = flow.computerHostPortDraft.trim(),
            token = flow.computerTokenDraft.trim(),
        )
        viewModelScope.launch {
            runCatching { RemoteComputerClient.testConnection(comp) }
                .onSuccess { okMsg ->
                    _state.update {
                        it.copy(onboardingFlow = it.onboardingFlow.copy(computerTestStatus = okMsg))
                    }
                    addConnectedComputer(comp)
                }
                .onFailure { err ->
                    _state.update {
                        it.copy(
                            onboardingFlow = it.onboardingFlow.copy(
                                computerTestStatus = err.message ?: "Connection failed.",
                            ),
                        )
                    }
                }
        }
    }

    fun completeOnboarding() {
        val flow = _state.value.onboardingFlow
        secureStore.onboardingCompleted = true
        secureStore.lastSeenFeatureModalVersion = WhatsNewStore.CURRENT_APP_VERSION
        _state.update {
            it.copy(
                onboardingCompleted = true,
                showOnboardingDialog = false,
                activeWhatsNewSpotlight = null,
                onboardingFlow = flow.copy(step = 0),
            )
        }
    }

    fun dismissWhatsNewModal() {
        secureStore.lastSeenFeatureModalVersion = WhatsNewStore.CURRENT_APP_VERSION
        _state.update { it.copy(activeWhatsNewSpotlight = null) }
    }

    fun openWhatsNewManually() {
        val spotlight = WhatsNewStore.activeSpotlightFor(WhatsNewStore.CURRENT_APP_VERSION)
            ?: WhatsNewStore.FEATURE_SPOTLIGHTS.firstOrNull()
        _state.update { it.copy(activeWhatsNewSpotlight = spotlight) }
    }

    fun setShowChangelogDialog(show: Boolean) {
        _state.update { it.copy(showChangelogDialog = show) }
    }

    fun clearToast() {
        _state.update { it.copy(toastMessage = null) }
    }

    private fun showToast(message: String) {
        _state.update { it.copy(toastMessage = message) }
    }

    // ========================================================================
    // Authentication (Mandatory Login Gate)
    // ========================================================================

    fun requestEmailCode(email: String) {
        val clean = email.trim()
        if (!clean.contains('@') || !clean.contains('.')) {
            _state.update { it.copy(authError = "Enter a valid work email address.") }
            return
        }
        viewModelScope.launch {
            _state.update { it.copy(authBusy = true, authError = null, pendingEmail = clean) }
            runCatching { api.startEmailCode(clean) }
                .onSuccess { resp ->
                    _state.update {
                        it.copy(
                            authBusy = false,
                            emailChallengeId = resp.challengeId.ifBlank { "pending-challenge" },
                            toastMessage = "Sign-in code sent to $clean",
                        )
                    }
                }
                .onFailure { err ->
                    _state.update {
                        it.copy(authBusy = false, authError = err.message ?: "Could not send sign-in code.")
                    }
                }
        }
    }

    fun verifyEmailCode(code: String) {
        val challengeId = _state.value.emailChallengeId.orEmpty()
        val cleanCode = code.trim()
        if (cleanCode.length < 4) {
            _state.update { it.copy(authError = "Enter the verification code from your email.") }
            return
        }
        viewModelScope.launch {
            _state.update { it.copy(authBusy = true, authError = null) }
            runCatching { api.verifyEmailCode(challengeId, cleanCode) }
                .onSuccess { bundle ->
                    completeSignIn(bundle.account, bundle.sessionCookie)
                }
                .onFailure { err ->
                    _state.update {
                        it.copy(authBusy = false, authError = err.message ?: "Verification failed.")
                    }
                }
        }
    }

    fun resetEmailChallenge() {
        _state.update { it.copy(emailChallengeId = null, authError = null) }
    }

    fun launchOAuthSignIn(context: Context, provider: String = "") {
        val switchAccount = _state.value.forceSwitchAccountHandoff
        viewModelScope.launch {
            _state.update { it.copy(authBusy = true, authError = null) }
            val pkce = EignaApiClient.generatePkceS256()
            runCatching {
                api.startBrowserHandoff(
                    pkceChallenge = pkce.challenge,
                    provider = provider.takeIf { it.isNotBlank() },
                    redirectUri = EignaApiClient.ANDROID_AUTH_REDIRECT_URI,
                    switchAccount = switchAccount,
                )
            }.onSuccess { started ->
                pendingBrowserHandoff = PendingBrowserHandoff(
                    handoffId = started.handoffId,
                    codeVerifier = pkce.verifier,
                    provider = provider,
                )
                _state.update { it.copy(authBusy = false) }
                BrowserLauncher.openUrl(context, started.authorizationUrl)
            }.onFailure { err ->
                _state.update {
                    it.copy(authBusy = false, authError = err.message ?: "Could not launch $provider sign-in.")
                }
            }
        }
    }

    fun handleIncomingDeepLink(uri: Uri) {
        val raw = uri.toString()
        if (raw.startsWith("eigna://billing/return", ignoreCase = true)) {
            refreshBillingStatus()
            showToast("Billing settings refreshed.")
            return
        }

        EignaApiClient.parsePluginOAuthCallbackUrl(raw)?.let { callback ->
            when (callback) {
                is PluginOAuthCallback.Failure -> {
                    showToast("Plugin sign-in cancelled: ${callback.error}")
                }
                is PluginOAuthCallback.Handoff -> {
                    completePluginOAuthExchange(callback.handoffCode, callback.provider)
                }
            }
            return
        }

        EignaApiClient.parseAuthDeepLinkUrl(raw)?.let { authCb ->
            when (authCb) {
                is AuthDeepLinkCallback.Failure -> {
                    _state.update { it.copy(authBusy = false, authError = authCb.error) }
                }
                is AuthDeepLinkCallback.Handoff -> {
                    completeAuthDeepLink(authCb)
                }
            }
        }
    }

    private fun completeAuthDeepLink(callback: AuthDeepLinkCallback.Handoff) {
        val pending = pendingBrowserHandoff
        val handoffId = callback.handoffId ?: pending?.handoffId
        viewModelScope.launch {
            _state.update { it.copy(authBusy = true, authError = null) }
            runCatching {
                when {
                    !callback.sessionCookie.isNullOrBlank() -> {
                        val acct = api.fetchSession(callback.sessionCookie)
                        AuthSessionBundle(acct, callback.sessionCookie)
                    }
                    !callback.token.isNullOrBlank() -> {
                        val acct = api.fetchSession(sessionCookie = null, apiKey = callback.token)
                        secureStore.apiKey = callback.token
                        AuthSessionBundle(acct, null)
                    }
                    handoffId != null && pending != null -> {
                        api.exchangeBrowserHandoff(handoffId, pending.codeVerifier)
                            ?: throw EignaApiException(202, "pending", "Sign-in is still pending in your browser.")
                    }
                    else -> throw EignaApiException(400, "invalid_callback", "Sign-in callback expired. Try again.")
                }
            }.onSuccess { bundle ->
                pendingBrowserHandoff = null
                completeSignIn(bundle.account, bundle.sessionCookie)
            }.onFailure { err ->
                _state.update {
                    it.copy(authBusy = false, authError = err.message ?: "Could not complete sign-in.")
                }
            }
        }
    }

    private fun completeSignIn(account: EignaAccount, sessionCookie: String?) {
        val prevEmail = normalizeAccountEmail(
            _state.value.accountOwnerEmail ?: _state.value.account?.email ?: secureStore.accountOwnerEmail
        )
        val newEmail = normalizeAccountEmail(account.email)
        if (prevEmail != newEmail) {
            secureStore.clearAccountScopedData()
        }
        if (!sessionCookie.isNullOrBlank()) {
            secureStore.sessionCookie = sessionCookie
        }
        secureStore.activeOrgSlug = account.orgSlug
        secureStore.cachedAccountJson = EignaApiClient.EignaJson.encodeToString(account)
        secureStore.accountOwnerEmail = newEmail
        val onboardingDone = secureStore.onboardingCompleted
        _state.update { current ->
            val base = applyAccountTransition(current, account)
            base.copy(
                isLoggedIn = true,
                account = account,
                accountOwnerEmail = newEmail,
                forceSwitchAccountHandoff = false,
                authBusy = false,
                authError = null,
                emailChallengeId = null,
                onboardingCompleted = onboardingDone,
                showOnboardingDialog = !onboardingDone,
                activeWhatsNewSpotlight = computeWhatsNewSpotlight(
                    isLoggedIn = true,
                    onboardingCompleted = onboardingDone,
                ),
            )
        }
        refreshWorkspaceData()
    }

    fun switchOrganization(orgSlug: String) {
        val cookie = secureStore.sessionCookie
        if (cookie.isNullOrBlank()) {
            showToast("Sign in to switch organizations.")
            return
        }
        if (_state.value.isSwitchingOrg) return
        viewModelScope.launch {
            _state.update { it.copy(isSwitchingOrg = true) }
            runCatching { api.switchOrg(cookie, orgSlug) }
                .onSuccess { bundle ->
                    // Never overwrite a valid sessionCookie with null/blank if server didn't rotate Set-Cookie.
                    if (!bundle.sessionCookie.isNullOrBlank()) {
                        secureStore.sessionCookie = bundle.sessionCookie
                    }
                    // Preserve memberships if a partial response omitted the full list.
                    val existingMemberships = _state.value.account?.memberships.orEmpty()
                    val mergedAccount = if (existingMemberships.size > bundle.account.memberships.size && bundle.account.memberships.size <= 1) {
                        bundle.account.copy(memberships = existingMemberships)
                    } else {
                        bundle.account
                    }
                    secureStore.activeOrgSlug = mergedAccount.orgSlug
                    secureStore.cachedAccountJson = EignaApiClient.EignaJson.encodeToString(mergedAccount)
                    // Bots belong to the person, NEVER per-organization: keep state.bots intact!
                    _state.update { it.copy(account = mergedAccount, isSwitchingOrg = false) }
                    showToast("Switched workspace to ${mergedAccount.orgName}")
                    refreshWorkspaceData()
                }
                .onFailure { err ->
                    _state.update { it.copy(isSwitchingOrg = false) }
                    showToast("Switch failed: ${err.message ?: "Could not switch workspace."}")
                }
        }
    }

    fun signOut() {
        val cookie = secureStore.sessionCookie
        viewModelScope.launch {
            api.logout(cookie)
            secureStore.clearSession()
            voiceController.stopPlayback()
            voiceController.stopRecording()
            pendingBrowserHandoff = null
            _state.update { current ->
                resetStateForAccountIsolation(current).copy(
                    isLoggedIn = false,
                    account = null,
                    accountOwnerEmail = null,
                    forceSwitchAccountHandoff = true,
                    selectedBotId = null,
                    emailChallengeId = null,
                    showOnboardingDialog = false,
                    activeWhatsNewSpotlight = null,
                    toastMessage = "Signed out of Eigna Bots.",
                )
            }
        }
    }

    fun switchAccount(context: Context) {
        val cookie = secureStore.sessionCookie
        viewModelScope.launch {
            api.logout(cookie)
            secureStore.clearSession()
            voiceController.stopPlayback()
            voiceController.stopRecording()
            pendingBrowserHandoff = null
            _state.update { current ->
                resetStateForAccountIsolation(current).copy(
                    isLoggedIn = false,
                    account = null,
                    accountOwnerEmail = null,
                    forceSwitchAccountHandoff = true,
                    selectedBotId = null,
                    emailChallengeId = null,
                    showOnboardingDialog = false,
                    activeWhatsNewSpotlight = null,
                )
            }
            launchOAuthSignIn(context, "")
        }
    }

    // ========================================================================
    // Workspace Sync (Session, Billing, Models, Routines, Voices, Theme, VMs)
    // ========================================================================

    fun refreshWorkspaceData() {
        val cookie = secureStore.sessionCookie
        val apiKey = secureStore.apiKey
        if (cookie.isNullOrBlank() && apiKey.isNullOrBlank()) return

        viewModelScope.launch {
            runCatching { api.fetchSession(cookie, apiKey) }
                .onSuccess { acct ->
                    secureStore.cachedAccountJson = EignaApiClient.EignaJson.encodeToString(acct)
                    _state.update { it.copy(account = acct, isLoggedIn = true) }
                }
                .onFailure { err ->
                    if (err is EignaApiException && err.statusCode == 401) {
                        secureStore.clearSession()
                        _state.update {
                            it.copy(
                                isLoggedIn = false,
                                account = null,
                                authError = "Your Eigna session expired. Sign in to continue.",
                            )
                        }
                        return@launch
                    }
                }

            launch { refreshBillingStatus() }
            launch {
                runCatching { api.fetchModels(cookie, apiKey) }
                    .onSuccess { models ->
                        if (models.isNotEmpty()) _state.update { it.copy(models = models) }
                    }
            }
            launch {
                runCatching { api.listRoutines(cookie, apiKey) }
                    .onSuccess { routines ->
                        if (routines.isNotEmpty()) _state.update { it.copy(routines = routines) }
                    }
            }
            launch {
                runCatching { api.fetchVoices(cookie, apiKey) }
                    .onSuccess { voices ->
                        if (voices.isNotEmpty()) _state.update { it.copy(voices = voices) }
                    }
            }
            launch {
                runCatching { api.fetchOrgTheme(cookie, apiKey) }
                    .onSuccess { themeState ->
                        themeState.theme?.let { palette ->
                            secureStore.brandThemeJson = EignaApiClient.EignaJson.encodeToString(palette)
                        }
                        _state.update { it.copy(orgBrandTheme = themeState.theme) }
                    }
            }
            launch {
                runCatching { api.getBotSync(cookie, apiKey) }
                    .onSuccess { envelope ->
                        val ct = envelope.ciphertextB64
                        val acct = _state.value.account
                        if (envelope.exists && !ct.isNullOrBlank() && acct != null) {
                            val decoded = BotSyncCrypto.openSnapshot(
                                primaryOrgId = acct.orgId,
                                fallbackOrgIds = acct.memberships.map { it.orgId },
                                email = acct.email,
                                ciphertextB64 = ct,
                            )
                            if (decoded != null) {
                                mergeSyncedPersonalBots(decoded)
                            }
                        }
                    }
            }
            launch { refreshRemoteComputerBots() }
            launch {
                runCatching { api.listCloudVms(cookie, apiKey) }
                    .onSuccess { vms ->
                        val byBot = vms.associateBy { it.botId }
                        _state.update { st ->
                            val updated = BotTopology.normalizeVmTopology(
                                st.bots.map { bot ->
                                    val vm = if (bot.isGroup || bot.isSubBot) null else byBot[bot.id]
                                    if (vm != null) bot.copy(cloudPowerState = vm.powerState) else bot
                                },
                            )
                            st.copy(bots = updated)
                        }
                    }
            }
        }
    }

    fun mergeSyncedPersonalBots(snapshot: DecodedBotSyncSnapshot) {
        _state.update { st ->
            val merged = st.bots.filter { bot ->
                bot.isRemoteComputerBot || !snapshot.deletedBotIds.contains(bot.id) || bot.id == "cw-general"
            }.toMutableList()
            for (incoming in snapshot.bots) {
                if (snapshot.deletedBotIds.contains(incoming.id) && incoming.id != "cw-general") continue
                val idx = merged.indexOfFirst { it.id == incoming.id }
                if (idx >= 0) merged[idx] = incoming else merged.add(incoming)
            }
            st.copy(bots = BotTopology.normalizeVmTopology(merged))
        }
    }

    fun addConnectedComputer(computer: ConnectedComputer) {
        val online = computer.copy(isOnline = true)
        _state.update { st ->
            val list = st.connectedComputers.filterNot { it.id == online.id || it.hostPort == online.hostPort } + online
            secureStore.connectedComputersJson = EignaApiClient.EignaJson.encodeToString(list)
            st.copy(connectedComputers = list)
        }
        showToast("Connected ${online.name}")
        viewModelScope.launch { refreshRemoteComputerBots() }
    }

    fun removeConnectedComputer(id: String) {
        _state.update { st ->
            val list = st.connectedComputers.filterNot { it.id == id }
            secureStore.connectedComputersJson = EignaApiClient.EignaJson.encodeToString(list)
            st.copy(
                connectedComputers = list,
                bots = st.bots.filterNot { it.remoteComputerId == id },
            )
        }
        showToast("Disconnected computer")
    }

    fun testConnectedComputer(id: String) {
        val comp = _state.value.connectedComputers.firstOrNull { it.id == id } ?: return
        viewModelScope.launch {
            runCatching { RemoteComputerClient.testConnection(comp) }
                .onSuccess { status ->
                    _state.update { st ->
                        val updated = st.connectedComputers.map {
                            if (it.id == id) it.copy(isOnline = true, lastStatus = status) else it
                        }
                        secureStore.connectedComputersJson = EignaApiClient.EignaJson.encodeToString(updated)
                        st.copy(connectedComputers = updated)
                    }
                    showToast(status)
                    refreshRemoteComputerBots()
                }
                .onFailure { err ->
                    _state.update { st ->
                        val updated = st.connectedComputers.map {
                            if (it.id == id) it.copy(isOnline = false, lastStatus = err.message) else it
                        }
                        secureStore.connectedComputersJson = EignaApiClient.EignaJson.encodeToString(updated)
                        st.copy(connectedComputers = updated)
                    }
                    showToast(err.message ?: "Could not reach ${comp.name}.")
                }
        }
    }

    suspend fun refreshRemoteComputerBots() {
        val computers = _state.value.connectedComputers
        if (computers.isEmpty()) return
        for (comp in computers) {
            runCatching { RemoteComputerClient.listBots(comp) }
                .onSuccess { remoteBots ->
                    _state.update { st ->
                        val kept = st.bots.filterNot { it.remoteComputerId == comp.id }
                        st.copy(
                            bots = kept + remoteBots,
                            connectedComputers = st.connectedComputers.map {
                                if (it.id == comp.id) it.copy(isOnline = true) else it
                            },
                        )
                    }
                }
                .onFailure {
                    _state.update { st ->
                        st.copy(
                            connectedComputers = st.connectedComputers.map {
                                if (it.id == comp.id) it.copy(isOnline = false) else it
                            },
                        )
                    }
                }
        }
    }

    fun refreshBillingStatus() {
        viewModelScope.launch {
            runCatching { api.fetchBillingStatus(secureStore.sessionCookie, secureStore.apiKey) }
                .onSuccess { billing ->
                    _state.update { it.copy(billingStatus = billing) }
                }
        }
    }

    fun openStripeBillingPortal(context: Context) {
        viewModelScope.launch {
            _state.update { it.copy(billingBusy = true) }
            runCatching {
                api.createBillingPortal(
                    sessionCookie = secureStore.sessionCookie,
                    apiKey = secureStore.apiKey,
                    returnUrl = EignaApiClient.ANDROID_BILLING_RETURN_URI,
                )
            }.onSuccess { portal ->
                _state.update { it.copy(billingBusy = false) }
                val targetUrl = portal.resolvedUrl.ifBlank { "https://app.eigna.ai/billing/cloud" }
                BrowserLauncher.openUrl(context, targetUrl)
            }.onFailure { err ->
                _state.update { it.copy(billingBusy = false) }
                BrowserLauncher.openUrl(context, "https://app.eigna.ai/billing/cloud")
                showToast(err.message ?: "Opened cloud billing in browser.")
            }
        }
    }

    // ========================================================================
    // Bots, Groups & Streaming Chat
    // ========================================================================

    fun selectBot(botId: String?) {
        _state.update { st ->
            st.copy(
                selectedBotId = botId,
                bots = st.bots.map { if (it.id == botId) it.copy(unreadCount = 0) else it },
            )
        }
        if (botId != null) {
            _state.update {
                it.copy(
                    vmInspector = CloudVmInspectorState(
                        botId = botId,
                        powerState = it.bots.firstOrNull { b -> b.id == botId }?.cloudPowerState ?: "sleeping",
                    ),
                )
            }
        }
    }

    fun toggleBotPin(botId: String) {
        _state.update { st ->
            st.copy(bots = st.bots.map { if (it.id == botId) it.copy(pinned = !it.pinned) else it })
        }
    }

    fun toggleSecondBrainTask(taskId: String) {
        _state.update { st -> st.copy(secondBrain = st.secondBrain.toggleTask(taskId)) }
    }

    fun addSecondBrainTask(title: String) {
        _state.update { st -> st.copy(secondBrain = st.secondBrain.addTask(title)) }
    }

    fun renameBot(botId: String, newName: String) {
        val clean = newName.trim()
        if (clean.isEmpty()) return
        _state.update { st ->
            st.copy(
                bots = st.bots.map { if (it.id == botId) it.copy(name = clean) else it },
                toastMessage = "Renamed Bot to $clean",
            )
        }
    }

    fun deleteBot(botId: String): Boolean {
        val current = _state.value
        val target = current.bots.firstOrNull { it.id == botId } ?: return false
        if (target.isOrchestrator || target.id == "cw-general") {
            _state.update { it.copy(toastMessage = "Orchestrator Bot cannot be deleted") }
            return false
        }
        val removedIds = current.bots
            .filter { it.id == botId || it.parentBotId == botId }
            .map { it.id }
            .toSet()
        _state.update { st ->
            val remainingBots = st.bots.filterNot { it.id in removedIds }
            val nextSelected = if (st.selectedBotId in removedIds) {
                BotTopology.topLevelBots(remainingBots).firstOrNull()?.id
            } else {
                st.selectedBotId
            }
            st.copy(
                bots = remainingBots,
                messagesByBot = st.messagesByBot.filterKeys { it !in removedIds },
                selectedBotId = nextSelected,
                toastMessage = "Deleted ${target.name}",
            )
        }
        return true
    }

    fun toggleHideOrchestrator(hide: Boolean) {
        secureStore.hideOrchestratorBot = hide
        _state.update { it.copy(hideOrchestratorBot = hide) }
    }

    fun createBot(
        name: String,
        role: String,
        modelId: String,
        systemPrompt: String,
        cloudEnabled: Boolean,
        isGroup: Boolean = false,
        memberBotIds: List<String> = emptyList(),
    ): BotProfile {
        val cleanName = name.trim().ifEmpty { if (isGroup) "New Bot Group" else "New Specialist Bot" }
        val cleanRole = role.trim().ifEmpty { if (isGroup) "Multi-Bot Group" else "Workspace Specialist" }
        val id = (if (isGroup) "grp-" else "bot-") + UUID.randomUUID().toString().take(8)
        val newBot = BotProfile(
            id = id,
            name = cleanName,
            role = cleanRole,
            modelId = modelId.ifBlank { EignaApiClient.DEFAULT_MODEL_ID },
            systemPrompt = systemPrompt.trim(),
            isGroup = isGroup,
            memberBotIds = memberBotIds,
            cloudEnabled = cloudEnabled,
            cloudPowerState = if (cloudEnabled) "sleeping" else "local",
            skills = listOf("/brief", "/plan", "/review"),
            lastPreview = "Ready to start",
        )
        _state.update { st ->
            st.copy(
                bots = listOf(newBot) + st.bots,
                messagesByBot = st.messagesByBot + (
                    id to listOf(
                        ChatMessageItem(
                            id = "welcome-$id",
                            botId = id,
                            role = "assistant",
                            content = "Hi, I'm **$cleanName** ($cleanRole), running on `${newBot.modelId}`. Ask me anything or inspect my Cloud VM, 24/7 Routines, and Duplex Voice in the top toolbar.",
                            timestampLabel = nowTimeLabel(),
                        ),
                    )
                ),
                selectedBotId = id,
            )
        }
        return newBot
    }

    fun updateBotConfig(
        botId: String,
        modelId: String,
        systemPrompt: String,
        skills: List<String>,
        autoApprovePermissions: Boolean? = null,
    ) {
        _state.update { st ->
            st.copy(
                bots = st.bots.map {
                    if (it.id == botId) {
                        it.copy(
                            modelId = modelId,
                            systemPrompt = systemPrompt,
                            skills = skills,
                            autoApprovePermissions = autoApprovePermissions ?: it.autoApprovePermissions,
                        )
                    } else {
                        it
                    }
                },
            )
        }
        showToast("Bot configuration saved.")
    }

    fun setBotAutoApprovePermissions(botId: String, enabled: Boolean) {
        _state.update { st ->
            st.copy(
                bots = st.bots.map {
                    if (it.id == botId) it.copy(autoApprovePermissions = enabled) else it
                },
            )
        }
    }

    fun sendMessage(
        botId: String,
        text: String,
        attachedImageDataUris: List<String> = emptyList(),
    ) {
        val bot = _state.value.bots.firstOrNull { it.id == botId } ?: return
        val knownSecrets = _state.value.vaultSecrets.map { it.value }
        val safeUserText = OnePasswordRef.redactSecrets(text.trim(), knownSecrets)
        if (safeUserText.isEmpty() && attachedImageDataUris.isEmpty()) return

        // Discover any op:// references mentioned without ever resolving/leaking raw values
        val discoveredRefs = OnePasswordRef.extractMetadataReferences(safeUserText)
        if (discoveredRefs.isNotEmpty()) {
            discoveredRefs.forEach { addOnePasswordRef(it.canonicalUri, silent = true) }
        }

        val userMsg = ChatMessageItem(
            id = "u-${UUID.randomUUID().toString().take(8)}",
            botId = botId,
            role = "user",
            content = safeUserText,
            attachedImageDataUris = attachedImageDataUris,
            timestampLabel = nowTimeLabel(),
        )
        val assistantMsgId = "a-${UUID.randomUUID().toString().take(8)}"
        val streamingPlaceholder = ChatMessageItem(
            id = assistantMsgId,
            botId = botId,
            role = "assistant",
            content = "",
            timestampLabel = nowTimeLabel(),
            isStreaming = true,
        )

        val updatedHistory = _state.value.messagesByBot[botId].orEmpty() + userMsg
        _state.update { st ->
            st.copy(
                streamingBotId = botId,
                messagesByBot = st.messagesByBot + (botId to (updatedHistory + streamingPlaceholder)),
                bots = st.bots.map {
                    if (it.id == botId) {
                        it.copy(
                            lastPreview = safeUserText.ifEmpty { "Sent image attachment" },
                            updatedAtLabel = "Now",
                        )
                    } else {
                        it
                    }
                },
            )
        }

        viewModelScope.launch {
            if (bot.isRemoteComputerBot) {
                val comp = _state.value.connectedComputers.firstOrNull { it.id == bot.remoteComputerId }
                if (comp != null) {
                    runCatching {
                        RemoteComputerClient.sendMessage(
                            computer = comp,
                            remoteBotId = bot.remoteBotId ?: bot.id,
                            text = safeUserText,
                        )
                    }.onSuccess { res ->
                        val clean = AssistantTurnSanitizer.sanitize(res.reply, res.reasoningContent)
                        _state.update { st ->
                            val msgs = st.messagesByBot[botId].orEmpty().map { m ->
                                if (m.id == assistantMsgId) {
                                    m.copy(
                                        content = clean.content.ifBlank { "Completed on ${comp.name}." },
                                        reasoningContent = clean.reasoningContent,
                                        isStreaming = false,
                                    )
                                } else m
                            }
                            st.copy(streamingBotId = null, messagesByBot = st.messagesByBot + (botId to msgs))
                        }
                    }.onFailure { err ->
                        _state.update { st ->
                            val msgs = st.messagesByBot[botId].orEmpty().map { m ->
                                if (m.id == assistantMsgId) {
                                    m.copy(
                                        content = "Could not reach ${comp.name}: ${err.message ?: "Connection failed."}",
                                        isStreaming = false,
                                    )
                                } else m
                            }
                            st.copy(streamingBotId = null, messagesByBot = st.messagesByBot + (botId to msgs))
                        }
                    }
                    return@launch
                }
            }
            if (bot.duplexEnabled) {
                runCatching {
                    api.runDuplexVoiceTurn(
                        sessionCookie = secureStore.sessionCookie,
                        apiKey = secureStore.apiKey,
                        request = DuplexVoiceRequest(
                            botName = bot.name,
                            voiceId = bot.voiceId,
                            instructions = bot.systemPrompt.takeIf { it.isNotBlank() },
                            messages = updatedHistory.takeLast(12).map {
                                DuplexVoiceTurnMessage(role = it.role, content = it.content)
                            },
                        ),
                    )
                }.onSuccess { duplex ->
                    val scrubbed = OnePasswordRef.redactSecrets(duplex.text, knownSecrets)
                    finalizeAssistantMessage(botId, assistantMsgId, scrubbed, null, duplex.audioB64)
                    if (duplex.audioB64.isNotBlank()) {
                        voiceController.playBase64Audio(duplex.audioB64, duplex.mimeType)
                    }
                }.onFailure { err ->
                    finalizeAssistantMessage(
                        botId,
                        assistantMsgId,
                        "Could not reach Duplex Voice: ${err.message ?: "network error"}",
                        null,
                        null,
                    )
                }
                return@launch
            }

            val streamedContent = StringBuilder()
            val streamedReasoning = StringBuilder()
            runCatching {
                api.streamChatCompletion(
                    sessionCookie = secureStore.sessionCookie,
                    apiKey = secureStore.apiKey,
                    modelId = bot.modelId,
                    orgSlug = _state.value.account?.orgSlug,
                    systemPrompt = bot.systemPrompt.ifBlank {
                        "You are ${bot.name}, an Eigna Bot (${bot.role}). Keep responses crisp and actionable."
                    },
                    history = updatedHistory,
                    onDelta = { delta, reasoningDelta ->
                        streamedContent.append(delta)
                        reasoningDelta?.let { streamedReasoning.append(it) }
                        val safePartial = OnePasswordRef.redactSecrets(streamedContent.toString(), knownSecrets)
                        val safeReason = streamedReasoning.toString().takeIf { it.isNotBlank() }
                        updateStreamingMessage(botId, assistantMsgId, safePartial, safeReason)
                    },
                )
            }.onSuccess { result ->
                val scrubbedReply = OnePasswordRef.redactSecrets(result.reply, knownSecrets)
                val sanitized = AssistantTurnSanitizer.sanitize(scrubbedReply, result.reasoningContent)
                finalizeAssistantMessage(botId, assistantMsgId, sanitized.content, sanitized.reasoningContent, null)
            }.onFailure { err ->
                finalizeAssistantMessage(
                    botId,
                    assistantMsgId,
                    "Unable to complete request: ${err.message ?: "Check network connection and sign-in status."}",
                    null,
                    null,
                )
            }
        }
    }

    private fun updateStreamingMessage(botId: String, msgId: String, content: String, reasoning: String?) {
        _state.update { st ->
            val current = st.messagesByBot[botId].orEmpty()
            val updated = current.map {
                if (it.id == msgId) it.copy(content = content, reasoningContent = reasoning, isStreaming = true)
                else it
            }
            st.copy(messagesByBot = st.messagesByBot + (botId to updated))
        }
    }

    private fun finalizeAssistantMessage(
        botId: String,
        msgId: String,
        content: String,
        reasoning: String?,
        voiceAudioB64: String?,
    ) {
        _state.update { st ->
            val current = st.messagesByBot[botId].orEmpty()
            val updated = current.map {
                if (it.id == msgId) {
                    it.copy(
                        content = content,
                        reasoningContent = reasoning,
                        isStreaming = false,
                        voiceAudioB64 = voiceAudioB64,
                    )
                } else {
                    it
                }
            }
            st.copy(
                streamingBotId = if (st.streamingBotId == botId) null else st.streamingBotId,
                messagesByBot = st.messagesByBot + (botId to updated),
                bots = st.bots.map {
                    if (it.id == botId) it.copy(lastPreview = content.take(90), updatedAtLabel = "Now") else it
                },
            )
        }
    }

    suspend fun encodeImageUriToDataUri(context: Context, uri: Uri): String? = withContext(Dispatchers.IO) {
        runCatching {
            val mime = context.contentResolver.getType(uri)?.takeIf { it.startsWith("image/") } ?: "image/jpeg"
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: return@runCatching null
            if (bytes.isEmpty() || bytes.size > 6 * 1024 * 1024) return@runCatching null
            "data:$mime;base64,${Base64.encodeToString(bytes, Base64.NO_WRAP)}"
        }.getOrNull()
    }

    // ========================================================================
    // Cloud Bot VM Inspector (Screen + Fullscreen + Take over + Zed + Terminal + Files + Vault)
    // ========================================================================

    fun wakeCloudVm(botId: String) {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        viewModelScope.launch {
            _state.update { it.copy(vmInspector = it.vmInspector.copy(botId = ownerId, isLoading = true, statusBanner = "Waking Eigna Cloud microVM...")) }
            runCatching { api.wakeCloudVm(secureStore.sessionCookie, secureStore.apiKey, ownerId) }
                .onSuccess { vm ->
                    _state.update { st ->
                        val updatedBots = BotTopology.normalizeVmTopology(
                            st.bots.map { if (it.id == ownerId) it.copy(cloudPowerState = vm.powerState) else it },
                        )
                        st.copy(
                            bots = updatedBots,
                            vmInspector = st.vmInspector.copy(
                                powerState = vm.powerState,
                                isLoading = false,
                                statusBanner = "Cloud VM ${vm.powerState}",
                            ),
                        )
                    }
                    refreshCloudVmScreen(ownerId)
                }
                .onFailure { err ->
                    _state.update { it.copy(vmInspector = it.vmInspector.copy(isLoading = false, statusBanner = err.message)) }
                }
        }
    }

    fun pauseCloudVm(botId: String) {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        viewModelScope.launch {
            _state.update { it.copy(vmInspector = it.vmInspector.copy(botId = ownerId, isLoading = true, statusBanner = "Pausing Cloud VM...")) }
            runCatching { api.pauseCloudVm(secureStore.sessionCookie, secureStore.apiKey, ownerId) }
                .onSuccess { vm ->
                    _state.update { st ->
                        val updatedBots = BotTopology.normalizeVmTopology(
                            st.bots.map { if (it.id == ownerId) it.copy(cloudPowerState = vm.powerState) else it },
                        )
                        st.copy(
                            bots = updatedBots,
                            vmInspector = st.vmInspector.copy(
                                powerState = vm.powerState,
                                takenOver = false,
                                isLoading = false,
                                statusBanner = "Cloud VM sleeping",
                            ),
                        )
                    }
                }
                .onFailure { err ->
                    _state.update { it.copy(vmInspector = it.vmInspector.copy(isLoading = false, statusBanner = err.message)) }
                }
        }
    }

    fun refreshCloudVmScreen(botId: String) {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        val reqSeq = _state.value.vmInspector.screenSeq
        if (_state.value.vmInspector.sendingInput) return
        viewModelScope.launch {
            _state.update { it.copy(vmInspector = it.vmInspector.copy(botId = ownerId, isLoading = true)) }
            runCatching { api.fetchCloudVmScreen(secureStore.sessionCookie, secureStore.apiKey, ownerId) }
                .onSuccess { snap ->
                    _state.update { st ->
                        if (st.vmInspector.sendingInput || st.vmInspector.screenSeq != reqSeq) {
                            st.copy(vmInspector = st.vmInspector.copy(isLoading = false))
                        } else {
                            st.copy(
                                vmInspector = st.vmInspector.copy(
                                    botId = ownerId,
                                    powerState = snap.vm.powerState,
                                    snapshot = snap,
                                    cwd = snap.cwd,
                                    isLoading = false,
                                    statusBanner = null,
                                ),
                            )
                        }
                    }
                }
                .onFailure { err ->
                    _state.update { it.copy(vmInspector = it.vmInspector.copy(isLoading = false, statusBanner = err.message)) }
                }
        }
    }

    fun toggleVmTakeOver() {
        _state.update { it.copy(vmInspector = it.vmInspector.copy(takenOver = !it.vmInspector.takenOver)) }
    }

    fun enableVmTakeOver() {
        _state.update { it.copy(vmInspector = it.vmInspector.copy(takenOver = true)) }
    }

    fun tapCloudVmScreen(
        botId: String,
        localX: Float,
        localY: Float,
        viewportWidth: Float,
        viewportHeight: Float,
    ) {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        val snap = _state.value.vmInspector.snapshot
        val vmW = snap?.width ?: CloudVmPointerMath.DEFAULT_SCREEN_WIDTH
        val vmH = snap?.height ?: CloudVmPointerMath.DEFAULT_SCREEN_HEIGHT
        val mapped = CloudVmPointerMath.scaleCloudVmPointerContain(
            localX = localX.toDouble(),
            localY = localY.toDouble(),
            renderedWidth = viewportWidth.toDouble(),
            renderedHeight = viewportHeight.toDouble(),
            vmWidth = vmW,
            vmHeight = vmH,
        ) ?: return

        val nextSeq = _state.value.vmInspector.screenSeq + 1L
        _state.update {
            it.copy(
                vmInspector = it.vmInspector.copy(
                    botId = ownerId,
                    takenOver = true,
                    sendingInput = true,
                    screenSeq = nextSeq,
                    statusBanner = "Sending click (${mapped.x}, ${mapped.y})...",
                ),
            )
        }

        viewModelScope.launch {
            runCatching {
                api.sendCloudVmInput(
                    sessionCookie = secureStore.sessionCookie,
                    apiKey = secureStore.apiKey,
                    botId = ownerId,
                    input = CloudVmInputRequest(action = "click", x = mapped.x, y = mapped.y, button = 1),
                )
            }.onSuccess { updated ->
                _state.update { st ->
                    val shouldApply = nextSeq >= st.vmInspector.screenSeq
                    st.copy(
                        vmInspector = st.vmInspector.copy(
                            snapshot = if (shouldApply) updated else st.vmInspector.snapshot,
                            powerState = if (shouldApply) updated.vm.powerState else st.vmInspector.powerState,
                            sendingInput = false,
                            statusBanner = "Clicked (${mapped.x}, ${mapped.y})",
                        ),
                    )
                }
            }.onFailure { err ->
                _state.update { it.copy(vmInspector = it.vmInspector.copy(sendingInput = false)) }
                showToast(err.message ?: "Click failed.")
            }
        }
    }

    fun sendCloudVmTextOrKey(botId: String, text: String? = null, key: String? = null, url: String? = null) {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        val input = when {
            !url.isNullOrBlank() -> CloudVmInputRequest(action = "navigate", url = url.trim())
            !text.isNullOrBlank() -> CloudVmInputRequest(action = "type", text = text)
            !key.isNullOrBlank() -> CloudVmInputRequest(action = "key", key = key)
            else -> return
        }
        viewModelScope.launch {
            runCatching { api.sendCloudVmInput(secureStore.sessionCookie, secureStore.apiKey, ownerId, input) }
                .onSuccess { updated ->
                    _state.update { it.copy(vmInspector = it.vmInspector.copy(snapshot = updated, powerState = updated.vm.powerState)) }
                }
                .onFailure { err -> showToast(err.message ?: "VM input failed.") }
        }
    }

    fun openZedInCloudVm(botId: String) {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        viewModelScope.launch {
            _state.update { it.copy(vmInspector = it.vmInspector.copy(isLoading = true, statusBanner = "Opening Zed editor...")) }
            runCatching { api.openZedInCloudVm(secureStore.sessionCookie, secureStore.apiKey, ownerId) }
                .onSuccess { res ->
                    _state.update {
                        it.copy(
                            vmInspector = it.vmInspector.copy(
                                isLoading = false,
                                statusBanner = if (res.exitCode == 0) "Zed launched on Screen" else res.stderr.ifBlank { "Zed exit ${res.exitCode}" },
                            ),
                        )
                    }
                    refreshCloudVmScreen(ownerId)
                }
                .onFailure { err ->
                    _state.update { it.copy(vmInspector = it.vmInspector.copy(isLoading = false, statusBanner = err.message)) }
                }
        }
    }

    fun runCloudVmTerminal(botId: String, command: String) {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        val clean = command.trim()
        if (clean.isEmpty()) return
        val knownSecrets = _state.value.vaultSecrets.map { it.value }
        viewModelScope.launch {
            _state.update { it.copy(vmInspector = it.vmInspector.copy(isLoading = true)) }
            runCatching { api.runCloudVmTerminal(secureStore.sessionCookie, secureStore.apiKey, ownerId, clean) }
                .onSuccess { res ->
                    val chunk = buildString {
                        append("$ ").append(clean).append('\n')
                        if (res.stdout.isNotBlank()) append(OnePasswordRef.redactSecrets(res.stdout, knownSecrets)).append('\n')
                        if (res.stderr.isNotBlank()) append(OnePasswordRef.redactSecrets(res.stderr, knownSecrets)).append('\n')
                    }
                    _state.update {
                        it.copy(
                            vmInspector = it.vmInspector.copy(
                                isLoading = false,
                                cwd = res.cwd,
                                terminalOutput = (it.vmInspector.terminalOutput + chunk).takeLast(12_000),
                            ),
                        )
                    }
                }
                .onFailure { err ->
                    _state.update { it.copy(vmInspector = it.vmInspector.copy(isLoading = false, statusBanner = err.message)) }
                }
        }
    }

    fun listCloudVmFiles(botId: String, subpath: String = "") {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        viewModelScope.launch {
            _state.update { it.copy(vmInspector = it.vmInspector.copy(isLoading = true)) }
            runCatching { api.listCloudVmFiles(secureStore.sessionCookie, secureStore.apiKey, ownerId, subpath) }
                .onSuccess { res ->
                    _state.update {
                        it.copy(
                            vmInspector = it.vmInspector.copy(
                                isLoading = false,
                                files = res.entries,
                                currentPath = subpath,
                                cwd = res.path,
                                previewFileName = null,
                                previewFileContent = null,
                            ),
                        )
                    }
                }
                .onFailure { err ->
                    _state.update { it.copy(vmInspector = it.vmInspector.copy(isLoading = false, statusBanner = err.message)) }
                }
        }
    }

    fun readCloudVmFile(botId: String, name: String) {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        val prefix = _state.value.vmInspector.currentPath.trim('/')
        val full = if (prefix.isEmpty()) "/workspace/$name" else "/workspace/$prefix/$name"
        val knownSecrets = _state.value.vaultSecrets.map { it.value }
        viewModelScope.launch {
            runCatching { api.readCloudVmFilePreview(secureStore.sessionCookie, secureStore.apiKey, ownerId, full) }
                .onSuccess { content ->
                    _state.update {
                        it.copy(
                            vmInspector = it.vmInspector.copy(
                                previewFileName = name,
                                previewFileContent = OnePasswordRef.redactSecrets(content, knownSecrets),
                            ),
                        )
                    }
                }
                .onFailure { err -> showToast(err.message ?: "Could not read file.") }
        }
    }

    fun wipeCloudVmFiles(botId: String) {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        viewModelScope.launch {
            runCatching { api.wipeCloudVmFiles(secureStore.sessionCookie, secureStore.apiKey, ownerId) }
                .onSuccess {
                    _state.update {
                        it.copy(
                            vmInspector = it.vmInspector.copy(
                                files = emptyList(),
                                previewFileName = null,
                                previewFileContent = null,
                                statusBanner = "Workspace wiped cleanly.",
                            ),
                        )
                    }
                }
                .onFailure { err -> showToast(err.message ?: "Could not wipe files.") }
        }
    }

    // ========================================================================
    // 24/7 Cloud Routines (B19)
    // ========================================================================

    fun createRoutine(botId: String, title: String, instruction: String, cron: String, runInCloud: Boolean) {
        val cleanInstruction = instruction.trim()
        if (cleanInstruction.isEmpty()) return
        val routineId = "rtn-${UUID.randomUUID().toString().take(8)}"
        val bot = _state.value.bots.firstOrNull { it.id == botId }
        val request = UpsertRoutineRequest(
            botId = botId,
            groupId = if (bot?.isGroup == true) botId else null,
            title = title.trim().ifEmpty { cleanInstruction.take(48) },
            instruction = cleanInstruction,
            cron = cron.trim().ifEmpty { "0 9 * * 1-5" },
            enabled = true,
            runInCloud = runInCloud,
        )
        val optimistic = CloudRoutine(
            id = routineId,
            botId = request.botId,
            groupId = request.groupId,
            title = request.title,
            instruction = request.instruction,
            cron = request.cron,
            enabled = true,
            runInCloud = runInCloud,
            nextRunAt = "Scheduled",
        )
        _state.update { it.copy(routines = listOf(optimistic) + it.routines) }

        viewModelScope.launch {
            runCatching { api.upsertRoutine(secureStore.sessionCookie, secureStore.apiKey, routineId, request) }
                .onSuccess { saved ->
                    _state.update { st ->
                        st.copy(routines = st.routines.map { if (it.id == routineId) saved else it })
                    }
                    showToast("24/7 Cloud Routine saved.")
                }
                .onFailure {
                    showToast("Saved routine locally (will sync when online).")
                }
        }
    }

    fun toggleRoutineCloud(routine: CloudRoutine) {
        val updated = routine.copy(runInCloud = !routine.runInCloud)
        _state.update { st -> st.copy(routines = st.routines.map { if (it.id == routine.id) updated else it }) }
        viewModelScope.launch {
            runCatching {
                api.upsertRoutine(
                    secureStore.sessionCookie,
                    secureStore.apiKey,
                    routine.id,
                    UpsertRoutineRequest(
                        botId = updated.botId,
                        groupId = updated.groupId,
                        title = updated.title,
                        instruction = updated.instruction,
                        cron = updated.cron,
                        timezone = updated.timezone,
                        enabled = updated.enabled,
                        runInCloud = updated.runInCloud,
                    ),
                )
            }
        }
    }

    fun toggleRoutineEnabled(routine: CloudRoutine) {
        val updated = routine.copy(enabled = !routine.enabled)
        _state.update { st -> st.copy(routines = st.routines.map { if (it.id == routine.id) updated else it }) }
        viewModelScope.launch {
            runCatching {
                api.upsertRoutine(
                    secureStore.sessionCookie,
                    secureStore.apiKey,
                    routine.id,
                    UpsertRoutineRequest(
                        botId = updated.botId,
                        groupId = updated.groupId,
                        title = updated.title,
                        instruction = updated.instruction,
                        cron = updated.cron,
                        timezone = updated.timezone,
                        enabled = updated.enabled,
                        runInCloud = updated.runInCloud,
                    ),
                )
            }
        }
    }

    fun runRoutineNow(routineId: String) {
        viewModelScope.launch {
            _state.update { it.copy(routinesBusy = true) }
            runCatching { api.runRoutineNow(secureStore.sessionCookie, secureStore.apiKey, routineId) }
                .onSuccess { runRecord ->
                    _state.update {
                        it.copy(
                            routinesBusy = false,
                            routineRuns = listOf(runRecord) + it.routineRuns,
                            toastMessage = "Routine run dispatched.",
                        )
                    }
                }
                .onFailure { err ->
                    _state.update { it.copy(routinesBusy = false) }
                    showToast(err.message ?: "Could not trigger routine run.")
                }
        }
    }

    fun deleteRoutine(routineId: String) {
        _state.update { st -> st.copy(routines = st.routines.filterNot { it.id == routineId }) }
        viewModelScope.launch {
            runCatching { api.deleteRoutine(secureStore.sessionCookie, secureStore.apiKey, routineId) }
        }
    }

    fun refreshRoutineRuns(routineId: String? = null) {
        viewModelScope.launch {
            runCatching { api.listRoutineRuns(secureStore.sessionCookie, secureStore.apiKey, routineId) }
                .onSuccess { runs -> _state.update { it.copy(routineRuns = runs) } }
        }
    }

    // ========================================================================
    // Voice (Duplex Voice & Voice Cloning)
    // ========================================================================

    fun selectBotVoice(botId: String, voiceId: String) {
        _state.update { st ->
            st.copy(bots = st.bots.map { if (it.id == botId) it.copy(voiceId = voiceId) else it })
        }
    }

    fun toggleBotDuplexVoice(botId: String) {
        _state.update { st ->
            st.copy(bots = st.bots.map { if (it.id == botId) it.copy(duplexEnabled = !it.duplexEnabled) else it })
        }
    }

    fun previewVoice(voiceId: String) {
        viewModelScope.launch {
            _state.update { it.copy(isPlayingVoiceId = voiceId, voiceStatusMessage = "Synthesizing preview...") }
            runCatching {
                api.synthesizeSpeech(
                    sessionCookie = secureStore.sessionCookie,
                    apiKey = secureStore.apiKey,
                    text = "Hello, this is your Eigna Bot voice ready for live duplex conversation.",
                    voiceId = voiceId,
                )
            }.onSuccess { speech ->
                _state.update { it.copy(voiceStatusMessage = "Playing preview") }
                voiceController.playBase64Audio(speech.audioB64, speech.mimeType) {
                    _state.update { it.copy(isPlayingVoiceId = null, voiceStatusMessage = null) }
                }
            }.onFailure { err ->
                _state.update { it.copy(isPlayingVoiceId = null, voiceStatusMessage = err.message) }
            }
        }
    }

    fun startRecordingVoiceClone(voiceName: String) {
        val cleanName = voiceName.trim().ifEmpty { "Owner Voice" }
        viewModelScope.launch {
            _state.update { it.copy(isRecordingVoice = true, voiceStatusMessage = "Recording 6s sample... speak naturally") }
            val wavB64 = runCatching { voiceController.recordSample(maxDurationMs = 6_000L) }.getOrNull()
            _state.update { it.copy(isRecordingVoice = false) }
            if (wavB64.isNullOrBlank()) {
                _state.update { it.copy(voiceStatusMessage = "Microphone permission required to record voice clone.") }
                return@launch
            }
            _state.update { it.copy(voiceStatusMessage = "Cloning voice \"$cleanName\"...") }
            runCatching {
                api.cloneVoice(
                    sessionCookie = secureStore.sessionCookie,
                    apiKey = secureStore.apiKey,
                    request = CloneVoiceRequest(name = cleanName, audioB64 = wavB64),
                )
            }.onSuccess { cloned ->
                _state.update {
                    it.copy(
                        voices = it.voices + cloned,
                        voiceStatusMessage = "Cloned voice \"${cloned.name}\" ready.",
                    )
                }
            }.onFailure { err ->
                _state.update { it.copy(voiceStatusMessage = err.message ?: "Voice cloning failed.") }
            }
        }
    }

    fun stopRecordingVoiceClone() {
        voiceController.stopRecording()
    }

    // ========================================================================
    // Plugins, 1-Click OAuth (B17/B19), 1Password (op://) & Streamable HTTP MCP
    // ========================================================================

    fun startPluginOneClickOAuth(context: Context, slug: String) {
        pendingOAuthPluginSlug = slug
        viewModelScope.launch {
            runCatching {
                api.startPluginOAuth(
                    sessionCookie = secureStore.sessionCookie,
                    apiKey = secureStore.apiKey,
                    providerSlug = slug,
                    redirectUri = EignaApiClient.ANDROID_PLUGIN_OAUTH_REDIRECT_URI,
                )
            }.onSuccess { started ->
                BrowserLauncher.openUrl(context, started.authorizeUrl)
            }.onFailure { err ->
                showToast(err.message ?: "1-click browser connect unavailable for $slug. Use manual token setup.")
            }
        }
    }

    private fun completePluginOAuthExchange(handoffCode: String, providerHint: String) {
        val slug = pendingOAuthPluginSlug ?: providerHint
        viewModelScope.launch {
            runCatching {
                api.exchangePluginOAuth(secureStore.sessionCookie, secureStore.apiKey, handoffCode)
            }.onSuccess { exchanged ->
                val targetSlug = exchanged.provider.ifBlank { slug }
                _state.update { st ->
                    st.copy(
                        plugins = st.plugins.map { plugin ->
                            if (plugin.slug.equals(targetSlug, ignoreCase = true) ||
                                (targetSlug == "google-workspace" && plugin.slug in listOf("gmail", "google-calendar", "google-drive", "google-sheets"))
                            ) {
                                val updatedAccounts = (plugin.accounts + exchanged.accountLabel).filter { it.isNotBlank() }.distinct()
                                plugin.copy(
                                    connected = true,
                                    enabled = true,
                                    accountLabel = exchanged.accountLabel.ifBlank { plugin.accountLabel },
                                    accounts = updatedAccounts,
                                    needsYouBadge = false,
                                )
                            } else {
                                plugin
                            }
                        },
                        toastMessage = "Connected $targetSlug (${exchanged.accountLabel}).",
                    )
                }
            }.onFailure { err ->
                showToast(err.message ?: "Could not finish plugin OAuth.")
            }
        }
    }

    fun connectPluginManual(slug: String, accountLabel: String, tokenOrSecret: String) {
        if (tokenOrSecret.isBlank()) {
            showToast("Enter a token or credential first.")
            return
        }
        val cleanLabel = accountLabel.trim().ifEmpty { "Configured" }
        // Store credentials strictly inside Android Keystore EncryptedSharedPreferences
        val existingMap = secureStore.pluginTokensJson?.let { raw ->
            runCatching { EignaApiClient.EignaJson.decodeFromString<Map<String, String>>(raw) }.getOrNull()
        }.orEmpty()
        secureStore.pluginTokensJson = EignaApiClient.EignaJson.encodeToString(existingMap + (slug to tokenOrSecret.trim()))

        _state.update { st ->
            st.copy(
                plugins = st.plugins.map { p ->
                    if (p.slug == slug) {
                        val accts = (p.accounts + cleanLabel).distinct()
                        p.copy(
                            connected = true,
                            enabled = true,
                            accountLabel = cleanLabel,
                            accounts = accts,
                            needsYouBadge = false,
                        )
                    } else {
                        p
                    }
                },
                toastMessage = "Saved $slug plugin credentials securely in Android Keystore.",
            )
        }
    }

    fun disconnectPlugin(slug: String) {
        _state.update { st ->
            st.copy(
                plugins = st.plugins.map { p ->
                    if (p.slug == slug) p.copy(connected = false, accountLabel = null, accounts = emptyList()) else p
                },
                toastMessage = "Disconnected $slug.",
            )
        }
    }

    fun defaultChannelPairingBotId(): String {
        val bots = _state.value.bots
        val topLevel = BotTopology.topLevelBots(bots).filterNot { it.isGroup }
        val selected = _state.value.selectedBotId
        if (!selected.isNullOrBlank() && bots.none { it.id == selected && it.isGroup }) {
            val ownerId = BotTopology.vmOwnerBotId(bots, selected)
            val bot = topLevel.firstOrNull { it.id == ownerId }
            if (bot?.cloudEnabled == true) return bot.id
        }
        return topLevel.firstOrNull { it.cloudEnabled && !it.isOrchestrator }?.id
            ?: topLevel.firstOrNull { it.cloudEnabled }?.id
            ?: topLevel.firstOrNull()?.id
            ?: "cw-general"
    }

    fun openChannelPairing(botId: String? = null, channel: String = "whatsapp") {
        val bots = _state.value.bots
        val targetBot = botId
            ?.takeIf { it.isNotBlank() && bots.none { b -> b.id == it && b.isGroup } }
            ?.let { BotTopology.vmOwnerBotId(bots, it) }
            ?: defaultChannelPairingBotId()
        val norm = channel.trim().lowercase().let { if (it == "signal" || it == "telegram") it else "whatsapp" }
        _state.update {
            it.copy(
                channelPairing = it.channelPairing.copy(
                    open = true,
                    botId = targetBot,
                    selectedChannel = norm,
                    error = null,
                ),
            )
        }
        refreshChannels(targetBot)
    }

    fun closeChannelPairing() {
        _state.update { it.copy(channelPairing = it.channelPairing.copy(open = false, error = null)) }
    }

    fun selectPairingChannel(channel: String) {
        val norm = channel.trim().lowercase().let { if (it == "signal" || it == "telegram") it else "whatsapp" }
        _state.update {
            it.copy(channelPairing = it.channelPairing.copy(selectedChannel = norm, error = null))
        }
    }

    fun refreshChannels(botId: String = _state.value.channelPairing.botId) {
        if (botId.isBlank()) return
        viewModelScope.launch {
            _state.update { it.copy(channelPairing = it.channelPairing.copy(loading = true)) }
            runCatching { api.fetchCloudVmChannels(secureStore.sessionCookie, secureStore.apiKey, botId) }
                .onSuccess { resp ->
                    _state.update {
                        it.copy(
                            channelPairing = it.channelPairing.copy(
                                loading = false,
                                error = null,
                                channels = resp.channels,
                            ),
                        )
                    }
                }
                .onFailure { err ->
                    _state.update {
                        it.copy(channelPairing = it.channelPairing.copy(loading = false, error = err.message))
                    }
                }
        }
    }

    fun startChannelPair(channel: String, forceRefresh: Boolean = true) {
        val botId = _state.value.channelPairing.botId.ifBlank { defaultChannelPairingBotId() }
        viewModelScope.launch {
            _state.update { it.copy(channelPairing = it.channelPairing.copy(busy = true, error = null)) }
            runCatching {
                api.startCloudVmChannelPair(
                    sessionCookie = secureStore.sessionCookie,
                    apiKey = secureStore.apiKey,
                    botId = botId,
                    channel = channel,
                    forceRefresh = forceRefresh,
                )
            }.onSuccess { updated ->
                upsertChannelState(updated)
            }.onFailure { err ->
                _state.update { it.copy(channelPairing = it.channelPairing.copy(busy = false, error = err.message)) }
            }
        }
    }

    fun sendChannelAction(channel: String, request: ChannelActionRequest) {
        val botId = _state.value.channelPairing.botId.ifBlank { defaultChannelPairingBotId() }
        viewModelScope.launch {
            _state.update { it.copy(channelPairing = it.channelPairing.copy(busy = true, error = null)) }
            runCatching {
                api.sendCloudVmChannelAction(
                    sessionCookie = secureStore.sessionCookie,
                    apiKey = secureStore.apiKey,
                    botId = botId,
                    channel = channel,
                    request = request,
                )
            }.onSuccess { updated ->
                upsertChannelState(updated)
            }.onFailure { err ->
                _state.update { it.copy(channelPairing = it.channelPairing.copy(busy = false, error = err.message)) }
            }
        }
    }

    private fun upsertChannelState(updated: ChannelState) {
        _state.update { st ->
            val current = st.channelPairing.channels
            val next = if (current.any { it.channel.equals(updated.channel, ignoreCase = true) }) {
                current.map { if (it.channel.equals(updated.channel, ignoreCase = true)) updated else it }
            } else {
                current + updated
            }
            st.copy(channelPairing = st.channelPairing.copy(busy = false, error = null, channels = next))
        }
    }

    fun addOnePasswordRef(rawUri: String, silent: Boolean = false) {
        val parsed = OnePasswordRef.parse(rawUri)
        if (parsed == null) {
            if (!silent) showToast("Use exact format: op://<vault>/<item>/<field>")
            return
        }
        val updated = (_state.value.onePasswordRefs + parsed).distinctBy { it.canonicalUri }
        secureStore.onePasswordRefsJson = EignaApiClient.EignaJson.encodeToString(updated.map { it.canonicalUri })
        _state.update { st ->
            st.copy(
                onePasswordRefs = updated,
                plugins = st.plugins.map { p ->
                    if (p.slug == "1password") {
                        p.copy(connected = true, accountLabel = "${updated.size} op:// ref(s)")
                    } else {
                        p
                    }
                },
            )
        }
        if (!silent) showToast("Added metadata-only 1Password reference (${parsed.vault}/${parsed.item}).")
    }

    fun removeOnePasswordRef(canonicalUri: String) {
        val updated = _state.value.onePasswordRefs.filterNot { it.canonicalUri == canonicalUri }
        secureStore.onePasswordRefsJson = EignaApiClient.EignaJson.encodeToString(updated.map { it.canonicalUri })
        _state.update { it.copy(onePasswordRefs = updated) }
    }

    fun addOrProbeCustomMcp(name: String, endpointUrl: String, bearerToken: String? = null) {
        val cleanName = name.trim().ifEmpty { "Custom MCP" }
        val cleanUrl = endpointUrl.trim()
        if (!cleanUrl.startsWith("https://") && !cleanUrl.startsWith("http://")) {
            showToast("Enter a valid https:// or http:// MCP endpoint.")
            return
        }
        val slug = "mcp-" + cleanName.lowercase().replace(Regex("[^a-z0-9]+"), "-").trim('-').take(32)
        val entry = CustomMcpServer(
            slug = slug,
            name = cleanName,
            endpointUrl = cleanUrl,
            lastStatus = "Probing MCP 2025-03-26...",
        )
        val current = _state.value.customMcps.filterNot { it.slug == slug } + entry
        _state.update { it.copy(customMcps = current) }

        viewModelScope.launch {
            runCatching { api.probeStreamableHttpMcp(cleanUrl, bearerToken) }
                .onSuccess { tools ->
                    val updatedList = _state.value.customMcps.map {
                        if (it.slug == slug) {
                            it.copy(
                                connected = true,
                                tools = tools,
                                lastStatus = "Connected · ${tools.size} tool(s)",
                            )
                        } else {
                            it
                        }
                    }
                    secureStore.customMcpsJson = EignaApiClient.EignaJson.encodeToString(updatedList)
                    _state.update { it.copy(customMcps = updatedList, toastMessage = "$cleanName ready (${tools.size} tools).") }
                }
                .onFailure { err ->
                    val updatedList = _state.value.customMcps.map {
                        if (it.slug == slug) {
                            it.copy(connected = false, lastStatus = err.message ?: "Probe failed")
                        } else {
                            it
                        }
                    }
                    secureStore.customMcpsJson = EignaApiClient.EignaJson.encodeToString(updatedList)
                    _state.update { it.copy(customMcps = updatedList) }
                }
        }
    }

    fun removeCustomMcp(slug: String) {
        val updated = _state.value.customMcps.filterNot { it.slug == slug }
        secureStore.customMcpsJson = EignaApiClient.EignaJson.encodeToString(updated)
        _state.update { it.copy(customMcps = updated) }
    }

    // ========================================================================
    // Approvals (Needs You Queue)
    // ========================================================================

    fun decideApproval(id: String, approve: Boolean) {
        val nextStatus = if (approve) "approved" else "denied"
        _state.update { st ->
            st.copy(
                approvals = st.approvals.map { if (it.id == id) it.copy(status = nextStatus) else it },
                toastMessage = if (approve) "Action approved and resumed." else "Action denied.",
            )
        }
    }

    // ========================================================================
    // Theme, Org Brand Accent & Zero-Knowledge Vault
    // ========================================================================

    fun setDarkTheme(dark: Boolean) {
        secureStore.themeMode = if (dark) "dark" else "light"
        _state.update { it.copy(darkTheme = dark) }
    }

    fun toggleApplyOrgBrandTheme(apply: Boolean) {
        _state.update { it.copy(applyOrgBrandTheme = apply) }
    }

    fun saveOrgBrandAccent(accentHex: String) {
        val clean = accentHex.trim().uppercase()
        if (!Regex("^#[0-9A-F]{6}$").matches(clean)) {
            showToast("Use #RRGGBB hex format.")
            return
        }
        val prev = _state.value.orgBrandTheme
        val next = BrandThemePalette(
            primary = prev?.primary ?: "#101114",
            accent = clean,
            bg = prev?.bg ?: "#0B0C0E",
        )
        secureStore.brandThemeJson = EignaApiClient.EignaJson.encodeToString(next)
        _state.update { it.copy(orgBrandTheme = next, applyOrgBrandTheme = true) }
        viewModelScope.launch {
            runCatching { api.putOrgTheme(secureStore.sessionCookie, secureStore.apiKey, next, prev) }
                .onSuccess { showToast("Organization brand accent updated.") }
                .onFailure { showToast("Applied brand accent locally.") }
        }
    }

    fun resetOrgBrandTheme() {
        val prev = _state.value.orgBrandTheme
        secureStore.brandThemeJson = null
        _state.update { it.copy(orgBrandTheme = null) }
        viewModelScope.launch {
            runCatching { api.putOrgTheme(secureStore.sessionCookie, secureStore.apiKey, null, prev) }
        }
        showToast("Restored default Eigna theme.")
    }

    fun saveVaultSecret(rawKey: String, rawValue: String) {
        val key = rawKey.trim().replace(Regex("[-\\s]+"), "_").uppercase()
        if (!Regex("^[A-Z_][A-Z0-9_]{0,63}$").matches(key)) {
            showToast("Key must match A-Z, 0-9, and underscore (e.g. STRIPE_API_KEY).")
            return
        }
        val value = rawValue.trim()
        if (value.isEmpty() || value.contains('\n') || value.contains('\r')) {
            showToast("Secret value must be a non-empty single line.")
            return
        }
        val updated = _state.value.vaultSecrets.filterNot { it.key == key } + VaultSecretItem(key = key, value = value)
        secureStore.vaultSecretsJson = EignaApiClient.EignaJson.encodeToString(updated)
        _state.update { it.copy(vaultSecrets = updated, toastMessage = "Sealed $key in Android Keystore Vault.") }
    }

    fun deleteVaultSecret(key: String) {
        val updated = _state.value.vaultSecrets.filterNot { it.key == key }
        secureStore.vaultSecretsJson = EignaApiClient.EignaJson.encodeToString(updated)
        _state.update { it.copy(vaultSecrets = updated, toastMessage = "Removed $key from Vault.") }
    }

    fun syncVaultToVm(botId: String) {
        val currentBots = _state.value.bots
        if (currentBots.any { it.id == botId && it.isGroup }) return
        val ownerId = BotTopology.vmOwnerBotId(currentBots, botId)
        val map = _state.value.vaultSecrets.associate { it.key to it.value }
        viewModelScope.launch {
            runCatching { api.syncCloudVmVault(secureStore.sessionCookie, secureStore.apiKey, ownerId, map) }
                .onSuccess { res -> showToast("Synced ${res.count} Vault secret(s) to Cloud VM.") }
                .onFailure { err -> showToast(err.message ?: "Vault sync failed.") }
        }
    }

    override fun onCleared() {
        super.onCleared()
        voiceController.stopPlayback()
        voiceController.stopRecording()
    }

    companion object {
        val MCP_PRESETS: List<McpPreset> = listOf(
            McpPreset(
                slug = "mcp-whatsapp-business-tools",
                name = "WhatsApp Business Tools MCP",
                description = "Send approved WhatsApp Business Cloud API templates, inspect threads, and route replies.",
                defaultUrl = "https://api.eigna.ai/v1/mcp/whatsapp-business",
                badge = "Messaging",
            ),
            McpPreset(
                slug = "mcp-eigna-hq",
                name = "Eigna HQ MCP",
                description = "Workspace governance, model versions, training status, and org telemetry.",
                defaultUrl = "https://api.eigna.ai/v1/mcp/hq",
                badge = "Workspace",
            ),
            McpPreset(
                slug = "mcp-edel-markets",
                name = "Edel Markets",
                description = "Spot, Perps, Swaps / RFQ, calibrated forecasts, risk checks, and gated trade actions.",
                defaultUrl = "https://mcp.edel-api.xyz/mcp",
                badge = "Finance & Trading",
            ),
            McpPreset(
                slug = "mcp-onepassword-connect",
                name = "1Password Connect",
                description = "Metadata-only op:// item discovery via 1Password Connect Server without leaking raw secrets.",
                defaultUrl = "http://127.0.0.1:8080/mcp",
                badge = "Secrets",
            ),
            McpPreset(
                slug = "mcp-figma",
                name = "Figma MCP",
                description = "Design context, components, tokens, and frame screenshots via Figma Streamable HTTP MCP.",
                defaultUrl = "https://mcp.figma.com/mcp",
                badge = "Design",
            ),
        )

        private fun nowTimeLabel(): String =
            SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date())

        fun defaultModelsCatalog(): List<EignaModelItem> = listOf(
            EignaModelItem(
                id = "eigna-base",
                name = "Eigna Base",
                kind = "base",
                status = "ready",
                version = "v1",
                tier = "base",
                protocolUri = "eigna://base/eigna-base",
            ),
            EignaModelItem(
                id = "eigna-coding-v1",
                name = "Coding Specialist",
                kind = "coding",
                status = "ready",
                version = "v1.4",
                tier = "company",
                business = "coding",
                protocolUri = "eigna://org/workspace/model/eigna-coding-v1",
            ),
            EignaModelItem(
                id = "eigna-finance-v1",
                name = "Finance & Ops Specialist",
                kind = "finance",
                status = "ready",
                version = "v1.2",
                tier = "company",
                business = "finance",
                protocolUri = "eigna://org/workspace/model/eigna-finance-v1",
            ),
            EignaModelItem(
                id = "kata-voice-duplex-v1",
                name = "Duplex Voice",
                kind = "voice",
                status = "ready",
                version = "v1",
                tier = "base",
                supportsVoice = true,
                protocolUri = "eigna://base/kata-voice-duplex-v1",
            ),
        )

        fun defaultBotsCatalog(): List<BotProfile> = listOf(
            BotProfile(
                id = "cw-general",
                name = "Orchestrator Bot",
                role = "Workspace Orchestrator",
                modelId = "eigna-base",
                isOrchestrator = true,
                pinned = true,
                cloudEnabled = true,
                cloudPowerState = "awake",
                voiceId = "eigna-aria",
                skills = listOf("/brief", "/delegate", "/routine", "/vm"),
                lastPreview = "Ready to coordinate Bots, Routines, and Cloud VMs.",
                updatedAtLabel = "Now",
            ),
            BotProfile(
                id = "bot-engineering",
                name = "Build Engineer",
                role = "Coding & Release Specialist",
                modelId = "eigna-coding-v1",
                pinned = true,
                cloudEnabled = true,
                cloudPowerState = "sleeping",
                voiceId = "eigna-atlas",
                skills = listOf("/review", "/test", "/zed"),
                lastPreview = "Cloud VM standby · Open Zed anytime.",
                updatedAtLabel = "12m",
            ),
            BotProfile(
                id = "grp-exec-ops",
                name = "Morning Ops Group",
                role = "Multi-Bot Group",
                modelId = "eigna-base",
                isGroup = true,
                memberBotIds = listOf("cw-general", "bot-engineering"),
                cloudEnabled = true,
                cloudPowerState = "sleeping",
                skills = listOf("/standup", "/digest"),
                lastPreview = "Daily 9:00 brief scheduled in 24/7 Cloud.",
                updatedAtLabel = "1h",
            ),
        )

        fun defaultInitialMessages(): Map<String, List<ChatMessageItem>> = mapOf(
            "cw-general" to listOf(
                ChatMessageItem(
                    id = "m-welcome-orch",
                    botId = "cw-general",
                    role = "assistant",
                    content = "Welcome to **Eigna Bots v0.21.0** for Android.\n\n- View inline **Candlestick Charts** in chat and tap **Open in Canvas** on any chart, strategy JSON, or document to request targeted Bot changes.\n- Tap any awake **Cloud VM Screen** directly for instant clicks (with Fullscreen & Open Zed), **24/7 Routines**, **Duplex Voice**, and **Skills** via the top-right inspector button.",
                    timestampLabel = "Now",
                ),
            ),
            "bot-engineering" to listOf(
                ChatMessageItem(
                    id = "m-welcome-eng",
                    botId = "bot-engineering",
                    role = "assistant",
                    content = "Build Engineer online. Tap the inspector icon to wake my isolated Cloud VM, launch **Open Zed**, or run terminal commands.",
                    timestampLabel = "12m",
                ),
            ),
            "grp-exec-ops" to listOf(
                ChatMessageItem(
                    id = "m-welcome-grp",
                    botId = "grp-exec-ops",
                    role = "assistant",
                    content = "Morning Ops Group ready. All member Bots share this thread and run scheduled 24/7 Cloud Routines together.",
                    timestampLabel = "1h",
                ),
            ),
        )

        fun defaultRoutinesCatalog(): List<CloudRoutine> = listOf(
            CloudRoutine(
                id = "rtn-morning-brief",
                botId = "cw-general",
                title = "Weekday Morning Executive Brief",
                instruction = "Every weekday at 8:30 summarize priority emails, GitHub PRs, and Stripe billing events.",
                cron = "30 8 * * 1-5",
                timezone = "UTC",
                enabled = true,
                runInCloud = true,
                nextRunAt = "Tomorrow 08:30 UTC",
                lastStatus = "succeeded",
                lastSummary = "Summarized 6 threads and 2 open PRs.",
            ),
            CloudRoutine(
                id = "rtn-group-digest",
                botId = "grp-exec-ops",
                groupId = "grp-exec-ops",
                title = "Daily Group Ops Digest",
                instruction = "Daily at 9:00 compile team blockers and Cloud VM health into Morning Ops Group.",
                cron = "0 9 * * *",
                timezone = "UTC",
                enabled = true,
                runInCloud = true,
                nextRunAt = "Tomorrow 09:00 UTC",
            ),
        )

        fun defaultPluginsCatalog(): List<PluginEntry> = listOf(
            // 1-Click OAuth & Google Workspace
            PluginEntry(
                slug = "google-workspace",
                name = "Google Workspace",
                description = "Unified 1-click OAuth bundle connecting Multi-Gmail, Calendar, Drive, and Sheets together.",
                section = PluginSection.OAUTH_WORKSPACE.name,
                supportsOneClickOAuth = true,
                badge = "Bundle",
            ),
            PluginEntry(
                slug = "gmail",
                name = "Multi-Gmail",
                description = "Connect multiple Gmail inboxes to search threads, read mail, and create drafts.",
                section = PluginSection.OAUTH_WORKSPACE.name,
                supportsOneClickOAuth = true,
                badge = "Multi-Account",
            ),
            PluginEntry(
                slug = "google-calendar",
                name = "Google Calendar",
                description = "Inspect upcoming meetings, check availability, and schedule events.",
                section = PluginSection.OAUTH_WORKSPACE.name,
                supportsOneClickOAuth = true,
            ),
            PluginEntry(
                slug = "google-drive",
                name = "Google Drive",
                description = "Search workspace documents, folders, and shared project files.",
                section = PluginSection.OAUTH_WORKSPACE.name,
                supportsOneClickOAuth = true,
            ),
            PluginEntry(
                slug = "google-sheets",
                name = "Google Sheets",
                description = "Read ranges, audit metrics, and update reporting spreadsheets.",
                section = PluginSection.OAUTH_WORKSPACE.name,
                supportsOneClickOAuth = true,
            ),
            PluginEntry(
                slug = "github",
                name = "GitHub",
                description = "Inspect repositories, issues, pull requests, and CI status in 1 click.",
                section = PluginSection.OAUTH_WORKSPACE.name,
                supportsOneClickOAuth = true,
            ),
            PluginEntry(
                slug = "slack",
                name = "Slack",
                description = "Read channels, summarize discussions, and draft team replies.",
                section = PluginSection.OAUTH_WORKSPACE.name,
                supportsOneClickOAuth = true,
            ),
            PluginEntry(
                slug = "linear",
                name = "Linear",
                description = "Track sprint cycles, triage issues, and link engineering specs.",
                section = PluginSection.OAUTH_WORKSPACE.name,
                supportsOneClickOAuth = true,
            ),
            PluginEntry(
                slug = "stripe",
                name = "Stripe",
                description = "Audit subscriptions, invoices, and customer payment health.",
                section = PluginSection.OAUTH_WORKSPACE.name,
                supportsOneClickOAuth = true,
            ),

            // Messaging Suite
            PluginEntry(
                slug = "whatsapp",
                name = "WhatsApp Business",
                description = "WhatsApp Business Cloud API plugin plus native QR linked-device pairing.",
                section = PluginSection.MESSAGING.name,
                supportsOneClickOAuth = false,
                pairingChannel = "whatsapp",
                badge = "Cloud API + QR",
            ),
            PluginEntry(
                slug = "telegram",
                name = "Telegram",
                description = "Connect a Telegram Bot token with DM pairing controls and sender approvals.",
                section = PluginSection.MESSAGING.name,
                supportsOneClickOAuth = false,
                pairingChannel = "telegram",
            ),
            PluginEntry(
                slug = "signal",
                name = "Signal",
                description = "Link a Signal device via native QR code inside your Bot's isolated microVM.",
                section = PluginSection.MESSAGING.name,
                supportsOneClickOAuth = false,
                needsYouBadge = true,
                needsYouHint = "Outbound messages ask in Needs you",
                pairingChannel = "signal",
            ),

            // Social & Creative
            PluginEntry(
                slug = "zernio",
                name = "Zernio",
                description = "Schedule multi-channel social posts and campaign analytics.",
                section = PluginSection.SOCIAL_CREATIVE.name,
                supportsOneClickOAuth = true,
            ),
            PluginEntry(
                slug = "x",
                name = "X",
                description = "Monitor brand mentions, draft threads, and publish approval-gated posts.",
                section = PluginSection.SOCIAL_CREATIVE.name,
                supportsOneClickOAuth = true,
            ),
            PluginEntry(
                slug = "higgsfield",
                name = "Higgsfield",
                description = "Generate studio motion visuals and creative video cuts from Bot briefs.",
                section = PluginSection.SOCIAL_CREATIVE.name,
                supportsOneClickOAuth = false,
            ),
            PluginEntry(
                slug = "figma",
                name = "Figma",
                description = "Inspect files, components, design tokens, frame exports, and review comments.",
                section = PluginSection.SOCIAL_CREATIVE.name,
                supportsOneClickOAuth = false,
                needsYouBadge = true,
                needsYouHint = "Posting comments asks in Needs you",
                badge = "Design",
            ),
            PluginEntry(
                slug = "blender",
                name = "Blender",
                description = "Inspect 3D scenes, objects, materials, and viewport previews over Blender MCP.",
                section = PluginSection.SOCIAL_CREATIVE.name,
                supportsOneClickOAuth = false,
                needsYouBadge = true,
                needsYouHint = "Running bpy scripts asks in Needs you",
                badge = "3D Studio",
            ),

            // Finance & Trading
            PluginEntry(
                slug = "edel-markets",
                name = "Edel Markets",
                description = "Spot, Perps, Swaps / RFQ, calibrated forecasts, risk checks, and gated trade actions.",
                section = PluginSection.FINANCE_TRADING.name,
                supportsOneClickOAuth = false,
                needsYouBadge = true,
                needsYouHint = "Trade actions ask in Needs you",
                badge = "Finance & Trading",
            ),

            // Secrets
            PluginEntry(
                slug = "1password",
                name = "1Password",
                description = "Metadata-only op://<vault>/<item>/<field> reference discovery. Raw secrets never enter chat.",
                section = PluginSection.SECRETS.name,
                supportsOneClickOAuth = false,
                badge = "op:// Zero-Leak",
            ),
        )

        fun defaultMcpServers(): List<CustomMcpServer> = listOf(
            CustomMcpServer(
                slug = "mcp-edel-markets",
                name = "Edel Markets",
                endpointUrl = "https://mcp.edel-api.xyz/mcp",
                description = "Spot, Perps, Swaps / RFQ, calibrated forecasts, risk checks, and gated trade actions.",
                lastStatus = "Ready to probe",
            ),
        )

        fun defaultApprovalsCatalog(): List<ApprovalRequestItem> = listOf(
            ApprovalRequestItem(
                id = "apr-signal-pair",
                botId = "cw-general",
                botName = "Orchestrator Bot",
                pluginSlug = "signal",
                title = "Link Signal messaging bridge",
                summary = "Approve pairing the encrypted Signal relay in the isolated Cloud VM.",
                payloadPreview = "{\n  \"plugin\": \"signal\",\n  \"scope\": \"receive_and_draft_only\",\n  \"device\": \"eigna-cloud-vm-eu\"\n}",
                requestedAt = "Just now",
                riskLevel = "review",
            ),
            ApprovalRequestItem(
                id = "apr-gmail-send",
                botId = "cw-general",
                botName = "Orchestrator Bot",
                pluginSlug = "gmail",
                title = "Send weekly executive digest draft",
                summary = "Outbox draft prepared from 24/7 Morning Brief awaiting owner confirmation.",
                payloadPreview = "{\n  \"plugin\": \"gmail\",\n  \"action\": \"send_draft\",\n  \"recipients\": [\"team@company.com\"],\n  \"subject\": \"Weekly Ops Brief\"\n}",
                requestedAt = "14m ago",
                riskLevel = "high",
            ),
        )

        fun normalizeAccountEmail(email: String?): String? =
            email?.trim()?.lowercase()?.takeIf { it.isNotEmpty() }

        fun resetStateForAccountIsolation(state: EignaUiState): EignaUiState {
            val freshOrchestrator = defaultBotsCatalog().filter { it.isOrchestrator }.take(1)
            return state.copy(
                bots = freshOrchestrator,
                messagesByBot = emptyMap(),
                selectedBotId = null,
                streamingBotId = null,
                models = emptyList(),
                routines = emptyList(),
                routineRuns = emptyList(),
                approvals = emptyList(),
                vaultSecrets = emptyList(),
                customMcps = emptyList(),
                onePasswordRefs = emptyList(),
                orgBrandTheme = null,
                hideOrchestratorBot = false,
                vmInspector = CloudVmInspectorState(),
                channelPairing = ChannelPairingUiState(),
                voices = EignaApiClient.BUILTIN_VOICES,
            )
        }

        fun applyAccountTransition(state: EignaUiState, newAccount: EignaAccount): EignaUiState {
            val prevEmail = normalizeAccountEmail(state.accountOwnerEmail ?: state.account?.email)
            val nextEmail = normalizeAccountEmail(newAccount.email)
            val base = if (prevEmail != nextEmail) resetStateForAccountIsolation(state) else state
            return base.copy(
                account = newAccount,
                accountOwnerEmail = nextEmail,
                forceSwitchAccountHandoff = false,
            )
        }
    }
}
