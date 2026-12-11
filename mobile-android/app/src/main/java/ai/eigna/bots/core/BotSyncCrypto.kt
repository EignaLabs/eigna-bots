package ai.eigna.bots.core

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

data class DecodedBotSyncSnapshot(
    val bots: List<BotProfile>,
    val deletedBotIds: Set<String>,
)

/**
 * Pure Kotlin HKDF-SHA384 + AES-256-GCM codec for `/v1/bots/sync` `EGS1` blobs,
 * byte-for-byte compatible with Desktop `bot_sync.rs` and iOS `BotSyncCrypto.swift`.
 */
object BotSyncCrypto {
    private val MAGIC = "EGS1".toByteArray(Charsets.UTF_8)
    private const val NONCE_LEN = 12
    private const val TAG_LEN = 16
    private val KDF_SALT = "eigna.bots.sync.v1.aead".toByteArray(Charsets.UTF_8)

    fun deriveKey(orgId: String, email: String): ByteArray? {
        val orgNorm = orgId.trim().lowercase()
        val emailNorm = email.trim().lowercase()
        if (orgNorm.isEmpty() || emailNorm.isEmpty()) return null

        val orgBytes = orgNorm.toByteArray(Charsets.UTF_8)
        val emailBytes = emailNorm.toByteArray(Charsets.UTF_8)
        val ikm = ByteArray(orgBytes.size + 1 + emailBytes.size)
        System.arraycopy(orgBytes, 0, ikm, 0, orgBytes.size)
        ikm[orgBytes.size] = 0
        System.arraycopy(emailBytes, 0, ikm, orgBytes.size + 1, emailBytes.size)

        // HKDF-Extract(salt, ikm) with HMAC-SHA384
        val prk = hmacSha384(KDF_SALT, ikm)

        // HKDF-Expand(prk, info, 32) -> single block T(1) = HMAC-SHA384(prk, info || 0x01)[0..32]
        val infoPrefix = "eigna.bots.sync.v1.key".toByteArray(Charsets.UTF_8)
        val expandInput = ByteArray(infoPrefix.size + orgBytes.size + emailBytes.size + 1)
        var pos = 0
        System.arraycopy(infoPrefix, 0, expandInput, pos, infoPrefix.size); pos += infoPrefix.size
        System.arraycopy(orgBytes, 0, expandInput, pos, orgBytes.size); pos += orgBytes.size
        System.arraycopy(emailBytes, 0, expandInput, pos, emailBytes.size); pos += emailBytes.size
        expandInput[pos] = 1
        val t1 = hmacSha384(prk, expandInput)
        return t1.copyOf(32)
    }

    fun aadBytes(orgId: String, email: String): ByteArray {
        val orgNorm = orgId.trim().lowercase()
        val emailNorm = email.trim().lowercase()
        return "eigna-bots-sync-v1:$orgNorm:$emailNorm".toByteArray(Charsets.UTF_8)
    }

    fun sealRaw(orgId: String, email: String, plaintext: ByteArray, customNonce: ByteArray? = null): String? {
        val key = deriveKey(orgId, email) ?: return null
        val nonce = if (customNonce != null && customNonce.size == NONCE_LEN) {
            customNonce
        } else {
            ByteArray(NONCE_LEN).also { SecureRandom().nextBytes(it) }
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(TAG_LEN * 8, nonce))
        cipher.updateAAD(aadBytes(orgId, email))
        val ctWithTag = cipher.doFinal(plaintext)
        val wire = ByteArray(MAGIC.size + NONCE_LEN + ctWithTag.size)
        System.arraycopy(MAGIC, 0, wire, 0, MAGIC.size)
        System.arraycopy(nonce, 0, wire, MAGIC.size, NONCE_LEN)
        System.arraycopy(ctWithTag, 0, wire, MAGIC.size + NONCE_LEN, ctWithTag.size)
        return Base64.getEncoder().encodeToString(wire)
    }

