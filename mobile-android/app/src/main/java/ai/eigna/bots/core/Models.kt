package ai.eigna.bots.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// ============================================================================
// Auth & Organization Session DTOs
// ============================================================================

@Serializable
data class EmailAuthStartRequest(
    val email: String,
)

@Serializable
data class EmailAuthStartResponse(
    @SerialName("challenge_id") val challengeId: String = "",
    val status: String = "sent",
    @SerialName("expires_in_secs") val expiresInSecs: Int? = null,
)

@Serializable
data class EmailAuthVerifyRequest(
    @SerialName("challenge_id") val challengeId: String,
    val code: String,
)

@Serializable
data class HandoffStartRequest(
    @SerialName("app_id") val appId: String = "corpo_web",
    @SerialName("return_id") val returnId: String = "main",
    @SerialName("code_challenge") val codeChallenge: String,
    @SerialName("code_challenge_method") val codeChallengeMethod: String = "S256",
    val provider: String? = null,
    @SerialName("redirect_uri") val redirectUri: String? = null,
)

@Serializable
data class HandoffStartResponse(
    val `object`: String = "auth.handoff",
    @SerialName("handoff_id") val handoffId: String = "",
    val status: String = "pending",
    @SerialName("authorization_url") val authorizationUrl: String = "",
    @SerialName("expires_at") val expiresAt: String = "",
)

@Serializable
data class HandoffExchangeRequest(
    @SerialName("handoff_id") val handoffId: String,
    @SerialName("app_id") val appId: String = "corpo_web",
    @SerialName("code_verifier") val codeVerifier: String,
)

@Serializable
data class SwitchOrgRequest(
    @SerialName("org_slug") val orgSlug: String,
)

@Serializable
data class EignaMembership(
    @SerialName("org_id") val orgId: String = "",
    @SerialName("org_slug") val orgSlug: String = "",
    @SerialName("org_display_name") val orgDisplayName: String = "",
    @SerialName("org_sector") val orgSector: String = "",
    val role: String = "member",
)

@Serializable
data class EignaAccount(
    val userId: String = "",
    val email: String = "",
    val name: String? = null,
    val role: String = "member",
    val orgId: String = "",
    val orgSlug: String = "",
    val orgName: String = "Workspace",
    val companyId: String? = null,
    val approved: Boolean = true,
    val memberships: List<EignaMembership> = emptyList(),
) {
    val displayName: String
        get() = name?.takeIf { it.isNotBlank() } ?: email
}

// ============================================================================
// Cloud Billing & Trial (B18: /v1/billing/cloud/status & /portal)
// ============================================================================

@Serializable
data class CloudBillingStatus(
    val plan: String = "free_local",
    val status: String = "active",
    @SerialName("is_trial") val isTrial: Boolean = false,
    @SerialName("trial_days_remaining") val trialDaysRemaining: Int = 0,
    @SerialName("trial_ends_at") val trialEndsAt: String? = null,
    @SerialName("has_stripe_billing") val hasStripeBilling: Boolean = false,
    @SerialName("cloud_vms_limit") val cloudVmsLimit: Int = 0,
    @SerialName("cloud_vms_active") val cloudVmsActive: Int = 0,
) {
    val planDisplayLabel: String
        get() = when (plan.trim().lowercase()) {
            "pro", "pro_cloud" -> "Pro Cloud"
            "team", "team_power" -> "Team Power"
            "enterprise", "enterprise_swiss" -> "Enterprise"
            "unlimited" -> "Unlimited"
            else -> if (isTrial) "Cloud Trial" else "Free Local"
        }

    val trialBadgeCopy: String
        get() = "Trial · ${trialDaysRemaining.coerceAtLeast(0)}d left · No card required"
}

@Serializable
data class BillingPortalRequest(
    @SerialName("return_url") val returnUrl: String = "eigna://billing/return",
)

