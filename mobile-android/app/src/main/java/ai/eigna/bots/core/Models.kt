package ai.eigna.bots.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull
import java.util.Locale
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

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
    @SerialName("return_id") val returnId: String = "mobile",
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
    @SerialName("org_logo_url") val orgLogoUrl: String? = null,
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
    val orgLogoUrl: String? = null,
    val companyId: String? = null,
    val approved: Boolean = true,
    val memberships: List<EignaMembership> = emptyList(),
) {
    val displayName: String
        get() = name?.takeIf { it.isNotBlank() } ?: email

    val activeOrgLogoUrl: String?
        get() = memberships.firstOrNull { it.orgId == orgId }?.orgLogoUrl?.trim()?.takeIf { it.isNotEmpty() }
            ?: orgLogoUrl?.trim()?.takeIf { it.isNotEmpty() }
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
data class ModelHardwareTelemetry(
    @SerialName("gpu_name") val gpuName: String = "",
    @SerialName("machine_id") val machineId: String = "",
    @SerialName("vram_used_gb") val vramUsedGb: Double? = null,
    @SerialName("vram_total_gb") val vramTotalGb: Double = 0.0,
    val precision: String = "",
    @SerialName("bits_per_weight") val bitsPerWeight: Double = 0.0,
    val quantization: String = "",
    @SerialName("base_models") val baseModels: List<String> = emptyList(),
) {
    val precisionBadge: String
        get() {
            val quantLower = quantization.trim().lowercase(Locale.US)
            val precTrim = precision.trim()
            val isSubQuant = quantLower == "sub-quant" ||
                quantLower == "sub_quant" ||
                quantLower == "subquant" ||
                precTrim.equals("sub-quant", ignoreCase = true) ||
                bitsPerWeight < 1.5
            if (isSubQuant) {
                if (bitsPerWeight.isFinite() && bitsPerWeight > 0.0 && bitsPerWeight < 1.5) {
                    val raw = String.format(Locale.US, "%.2f", bitsPerWeight)
                    val trimmed = raw.trimEnd('0').trimEnd('.')
                    return "Sub-Quant · $trimmed-bit"
                }
                return "Sub-Quant · <1-bit"
            }
            val label = precTrim.ifEmpty { quantLower.uppercase(Locale.US) }
            val rounded = kotlin.math.round(bitsPerWeight)
            return if (bitsPerWeight.isFinite() && abs(bitsPerWeight - rounded) < 0.05 && rounded >= 1.0) {
                "$label · ${rounded.toInt()}-bit"
            } else {
                String.format(Locale.US, "%s · %.1f-bit", label, bitsPerWeight)
            }
        }

    val vramUsageRatio: Float?
        get() {
            val used = vramUsedGb ?: return null
            if (!used.isFinite() || !vramTotalGb.isFinite() || vramTotalGb <= 0.0) return null
            return (used / vramTotalGb).coerceIn(0.0, 1.0).toFloat()
        }

    val vramReadout: String
        get() {
            val used = vramUsedGb
            val ratio = vramUsageRatio
            return if (used != null && ratio != null) {
                val pct = kotlin.math.round(ratio * 100f).toInt()
                String.format(Locale.US, "%.1f / %.0f GB (%d%%)", used, vramTotalGb, pct)
            } else {
                String.format(Locale.US, "%.0f GB capacity", vramTotalGb)
            }
        }
}

enum class BaseModelFamily(val accentArgb: Long) {
    QWEN(0xFF6366F1),
    GEMMA(0xFF10B981),
    TIMESFM(0xFF3B82F6),
    DEEPSEEK(0xFF2563EB),
    KIMI(0xFF8B5CF6),
    ERGO(0xFFD97706),
    GLM(0xFF0EA5E9),
    MUSE(0xFF0284C7),
    MISTRAL(0xFFEA580C),
    NVIDIA(0xFF16A34A),
    MICROSOFT(0xFF0EA5E9),
    GENERIC(0xFF64748B),
    ;

    companion object {
        fun fromBaseModelName(raw: String): BaseModelFamily {
            val lower = raw.trim().lowercase(Locale.US)
            val tokens = lower.split(Regex("[^a-z0-9]+")).filter { it.isNotEmpty() }.toSet()
            return when {
                lower.contains("qwen") -> QWEN
                lower.contains("timesfm") || lower.contains("times-fm") || lower.contains("google") -> TIMESFM
                lower.contains("gemma") -> GEMMA
                lower.contains("deepseek") -> DEEPSEEK
                lower.contains("kimi") || lower.contains("moonshot") -> KIMI
                tokens.contains("ergo") || lower.contains("chronos") || lower.contains("amazon") -> ERGO
                tokens.contains("glm") || lower.contains("glm-") || lower.contains("glm4") -> GLM
                tokens.contains("muse") || lower.contains("llama") || tokens.contains("meta") -> MUSE
                lower.contains("mistral") || lower.contains("mixtral") -> MISTRAL
                lower.contains("nemotron") || lower.contains("nvidia") -> NVIDIA
                tokens.contains("phi") || lower.contains("phi-") || lower.contains("microsoft") -> MICROSOFT
                else -> GENERIC
            }
        }
    }
}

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
    val hardware: ModelHardwareTelemetry? = null,
    @SerialName("base_models") val baseModels: List<String> = emptyList(),
) {
    /**
     * Returns `true` when this model uses Eigna's NCM architecture (detected case-insensitively
     * from `id`, `name`, `version`, `kind`, or hardware precision/quantization metadata).
     */
    val isNcmModel: Boolean
        get() {
            fun hasNcmToken(raw: String?): Boolean =
                raw?.lowercase(Locale.US)
                    ?.split(Regex("[^a-z0-9]+"))
                    ?.any { it == "ncm" } == true

            return hasNcmToken(id) ||
                hasNcmToken(name) ||
                hasNcmToken(version) ||
                hasNcmToken(kind) ||
                hasNcmToken(hardware?.precision) ||
                hasNcmToken(hardware?.quantization)
        }

    /**
     * Returns explicit `baseModels` (or `hardware.baseModels`) when present, otherwise infers
     * known base model names cleanly from `id`, `name`, and `version`.
     */
    val resolvedBaseModels: List<String>
        get() {
            val out = mutableListOf<String>()
            fun appendUnique(raw: String) {
                val trimmed = raw.trim()
                if (trimmed.isNotEmpty() && out.none { it.equals(trimmed, ignoreCase = true) }) {
                    out.add(trimmed)
                }
            }
            baseModels.forEach(::appendUnique)
            if (out.isEmpty()) {
                hardware?.baseModels?.forEach(::appendUnique)
            }
            if (out.isNotEmpty()) return out

            val haystack = listOf(id, name, version)
                .map { it.trim().lowercase(Locale.US) }
                .filter { it.isNotEmpty() }
                .joinToString(" ")
            val tokens = haystack.split(Regex("[^a-z0-9]+")).filter { it.isNotEmpty() }.toSet()

            when {
                haystack.contains("gemma4") || haystack.contains("gemma-4") || haystack.contains("gemma_4") -> appendUnique("Gemma-4")
                haystack.contains("gemma") -> appendUnique("Gemma")
            }
            when {
                haystack.contains("timesfm25") || haystack.contains("timesfm-2.5") || haystack.contains("timesfm_2_5") -> appendUnique("TimesFM-2.5")
                haystack.contains("timesfm") -> appendUnique("TimesFM")
            }
            when {
                haystack.contains("qwen4") || haystack.contains("qwen-4") || haystack.contains("qwen_4") -> appendUnique("Qwen4-35B-A3B")
                haystack.contains("qwen") -> appendUnique("Qwen")
            }
            if (haystack.contains("deepseek")) appendUnique("DeepSeek")
            if (tokens.contains("kimi")) appendUnique("Kimi")
            if (tokens.contains("ergo")) appendUnique("Ergo")
            if (tokens.contains("glm") || haystack.contains("glm-") || haystack.contains("glm4")) appendUnique("GLM")
            if (tokens.contains("muse")) appendUnique("Muse")
            if (haystack.contains("chronos")) appendUnique("Chronos-2")
            if (haystack.contains("mistral")) appendUnique("Mistral")
            if (haystack.contains("llama")) appendUnique("Llama")
            if (haystack.contains("nemotron")) appendUnique("Nemotron")
            if (tokens.contains("phi")) appendUnique("Phi")
            return out
        }
}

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
    @SerialName("auto_approve_permissions") val autoApprovePermissions: Boolean = true,
    val skills: List<String> = emptyList(),
    val unreadCount: Int = 0,
    val lastPreview: String = "",
    val updatedAtLabel: String = "Now",
    @SerialName("parent_bot_id") val parentBotId: String? = null,
    val remoteComputerId: String? = null,
    val remoteComputerName: String? = null,
    val remoteBotId: String? = null,
) {
    val isSubBot: Boolean
        get() = !parentBotId.isNullOrBlank()

    val isRemoteComputerBot: Boolean
        get() = !remoteComputerId.isNullOrBlank()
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

// ============================================================================
// Inline Candle Bars & Interactive Change-Request Canvas (v0.21.0)
// ============================================================================

data class CandleBar(
    val label: String,
    val open: Double,
    val high: Double,
    val low: Double,
    val close: Double,
    val volume: Double? = null,
) {
    val isBullish: Boolean get() = close >= open
}

data class CandleChartSpec(
    val symbol: String,
    val timeframe: String = "15m",
    val candles: List<CandleBar>,
    val bid: Double? = null,
    val ask: Double? = null,
    val midRef: Double? = null,
    val spreadPct: Double? = null,
    val skewBps: Double? = null,
    val forecastP10: Double? = null,
    val forecastP50: Double? = null,
    val forecastP90: Double? = null,
    val spreadGuardMinPct: Double? = DEFAULT_SPREAD_GUARD_MIN_PCT,
    val spreadGuardMaxPct: Double? = DEFAULT_SPREAD_GUARD_MAX_PCT,
    val title: String? = null,
) {
    companion object {
        const val DEFAULT_SPREAD_GUARD_MIN_PCT: Double = 1.0
        const val DEFAULT_SPREAD_GUARD_MAX_PCT: Double = 5.0
    }

    val displayTitle: String
        get() = title?.trim()?.takeIf { it.isNotEmpty() } ?: "$symbol · $timeframe"

    val firstOpen: Double get() = candles.firstOrNull()?.open ?: 0.0
    val lastClose: Double get() = candles.lastOrNull()?.close ?: 0.0

    val changePct: Double?
        get() {
            val open = firstOpen
            if (abs(open) <= 1e-12) return null
            val pct = ((lastClose - open) / open) * 100.0
            return if (pct.isFinite()) pct else null
        }

    val effectiveMid: Double
        get() {
            if (midRef != null && midRef.isFinite() && midRef > 0.0) return midRef
            if (bid != null && ask != null && bid.isFinite() && ask.isFinite() && bid > 0.0 && ask > 0.0) {
                return (bid + ask) * 0.5
            }
            return lastClose
        }

    val effectiveSpreadPct: Double?
        get() {
            if (spreadPct != null && spreadPct.isFinite() && spreadPct >= 0.0) return spreadPct
            if (bid != null && ask != null && bid.isFinite() && ask.isFinite() && bid > 0.0 && ask >= bid) {
                val mid = effectiveMid
                if (mid > 1e-12) return ((ask - bid) / mid) * 100.0
            }
            return null
        }

    val guardMinPct: Double
        get() = spreadGuardMinPct?.takeIf { it.isFinite() && it >= 0.0 } ?: DEFAULT_SPREAD_GUARD_MIN_PCT

    val guardMaxPct: Double
        get() {
            val lo = guardMinPct
            return spreadGuardMaxPct?.takeIf { it.isFinite() && it >= lo }
                ?: max(DEFAULT_SPREAD_GUARD_MAX_PCT, lo)
        }

    val isWithinSpreadGuard: Boolean?
        get() = effectiveSpreadPct?.let { sp -> sp >= guardMinPct && sp <= guardMaxPct }

    val hasForecast: Boolean
        get() = forecastP10 != null || forecastP50 != null || forecastP90 != null

    val hasBidAsk: Boolean
        get() = bid != null || ask != null

    fun priceBounds(showBidAsk: Boolean, showForecast: Boolean): Pair<Double, Double> {
        var lo = Double.POSITIVE_INFINITY
        var hi = Double.NEGATIVE_INFINITY
        for (bar in candles) {
            lo = min(lo, bar.low)
            hi = max(hi, bar.high)
        }
        if (showBidAsk) {
            listOfNotNull(bid, ask, midRef).forEach { v ->
                lo = min(lo, v)
                hi = max(hi, v)
            }
        }
        if (showForecast) {
            listOfNotNull(forecastP10, forecastP50, forecastP90).forEach { v ->
                lo = min(lo, v)
                hi = max(hi, v)
            }
        }
        if (!lo.isFinite() || !hi.isFinite()) return 0.0 to 1.0
        val span = abs(hi - lo)
        val pad = if (span < 1e-9) max(abs(hi) * 0.02, 0.5) else span * 0.08
        return (lo - pad) to (hi + pad)
    }
}

sealed class CanvasArtifact {
    data class Candles(val spec: CandleChartSpec) : CanvasArtifact()
    data class Document(
        val docTitle: String,
        val language: String?,
        val body: String,
    ) : CanvasArtifact()

    val title: String
        get() = when (this) {
            is Candles -> spec.displayTitle
            is Document -> docTitle
        }

    val isCandles: Boolean get() = this is Candles
}

data class ExtractedChatArtifacts(
    val displayText: String,
    val candles: List<CandleChartSpec>,
    val documents: List<CanvasArtifact.Document>,
) {
    val primaryArtifact: CanvasArtifact?
        get() = candles.lastOrNull()?.let { CanvasArtifact.Candles(it) } ?: documents.firstOrNull()
}

object CanvasArtifactParser {
    private val lenientJson = Json { ignoreUnknownKeys = true }

    fun formatPrice(value: Double): String {
        if (!value.isFinite()) return "0.00"
        val a = abs(value)
        return when {
            a >= 1000.0 -> String.format(Locale.US, "%.1f", value)
            a >= 1.0 || a == 0.0 -> String.format(Locale.US, "%.2f", value)
            a >= 0.01 -> String.format(Locale.US, "%.4f", value)
            else -> String.format(Locale.US, "%.6f", value)
        }
    }

    private fun finiteDouble(elem: JsonElement?): Double? {
        val prim = elem as? JsonPrimitive ?: return null
        if (!prim.isString && (prim.content == "true" || prim.content == "false" || prim.content == "null")) {
            return null
        }
        val d = prim.doubleOrNull ?: prim.content.trim().toDoubleOrNull() ?: return null
        return if (d.isFinite()) d else null
    }

    private fun optDouble(obj: JsonObject, vararg keys: String): Double? {
        for (k in keys) {
            val v = finiteDouble(obj[k])
            if (v != null) return v
        }
        return null
    }

    private fun optString(obj: JsonObject, vararg keys: String): String? {
        for (k in keys) {
            val prim = obj[k] as? JsonPrimitive ?: continue
            if (!prim.isString && (prim.content == "true" || prim.content == "false" || prim.content == "null")) {
                continue
            }
            val s = prim.content.trim()
            if (s.isNotEmpty()) return s
        }
        return null
    }

    private fun parseCandle(elem: JsonElement, index: Int): CandleBar? {
        return when (elem) {
            is JsonObject -> {
                val o = optDouble(elem, "o", "open") ?: return null
                val rawH = optDouble(elem, "h", "high") ?: return null
                val rawL = optDouble(elem, "l", "low") ?: return null
                val c = optDouble(elem, "c", "close") ?: return null
                val h = max(rawH, max(o, c))
                val l = min(rawL, min(o, c))
                val vol = optDouble(elem, "v", "vol", "volume")?.takeIf { it >= 0.0 }
                val label = optString(elem, "t", "time", "timestamp", "label", "date") ?: "#${index + 1}"
                CandleBar(label = label, open = o, high = h, low = l, close = c, volume = vol)
            }
            is JsonArray -> {
                if (elem.size < 5) return null
                val labelPrim = elem[0] as? JsonPrimitive
                val label = labelPrim?.content?.trim()?.takeIf { it.isNotEmpty() } ?: "#${index + 1}"
                val o = finiteDouble(elem[1]) ?: return null
                val rawH = finiteDouble(elem[2]) ?: return null
                val rawL = finiteDouble(elem[3]) ?: return null
                val c = finiteDouble(elem[4]) ?: return null
                val h = max(rawH, max(o, c))
                val l = min(rawL, min(o, c))
                val vol = elem.getOrNull(5)?.let(::finiteDouble)?.takeIf { it >= 0.0 }
                CandleBar(label = label, open = o, high = h, low = l, close = c, volume = vol)
            }
            else -> null
        }
    }

    fun parseCandleChartJson(raw: String): CandleChartSpec? {
        val elem = runCatching { lenientJson.parseToJsonElement(raw.trim()) }.getOrNull() as? JsonObject
            ?: return null
        val arr = (elem["candles"] ?: elem["ohlcv"] ?: elem["bars"]) as? JsonArray ?: return null
        if (arr.size < 2) return null
        val bars = ArrayList<CandleBar>(arr.size)
        for ((idx, item) in arr.withIndex()) {
            val bar = parseCandle(item, idx) ?: return null
            bars += bar
        }
        if (bars.size < 2) return null

        val symbol = optString(elem, "symbol", "ticker", "pair", "market", "asset") ?: "MARKET"
        val timeframe = optString(elem, "timeframe", "tf", "interval") ?: "15m"
        val nestedForecast = elem["forecast"] as? JsonObject
        val p10 = optDouble(elem, "forecast_p10", "forecastP10", "p10")
            ?: nestedForecast?.let { optDouble(it, "p10", "low") }
        val p50 = optDouble(elem, "forecast_p50", "forecastP50", "p50")
            ?: nestedForecast?.let { optDouble(it, "p50", "mid", "median") }
        val p90 = optDouble(elem, "forecast_p90", "forecastP90", "p90")
            ?: nestedForecast?.let { optDouble(it, "p90", "high") }

        val guardMin = optDouble(elem, "spread_guard_min_pct", "spreadGuardMinPct")?.takeIf { it >= 0.0 }
            ?: CandleChartSpec.DEFAULT_SPREAD_GUARD_MIN_PCT
        val guardMax = optDouble(elem, "spread_guard_max_pct", "spreadGuardMaxPct")?.takeIf { it >= 0.0 }
            ?: CandleChartSpec.DEFAULT_SPREAD_GUARD_MAX_PCT

        return CandleChartSpec(
            symbol = symbol,
            timeframe = timeframe,
            candles = bars,
            bid = optDouble(elem, "bid"),
            ask = optDouble(elem, "ask"),
            midRef = optDouble(elem, "mid_ref", "midRef", "mid"),
            spreadPct = optDouble(elem, "spread_pct", "spreadPct", "spread"),
            skewBps = optDouble(elem, "skew_bps", "skewBps", "skew"),
            forecastP10 = p10,
            forecastP50 = p50,
            forecastP90 = p90,
            spreadGuardMinPct = guardMin,
            spreadGuardMaxPct = guardMax,
            title = optString(elem, "title", "name"),
        )
    }

    private fun parseFenceHeader(info: String): Pair<String, String?> {
        val trimmed = info.trim()
        if (trimmed.isEmpty()) return "" to null
        val colonIdx = trimmed.indexOf(':')
        if (colonIdx >= 0) {
            val lang = trimmed.substring(0, colonIdx).trim().lowercase(Locale.US)
            val title = trimmed.substring(colonIdx + 1).trim().trim('"').trim().takeIf { it.isNotEmpty() }
            return lang to title
        }
        val parts = trimmed.split(Regex("\\s+"), limit = 2)
        val lang = parts.firstOrNull()?.lowercase(Locale.US).orEmpty()
        val rest = parts.getOrNull(1)?.trim().orEmpty()
        val title = if (rest.startsWith("title=")) {
            rest.removePrefix("title=").trim().trim('"').trim().takeIf { it.isNotEmpty() }
        } else {
            rest.trim('"').trim().takeIf { it.isNotEmpty() }
        }
        return lang to title
    }

    private fun inferDocumentTitle(lang: String, customTitle: String?, body: String): String {
        customTitle?.trim()?.takeIf { it.isNotEmpty() }?.let { return it }
        if (lang == "json") {
            val obj = runCatching { lenientJson.parseToJsonElement(body.trim()) }.getOrNull() as? JsonObject
            if (obj != null) {
                optString(obj, "title", "name", "strategy", "symbol")?.let { return "$it (JSON)" }
                if (obj.containsKey("spread_pct") || obj.containsKey("bid") || obj.containsKey("skew_bps")) {
                    return "Quoting Policy (JSON)"
                }
            }
            return "JSON Config"
        }
        body.lines().take(3).forEach { line ->
            val t = line.trim()
            if (t.startsWith("# ")) {
                val h = t.removePrefix("# ").trim()
                if (h.isNotEmpty()) return h
            }
        }
        return when (lang) {
            "canvas", "md", "markdown" -> "Canvas Draft"
            "rs", "rust" -> "Rust Snippet"
            "kt", "kotlin" -> "Kotlin Snippet"
            "ts", "tsx", "typescript" -> "TypeScript Snippet"
            "py", "python" -> "Python Script"
            "sql" -> "SQL Query"
            "yaml", "yml" -> "YAML Config"
            "" -> "Canvas Block"
            else -> "${lang.uppercase(Locale.US)} Block"
        }
    }

    private fun extractRawCandleJsonObjects(text: String, candlesOut: MutableList<CandleChartSpec>): String {
        if (!text.contains('{') || (!text.contains("\"candles\"") && !text.contains("\"ohlcv\"") && !text.contains("\"bars\""))) {
            return text
        }
        val out = StringBuilder(text.length)
        var cursor = 0
        var i = 0
        while (i < text.length) {
            if (text[i] == '{') {
                var depth = 0
                var inStr = false
                var escaped = false
                var endIdx: Int? = null
                var j = i
                while (j < text.length) {
                    val ch = text[j]
                    if (inStr) {
                        if (escaped) {
                            escaped = false
                        } else if (ch == '\\') {
                            escaped = true
                        } else if (ch == '"') {
                            inStr = false
                        }
                    } else {
                        when (ch) {
                            '"' -> inStr = true
                            '{' -> depth += 1
                            '}' -> {
                                depth = max(0, depth - 1)
                                if (depth == 0) {
                                    endIdx = j + 1
                                    break
                                }
                            }
                        }
                    }
                    j += 1
                }
                if (endIdx != null) {
                    val candidate = text.substring(i, endIdx)
                    val spec = parseCandleChartJson(candidate)
                    if (spec != null) {
                        out.append(text, cursor, i)
                        candlesOut += spec
                        cursor = endIdx
                        i = endIdx
                        continue
                    }
                }
            }
            i += 1
        }
        out.append(text, cursor, text.length)
        return out.toString()
    }

    fun extract(content: String): ExtractedChatArtifacts {
        val candles = mutableListOf<CandleChartSpec>()
        val documents = mutableListOf<CanvasArtifact.Document>()
        val proseSegments = mutableListOf<String>()
        val currentProse = StringBuilder()

        var inFence = false
        var fenceLang = ""
        var fenceTitle: String? = null
        var fenceOpenLine = ""
        val fenceBody = StringBuilder()

        for (line in content.lines()) {
            val trimmed = line.trimStart()
            if (!inFence) {
                if (trimmed.startsWith("```")) {
                    if (currentProse.isNotEmpty()) {
                        proseSegments += extractRawCandleJsonObjects(currentProse.toString(), candles)
                        currentProse.clear()
                    }
                    val (lang, title) = parseFenceHeader(trimmed.removePrefix("```"))
                    fenceLang = lang
                    fenceTitle = title
                    fenceOpenLine = line
                    fenceBody.clear()
                    inFence = true
                    continue
                }
                if (currentProse.isNotEmpty()) currentProse.append('\n')
                currentProse.append(line)
            } else if (trimmed.startsWith("```")) {
                val bodyTrimmed = fenceBody.toString().trim()
                val isCandleFence = fenceLang in setOf("candles", "ohlcv", "candlestick", "json", "")
                val parsedCandle = if (isCandleFence) parseCandleChartJson(bodyTrimmed) else null
                if (parsedCandle != null) {
                    candles += parsedCandle
                } else {
                    val nonEmptyCount = bodyTrimmed.lines().count { it.trim().isNotEmpty() }
                    val isExplicitCanvas = fenceLang == "canvas"
                    if (bodyTrimmed.isNotEmpty() && (isExplicitCanvas || nonEmptyCount >= 3)) {
                        val title = inferDocumentTitle(fenceLang, fenceTitle, bodyTrimmed)
                        val lang = if (fenceLang.isNotEmpty() && fenceLang != "canvas") fenceLang else null
                        documents += CanvasArtifact.Document(docTitle = title, language = lang, body = bodyTrimmed)
                    }
                    if (isExplicitCanvas) {
                        if (bodyTrimmed.isNotEmpty()) proseSegments += bodyTrimmed
                    } else {
                        val rebuilt = buildString {
                            append(fenceOpenLine)
                            append('\n')
                            append(fenceBody)
                            if (fenceBody.isNotEmpty() && !fenceBody.endsWith("\n")) append('\n')
                            append("```")
                        }
                        proseSegments += rebuilt
                    }
                }
                inFence = false
                fenceLang = ""
                fenceTitle = null
                fenceOpenLine = ""
                fenceBody.clear()
            } else {
                if (fenceBody.isNotEmpty()) fenceBody.append('\n')
                fenceBody.append(line)
            }
        }

        if (inFence) {
            proseSegments += if (fenceBody.isEmpty()) fenceOpenLine else "$fenceOpenLine\n$fenceBody"
        } else if (currentProse.isNotEmpty()) {
            proseSegments += extractRawCandleJsonObjects(currentProse.toString(), candles)
        }

        val display = proseSegments
            .map { it.trim() }
            .filter { it.isNotEmpty() }
            .joinToString("\n\n")

        return ExtractedChatArtifacts(
            displayText = display,
            candles = candles,
            documents = documents,
        )
    }

    fun buildChangePrompt(
        artifact: CanvasArtifact,
        selectedCandle: Int?,
        selectedLine: Int?,
        showBidAsk: Boolean,
        showSpreadGuard: Boolean,
        showForecast: Boolean,
        instruction: String,
    ): String {
        val clean = instruction.trim()
        return when (artifact) {
            is CanvasArtifact.Candles -> {
                val spec = artifact.spec
                val lines = mutableListOf<String>()
                lines += "[Canvas change request for ${spec.symbol} (${spec.timeframe})]"
                val parts = mutableListOf("Last close ${formatPrice(spec.lastClose)}")
                spec.bid?.let { parts += "Bid ${formatPrice(it)}" }
                spec.ask?.let { parts += "Ask ${formatPrice(it)}" }
                spec.effectiveSpreadPct?.let { parts += String.format(Locale.US, "Spread %.2f%%", it) }
                spec.skewBps?.let { parts += String.format(Locale.US, "Skew %+.1f bps", it) }
                lines += "Current state: ${parts.joinToString(" · ")}"
                if (selectedCandle != null && selectedCandle in spec.candles.indices) {
                    val bar = spec.candles[selectedCandle]
                    lines += "Focused candle #${selectedCandle + 1} (${bar.label}): O ${formatPrice(bar.open)} · H ${formatPrice(bar.high)} · L ${formatPrice(bar.low)} · C ${formatPrice(bar.close)}"
                }
                val overlays = mutableListOf<String>()
                if (showBidAsk) overlays += "Bid/Ask"
                if (showSpreadGuard) {
                    overlays += String.format(Locale.US, "Spread Guard (%.1f%%–%.1f%%)", spec.guardMinPct, spec.guardMaxPct)
                }
                if (showForecast) overlays += "Forecast (p10–p90)"
                if (overlays.isNotEmpty()) lines += "Active overlays: ${overlays.joinToString(", ")}"
                lines += "Requested change: $clean"
                lines += "Apply this change and return an updated ```candles JSON block (keeping symbol, timeframe, candles, and updated bid, ask, spread_pct, skew_bps, and forecast fields) so the Canvas updates automatically."
                lines.joinToString("\n")
            }
            is CanvasArtifact.Document -> {
                val lines = mutableListOf<String>()
                val langTag = artifact.language?.let { " ($it)" } ?: ""
                lines += "[Canvas change request for ${artifact.docTitle}$langTag]"
                if (selectedLine != null) {
                    val bodyLines = artifact.body.lines()
                    if (selectedLine in bodyLines.indices) {
                        lines += "Focused line ${selectedLine + 1}: ${bodyLines[selectedLine].trim()}"
                    }
                }
                lines += "Current content:\n```\n${artifact.body.take(2400)}\n```"
                lines += "Requested change: $clean"
                lines += "Apply this change and return the complete updated content inside a fenced ```canvas block so the Canvas refreshes automatically."
                lines.joinToString("\n")
            }
        }
    }
}

// Secretary Bot Second-Brain & Relationship Map (Lockstep Mobile Parity)

enum class SecondBrainContactCategory(val label: String) {
    INVESTOR("Investors"),
    CLIENT("Clients"),
    TEAM("Team"),
    PARTNER("Partners"),
    OTHER("Other"),
}

data class SecondBrainContact(
    val id: String,
    val name: String,
    val telegramHandle: String? = null,
    val company: String? = null,
    val previousCompany: String? = null,
    val role: String? = null,
    val category: SecondBrainContactCategory = SecondBrainContactCategory.OTHER,
    val lastContactIso: String? = null,
    val lastChannel: String? = null,
    val summary: String = "",
    val openFollowups: List<String> = emptyList(),
    val messageCount: Int = 0,
    val careerChanged: Boolean = false,
)

data class SecondBrainTaskItem(
    val id: String,
    val title: String,
    val contactName: String? = null,
    val source: String = "Manual",
    val dueHint: String? = null,
    val done: Boolean = false,
)

data class CallNoteSummary(
    val id: String,
    val title: String,
    val appSource: String = "Mic",
    val startedAt: String = "",
    val keyPoints: List<String> = emptyList(),
    val commitments: List<String> = emptyList(),
)

data class SecondBrainState(
    val contacts: List<SecondBrainContact> = emptyList(),
    val tasks: List<SecondBrainTaskItem> = emptyList(),
    val callNotes: List<CallNoteSummary> = emptyList(),
) {
    fun toggleTask(id: String): SecondBrainState = copy(
        tasks = tasks.map { if (it.id == id) it.copy(done = !it.done) else it },
    )

    fun addTask(title: String, source: String = "Manual"): SecondBrainState {
        val clean = title.trim()
        if (clean.isEmpty()) return this
        if (tasks.any { it.title.equals(clean, ignoreCase = true) }) return this
        val next = SecondBrainTaskItem(
            id = "task-${tasks.size + 1}-${clean.hashCode().toUInt().toString(16)}",
            title = clean,
            source = source,
        )
        return copy(tasks = listOf(next) + tasks)
    }

    companion object {
        const val TELEGRAM_GATE_MESSAGE =
            "Connect Telegram with our standard pairing first to unlock full-history scanning."

        fun canStartTelegramHistoryScan(telegramPaired: Boolean): Boolean = telegramPaired
    }
}