    fun openSnapshot(
        primaryOrgId: String,
        fallbackOrgIds: List<String>,
        email: String,
        ciphertextB64: String,
    ): DecodedBotSyncSnapshot? {
        val wire = runCatching { Base64.getDecoder().decode(ciphertextB64.trim()) }.getOrNull() ?: return null
        if (wire.size < MAGIC.size + NONCE_LEN + TAG_LEN) return null
        for (i in MAGIC.indices) {
            if (wire[i] != MAGIC[i]) return null
        }
        val nonce = wire.copyOfRange(MAGIC.size, MAGIC.size + NONCE_LEN)
        val ctWithTag = wire.copyOfRange(MAGIC.size + NONCE_LEN, wire.size)

        val candidates = LinkedHashSet<String>()
        if (primaryOrgId.isNotBlank()) candidates.add(primaryOrgId.trim().lowercase())
        fallbackOrgIds.forEach { if (it.isNotBlank()) candidates.add(it.trim().lowercase()) }
        candidates.add("person")

        for (orgCandidate in candidates) {
            val key = deriveKey(orgCandidate, email) ?: continue
            val plaintext = runCatching {
                val cipher = Cipher.getInstance("AES/GCM/NoPadding")
                cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(TAG_LEN * 8, nonce))
                cipher.updateAAD(aadBytes(orgCandidate, email))
                cipher.doFinal(ctWithTag)
            }.getOrNull() ?: continue
            val parsed = parseSnapshotJson(String(plaintext, Charsets.UTF_8))
            if (parsed != null) return parsed
        }
        return null
    }

    fun parseSnapshotJson(raw: String): DecodedBotSyncSnapshot? = runCatching {
        val root = EignaApiClient.EignaJson.parseToJsonElement(raw).jsonObject
        val deletedBotIds = (root["deletedBotIds"] as? JsonArray)
            .orEmpty()
            .mapNotNull { (it as? JsonPrimitive)?.contentOrNull?.trim() }
            .filter { it.isNotEmpty() }
            .toSet()

        val bots = (root["coworkers"] as? JsonArray).orEmpty().mapNotNull { el ->
            val obj = el as? JsonObject ?: return@mapNotNull null
            val id = obj.str("id")
            val name = obj.str("name")
            if (id.isEmpty() || name.isEmpty()) return@mapNotNull null
            val isOrch = obj.bool("isOrchestrator", "is_orchestrator") ?: (id == "cw-general")
            val status = obj.str("status").ifEmpty { "idle" }.let { if (it == "working") "idle" else it }
            BotProfile(
                id = id,
                name = name,
                role = obj.str("role"),
                status = status,
                modelId = obj.str("modelId", "model_id").ifEmpty { "eigna-base" },
                systemPrompt = obj.str("systemPrompt", "system_prompt"),
                isOrchestrator = isOrch,
                pinned = obj.bool("pinned") ?: isOrch,
                cloudEnabled = true,
                cloudPowerState = obj.str("cloudVmState", "cloud_vm_state").ifEmpty { "awake" },
                voiceId = obj.str("voiceId", "voice_id").ifEmpty { "eigna-aria" },
                autoApprovePermissions = obj.bool("autoApprovePermissions", "auto_approve_permissions") ?: true,
                parentBotId = obj.str("parentBotId", "parent_bot_id").takeIf { it.isNotEmpty() },
            )
        }
        DecodedBotSyncSnapshot(bots = bots, deletedBotIds = deletedBotIds)
    }.getOrNull()

    private fun hmacSha384(key: ByteArray, data: ByteArray): ByteArray {
        val mac = Mac.getInstance("HmacSHA384")
        mac.init(SecretKeySpec(key, "HmacSHA384"))
        return mac.doFinal(data)
    }

    private fun JsonObject.str(vararg keys: String): String {
        for (k in keys) {
            val v = (this[k] as? JsonPrimitive)?.contentOrNull?.trim()
            if (!v.isNullOrEmpty()) return v
        }
        return ""
    }

    private fun JsonObject.bool(vararg keys: String): Boolean? {
        for (k in keys) {
            val v = (this[k] as? JsonPrimitive)?.booleanOrNull
            if (v != null) return v
        }
        return null
    }
}