@Serializable
data class BillingPortalResponse(
    val url: String = "",
    @SerialName("portal_url") val portalUrl: String? = null,
) {
    val resolvedUrl: String
        get() = url.ifBlank { portalUrl.orEmpty() }
}

// ============================================================================
// Models, Bots, Groups, Chat & Sync
// ============================================================================

@Serializable
data class EignaModelItem(
    val id: String,
    val name: String,
    val kind: String = "eigna",
    val status: String = "ready",
    val version: String = "v1",
    val tier: String = "base",
    val business: String? = null,
    val readiness: String? = null,
    val protocolUri: String? = null,
    val supportsVision: Boolean = true,
    val supportsVoice: Boolean = false,
)

@Serializable
data class BotProfile(
    val id: String,
    val name: String,
    val role: String,
    val status: String = "idle",
    val modelId: String = "eigna-base",
    val systemPrompt: String = "",
    val isOrchestrator: Boolean = false,
    val isGroup: Boolean = false,
    val memberBotIds: List<String> = emptyList(),
    val pinned: Boolean = false,
    val cloudEnabled: Boolean = true,
    val cloudPowerState: String = "sleeping",
    val voiceId: String = "eigna-aria",
    val duplexEnabled: Boolean = false,
    val skills: List<String> = emptyList(),
    val unreadCount: Int = 0,
    val lastPreview: String = "",
    val updatedAtLabel: String = "Now",
    @SerialName("parent_bot_id") val parentBotId: String? = null,
) {
    val isSubBot: Boolean
        get() = !parentBotId.isNullOrBlank()
}

data class SanitizedTurnOutput(
    val content: String,
    val reasoningContent: String?,
)

/**
 * Extracts `<think>...</think>` and `<thinking>...</thinking>` blocks (including unclosed trailing
 * blocks) into collapsible reasoning and strips raw `[SPAWN_BOT: ...]`, `[ASK_BOT: ...]`,
 * `[CREATE_GROUP: ...]`, and `[CLOUD_EXEC: ...]` control directives from visible chat text.
 */
object AssistantTurnSanitizer {
    private val DIRECTIVE_TAGS = listOf("SPAWN_BOT", "ASK_BOT", "CREATE_GROUP", "CLOUD_EXEC")

    fun sanitize(rawContent: String, existingReasoning: String? = null): SanitizedTurnOutput {
        val (withoutThink, extractedThoughts) = extractThinkBlocks(rawContent)
        val withoutDirectives = stripBracketDirectives(withoutThink)
        val visible = normalizeWhitespace(withoutDirectives)

        val parts = mutableListOf<String>()
        existingReasoning?.trim()?.takeIf { it.isNotEmpty() }?.let { parts.add(it) }
        for (thought in extractedThoughts) {
            val clean = thought.trim()
            if (clean.isEmpty()) continue
            if (parts.none { it == clean || it.contains(clean) }) {
                parts.add(clean)
            }
        }
        val merged = parts.takeIf { it.isNotEmpty() }?.joinToString("\n\n")
        return SanitizedTurnOutput(content = visible, reasoningContent = merged)
    }

    private fun extractThinkBlocks(raw: String): Pair<String, List<String>> {
        val visible = StringBuilder(raw.length)
        val thoughts = mutableListOf<String>()
        var cursor = 0

        while (cursor < raw.length) {
            val idxThink = raw.indexOf("<think>", cursor, ignoreCase = true)
            val idxThinking = raw.indexOf("<thinking>", cursor, ignoreCase = true)
            val chosen: Triple<Int, Int, String>? = when {
                idxThink >= 0 && idxThinking >= 0 -> {
                    if (idxThink <= idxThinking) {
                        Triple(idxThink, "<think>".length, "</think>")
                    } else {
                        Triple(idxThinking, "<thinking>".length, "</thinking>")
                    }
                }
                idxThink >= 0 -> Triple(idxThink, "<think>".length, "</think>")
                idxThinking >= 0 -> Triple(idxThinking, "<thinking>".length, "</thinking>")
                else -> null
            }
            if (chosen == null) {
                visible.append(raw.substring(cursor))
                break
            }
            val (openIdx, openLen, closeTag) = chosen
            visible.append(raw.substring(cursor, openIdx))
            val bodyStart = openIdx + openLen
            val closeIdx = raw.indexOf(closeTag, bodyStart, ignoreCase = true)
            if (closeIdx >= 0) {
                val inner = raw.substring(bodyStart, closeIdx).trim()
                if (inner.isNotEmpty()) thoughts.add(inner)
                cursor = closeIdx + closeTag.length
            } else {
                val inner = raw.substring(bodyStart).trim()
                if (inner.isNotEmpty()) thoughts.add(inner)
                cursor = raw.length
            }
        }

        var cleaned = visible.toString()
        for (stray in listOf("</think>", "</thinking>")) {
            while (true) {
                val pos = cleaned.indexOf(stray, ignoreCase = true)
                if (pos < 0) break
                cleaned = cleaned.removeRange(pos, pos + stray.length)
            }
        }
        return Pair(cleaned, thoughts)
    }

    private fun stripBracketDirectives(text: String): String {
        val out = StringBuilder(text.length)
        var cursor = 0
        while (cursor < text.length) {
            var bestIdx = -1
            var bestLen = 0
            for (tag in DIRECTIVE_TAGS) {
                val prefix = "[$tag:"
                val idx = text.indexOf(prefix, cursor)
                if (idx >= 0 && (bestIdx < 0 || idx < bestIdx)) {
                    bestIdx = idx
                    bestLen = prefix.length
                }
            }
            if (bestIdx < 0) {
                out.append(text.substring(cursor))
                break
            }
            out.append(text.substring(cursor, bestIdx))

            var i = bestIdx + bestLen
            var depth = 1
            var inString = false
            var escaped = false
            var endIdx = -1

            while (i < text.length) {
                val ch = text[i]
                if (inString) {
                    if (escaped) {
                        escaped = false
                    } else if (ch == '\\') {
                        escaped = true
                    } else if (ch == '"') {
                        inString = false
                    }
                } else {
                    when (ch) {
                        '"' -> inString = true
                        '[' -> depth += 1
                        ']' -> {
                            depth -= 1
                            if (depth == 0) {
                                endIdx = i
                                break
                            }
                        }
                    }
                }
                i += 1
            }

            cursor = if (endIdx >= 0) endIdx + 1 else text.length
        }
        return out.toString()
    }

    private fun normalizeWhitespace(text: String): String {
        val lines = mutableListOf<String>()
        var blankCount = 0
        for (rawLine in text.split('\n')) {
            val trimmedEnd = rawLine.trimEnd()
            if (trimmedEnd.isBlank()) {
                blankCount += 1
                if (blankCount <= 1 && lines.isNotEmpty()) {
                    lines.add("")
                }
            } else {
                blankCount = 0
                lines.add(trimmedEnd)
            }
        }
        while (lines.lastOrNull()?.isEmpty() == true) {
            lines.removeAt(lines.lastIndex)
        }
        return lines.joinToString("\n").trim()
    }
}

/**
 * Enforces the Eigna VM Ownership Canon on Android:
 * - Groups NEVER own a VM (`0` VMs per Group).
 * - Only top-level Bots (`parentBotId == null && !isGroup`) own `1` VM.
 * - Sub-Bots (`parentBotId != null`) always inherit and share their root parent Bot's exact VM.
 */
object BotTopology {
    fun topLevelBots(bots: List<BotProfile>): List<BotProfile> =
        bots.filter { !it.isSubBot }

    fun subBotsFor(bots: List<BotProfile>, parentBotId: String): List<BotProfile> {
        val rootId = vmOwnerBotId(bots, parentBotId)
        return bots.filter { !it.isGroup && it.parentBotId == rootId }
    }

    fun vmOwnerBotId(bots: List<BotProfile>, botId: String): String {
        var current = botId.trim()
        if (current.isEmpty()) return "cw-general"
        val visited = HashSet<String>()
        repeat(8) {
            if (!visited.add(current)) return current
            val bot = bots.firstOrNull { it.id == current } ?: return current
            val parent = bot.parentBotId?.trim().orEmpty()
            if (parent.isEmpty() || parent == bot.id) return current
            if (bots.none { it.id == parent }) return current
            current = parent
        }
        return current
    }

    fun normalizeVmTopology(bots: List<BotProfile>): List<BotProfile> {
        val cleanedParents = bots.map { bot ->
            when {
                bot.isGroup -> bot.copy(parentBotId = null, cloudEnabled = false, cloudPowerState = "none")
                bot.isOrchestrator || bot.id == "cw-general" -> bot.copy(parentBotId = null)
                else -> {
                    val trimmed = bot.parentBotId?.trim().takeIf { !it.isNullOrEmpty() && it != bot.id }
                    bot.copy(parentBotId = trimmed)
                }
            }
        }
        val parentVmStates = cleanedParents
            .filter { !it.isSubBot && !it.isGroup }
            .associateBy { it.id }

        return cleanedParents.map { bot ->
            if (!bot.isSubBot) {
                bot
            } else {
                val rootId = vmOwnerBotId(cleanedParents, bot.id)
                val parent = parentVmStates[rootId]
                bot.copy(
                    parentBotId = rootId,
                    pinned = false,
                    isOrchestrator = false,
                    cloudEnabled = parent?.cloudEnabled ?: bot.cloudEnabled,
                    cloudPowerState = parent?.cloudPowerState ?: bot.cloudPowerState,
                )
            }
        }
    }
}

@Serializable
data class ChatMessageItem(
    val id: String,
    val botId: String,
    val role: String, // "user" | "assistant" | "system"
    val content: String,
    val reasoningContent: String? = null,
    val attachedImageDataUris: List<String> = emptyList(),
    val timestampLabel: String = "",
    val isStreaming: Boolean = false,
    val voiceAudioB64: String? = null,
)

@Serializable
data class GetBotSyncResponse(
    val `object`: String? = null,
    val exists: Boolean = false,
    val revision: Long = 0,
    @SerialName("schema_version") val schemaVersion: String? = null,
    @SerialName("ciphertext_b64") val ciphertextB64: String? = null,
    @SerialName("ciphertext_sha256") val ciphertextSha256: String? = null,
    @SerialName("updated_by_device_id") val updatedByDeviceId: String? = null,
    @SerialName("updated_at") val updatedAt: String? = null,
)

@Serializable
data class PutBotSyncRequest(
    @SerialName("expected_revision") val expectedRevision: Long,
    @SerialName("schema_version") val schemaVersion: String = "eigna_bots_sync_v1",
    @SerialName("ciphertext_b64") val ciphertextB64: String,
    @SerialName("device_id") val deviceId: String? = null,
)

@Serializable
data class PutBotSyncResponse(
    val revision: Long = 0,
    @SerialName("schema_version") val schemaVersion: String? = null,
    @SerialName("ciphertext_sha256") val ciphertextSha256: String? = null,
    @SerialName("updated_by_device_id") val updatedByDeviceId: String? = null,
    @SerialName("updated_at") val updatedAt: String? = null,
)

// ============================================================================
// 24/7 Cloud Routines (B19: /v1/bots/routines)
// ============================================================================

@Serializable
data class CloudRoutine(
    val id: String,
    @SerialName("bot_id") val botId: String = "cw-general",
    @SerialName("group_id") val groupId: String? = null,
    val title: String,
    val instruction: String,
    val cron: String = "0 9 * * 1-5",
    val timezone: String = "UTC",
    val enabled: Boolean = true,
    @SerialName("run_in_cloud") val runInCloud: Boolean = true,
    @SerialName("next_run_at") val nextRunAt: String? = null,
    @SerialName("last_run_at") val lastRunAt: String? = null,
    @SerialName("last_status") val lastStatus: String? = null,
    @SerialName("last_summary") val lastSummary: String? = null,
)

@Serializable
data class CloudRoutinesListResponse(
    val data: List<CloudRoutine> = emptyList(),
    val routines: List<CloudRoutine> = emptyList(),
) {
    val items: List<CloudRoutine>
        get() = if (data.isNotEmpty()) data else routines
}

@Serializable
data class UpsertRoutineRequest(
    @SerialName("bot_id") val botId: String,
    @SerialName("group_id") val groupId: String? = null,
    val title: String,
    val instruction: String,
    val cron: String,
    val timezone: String = "UTC",
    val enabled: Boolean = true,
    @SerialName("run_in_cloud") val runInCloud: Boolean = true,
)

@Serializable
data class RoutineRunRecord(
    val id: String,
    @SerialName("routine_id") val routineId: String,
    @SerialName("bot_id") val botId: String = "",
    val status: String = "succeeded",
    val summary: String = "",
    @SerialName("started_at") val startedAt: String = "",
    @SerialName("finished_at") val finishedAt: String? = null,
    @SerialName("duration_ms") val durationMs: Long = 0,
)

@Serializable
data class RoutineRunsResponse(
    val data: List<RoutineRunRecord> = emptyList(),
    val runs: List<RoutineRunRecord> = emptyList(),
) {
    val items: List<RoutineRunRecord>
        get() = if (data.isNotEmpty()) data else runs
}

// ============================================================================
// Cloud Bot VMs (/v1/cloud-vms)
// ============================================================================

@Serializable
data class CloudVmView(
    @SerialName("vm_id") val vmId: String = "",
    @SerialName("bot_id") val botId: String = "",
    val region: String = "eu",
    val runtime: String = "isolated_microvm",
    @SerialName("power_state") val powerState: String = "sleeping",
    @SerialName("idle_auto_pause_secs") val idleAutoPauseSecs: Int = 900,
    @SerialName("last_activity_at") val lastActivityAt: String = "",
    @SerialName("created_at") val createdAt: String = "",
    @SerialName("updated_at") val updatedAt: String = "",
)

@Serializable
data class CloudVmsListResponse(
    val data: List<CloudVmView> = emptyList(),
)

@Serializable
data class CloudVmScreenSnapshot(
    @SerialName("image_b64") val imageB64: String = "",
    val width: Int = CloudVmPointerMath.DEFAULT_SCREEN_WIDTH,
    val height: Int = CloudVmPointerMath.DEFAULT_SCREEN_HEIGHT,
    val url: String = "",
    val title: String = "",
    @SerialName("has_browser") val hasBrowser: Boolean = false,
    @SerialName("has_terminal") val hasTerminal: Boolean = false,
    val cwd: String = "/workspace",
    val vm: CloudVmView = CloudVmView(),
)

@Serializable
data class CloudVmInputRequest(
    val action: String,
    val url: String? = null,
    val x: Int? = null,
    val y: Int? = null,
    val button: Int? = null,
    val text: String? = null,
    val key: String? = null,
    @SerialName("delta_y") val deltaY: Int? = null,
)

@Serializable
data class CloudVmTerminalRequest(
    val command: String,
    @SerialName("timeout_secs") val timeoutSecs: Int = 20,
)

@Serializable
data class CloudVmTerminalResult(
    val stdout: String = "",
    val stderr: String = "",
    @SerialName("exit_code") val exitCode: Int = 0,
    val cwd: String = "/workspace",
    @SerialName("duration_ms") val durationMs: Long = 0,
    val vm: CloudVmView = CloudVmView(),
)

@Serializable
data class CloudVmFileEntry(
    val name: String,
    @SerialName("is_dir") val isDir: Boolean = false,
    val size: Long = 0,
)

@Serializable
data class CloudVmFilesResult(
    val path: String = "/workspace",
    val entries: List<CloudVmFileEntry> = emptyList(),
    val vm: CloudVmView = CloudVmView(),
)

@Serializable
data class CloudVmVaultPutRequest(
    val secrets: Map<String, String>,
)

@Serializable
data class CloudVmVaultPutResult(
    val synced: Boolean = true,
    val count: Int = 0,
)

// ============================================================================
// Native QR Channel Pairing (/v1/cloud-vms/{bot_id}/channels/*)
// ============================================================================

@Serializable
data class ChannelPairingRequest(
    val code: String,
    @SerialName("sender_id") val senderId: String,
    @SerialName("sender_label") val senderLabel: String = "",
    @SerialName("requested_at") val requestedAt: String = "",
)

@Serializable
data class ChannelState(
    val channel: String,
    val status: String = "disconnected",
    val qr: String? = null,
    @SerialName("qr_version") val qrVersion: Int = 0,
    @SerialName("linked_identity") val linkedIdentity: String? = null,
    @SerialName("dm_policy") val dmPolicy: String = "pairing",
    @SerialName("allow_from") val allowFrom: List<String> = emptyList(),
    @SerialName("pairing_requests") val pairingRequests: List<ChannelPairingRequest> = emptyList(),
    @SerialName("last_error") val lastError: String? = null,
    @SerialName("updated_at") val updatedAt: String = "",
)

@Serializable
data class CloudVmChannelsResponse(
    @SerialName("bot_id") val botId: String = "",
    val channels: List<ChannelState> = emptyList(),
)

@Serializable
data class StartChannelPairRequest(
    @SerialName("force_refresh") val forceRefresh: Boolean = true,
    @SerialName("device_name") val deviceName: String = "Eigna Bots Android",
)

@Serializable
data class ChannelActionRequest(
    val action: String,
    val code: String? = null,
    @SerialName("dm_policy") val dmPolicy: String? = null,
    @SerialName("allow_from") val allowFrom: List<String>? = null,
)

// ============================================================================
// Plugins, 1-Click OAuth (B17/B19), 1Password & Streamable HTTP MCP
// ============================================================================

@Serializable
data class PluginOAuthProviderInfo(
    val slug: String,
    val name: String,
    val configured: Boolean = false,
    @SerialName("callback_url") val callbackUrl: String = "",
    val scopes: List<String> = emptyList(),
)

@Serializable
data class PluginOAuthProvidersResponse(
    val providers: List<PluginOAuthProviderInfo> = emptyList(),
)

@Serializable
data class PluginOAuthStartRequest(
    @SerialName("redirect_uri") val redirectUri: String = "eigna-bots://plugin-oauth/callback",
)

@Serializable
data class PluginOAuthStartResponse(
    @SerialName("authorize_url") val authorizeUrl: String = "",
    val state: String = "",
    @SerialName("expires_in_secs") val expiresInSecs: Long = 600,
)

@Serializable
data class PluginOAuthExchangeRequest(
    @SerialName("handoff_code") val handoffCode: String,
)

@Serializable
data class PluginOAuthExchangeResponse(
    val provider: String = "",
    @SerialName("access_token") val accessToken: String = "",
    @SerialName("refresh_token") val refreshToken: String? = null,
    @SerialName("expires_in_secs") val expiresInSecs: Long? = null,
    val scope: String? = null,
    @SerialName("account_label") val accountLabel: String = "",
)

enum class PluginSection {
    OAUTH_WORKSPACE,
    MESSAGING,
    SOCIAL_CREATIVE,
    FINANCE_TRADING,
    SECRETS,
}

@Serializable
data class PluginEntry(
    val slug: String,
    val name: String,
    val description: String,
    val section: String, // PluginSection name
    val supportsOneClickOAuth: Boolean = true,
    val connected: Boolean = false,
    val enabled: Boolean = true,
    val accountLabel: String? = null,
    val accounts: List<String> = emptyList(),
    val needsYouBadge: Boolean = false,
    val needsYouHint: String? = null,
    val pairingChannel: String? = null,
    val badge: String? = null,
)

@Serializable
data class McpToolDescriptor(
    val name: String,
    val description: String = "",
)

@Serializable
data class CustomMcpServer(
    val slug: String,
    val name: String,
    val endpointUrl: String,
    val description: String = "",
    val protocolVersion: String = "2025-03-26",
    val enabled: Boolean = true,
    val connected: Boolean = false,
    val tools: List<McpToolDescriptor> = emptyList(),
    val lastStatus: String = "Not tested",
)

data class McpPreset(
    val slug: String,
    val name: String,
    val description: String,
    val defaultUrl: String,
    val badge: String,
)

// ============================================================================
// Voice (Duplex Voice kata-voice-duplex-v1 & Voice Cloning)
// ============================================================================

@Serializable
data class BotVoiceProfile(
    val id: String,
    val name: String,
    val origin: String = "builtin", // "builtin" | "cloned"
    val language: String = "Multilingual",
    val description: String = "Studio voice",
)

@Serializable
data class BotVoicesResponse(
    val voices: List<BotVoiceProfile> = emptyList(),
)

@Serializable
data class CloneVoiceRequest(
    val name: String,
    @SerialName("audio_b64") val audioB64: String,
    @SerialName("ref_text") val refText: String? = null,
    val language: String? = null,
)

@Serializable
data class BotSpeechRequest(
    val text: String,
    @SerialName("voice_id") val voiceId: String = "eigna-aria",
    val language: String? = null,
    val speed: Double? = null,
)

@Serializable
data class BotSpeechResponse(
    @SerialName("audio_b64") val audioB64: String = "",
    @SerialName("mime_type") val mimeType: String = "audio/wav",
    @SerialName("voice_id") val voiceId: String = "eigna-aria",
)

@Serializable
data class DuplexVoiceTurnMessage(
    val role: String,
    val content: String,
)

@Serializable
data class DuplexVoiceRequest(
    @SerialName("bot_name") val botName: String,
    @SerialName("voice_id") val voiceId: String = "eigna-aria",
    val instructions: String? = null,
    val language: String? = null,
    val messages: List<DuplexVoiceTurnMessage>,
)

@Serializable
data class DuplexVoiceResponse(
    val text: String = "",
    @SerialName("audio_b64") val audioB64: String = "",
    @SerialName("mime_type") val mimeType: String = "audio/wav",
    @SerialName("voice_id") val voiceId: String = "eigna-aria",
    val model: String = "kata-voice-duplex-v1",
)

// ============================================================================
// Org Brand Theme & Approvals & Vault
// ============================================================================

@Serializable
data class BrandThemePalette(
    val primary: String = "#101114",
    val accent: String = "#FAFAFA",
    val bg: String = "#0B0C0E",
)

@Serializable
data class OrgThemeState(
    @SerialName("org_id") val orgId: String = "",
    val theme: BrandThemePalette? = null,
)

@Serializable
data class PutOrgThemeRequest(
    val theme: BrandThemePalette?,
    val expected: BrandThemePalette? = null,
)

@Serializable
data class ApprovalRequestItem(
    val id: String,
    val botId: String,
    val botName: String,
    val pluginSlug: String,
    val title: String,
    val summary: String,
    val payloadPreview: String,
    val requestedAt: String,
    val riskLevel: String = "review", // "review" | "high"
    val status: String = "pending", // "pending" | "approved" | "denied"
)

@Serializable
data class VaultSecretItem(
    val key: String,
    val value: String,
    val updatedAt: String = "Synced",
)
