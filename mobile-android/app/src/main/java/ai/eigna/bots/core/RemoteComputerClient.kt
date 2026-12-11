package ai.eigna.bots.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import java.io.BufferedReader
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.net.InetSocketAddress
import java.net.Socket
import java.util.UUID

@Serializable
data class ConnectedComputer(
    val id: String = UUID.randomUUID().toString(),
    val name: String,
    val hostPort: String,
    val token: String,
    val isOnline: Boolean = false,
    val lastStatus: String? = null,
)

data class RemoteComputerReply(
    val reply: String,
    val reasoningContent: String? = null,
    val modelId: String? = null,
)

/**
 * Pure Kotlin TCP JSON-RPC 2.0 client talking directly to Desktop's opt-in ACP v1 TCP endpoint
 * over Tailscale/LAN with the 256-bit ACP bearer token (Herdr-style bridge).
 */
object RemoteComputerClient {
    fun parseHostPort(raw: String): Pair<String, Int>? {
        val clean = raw.trim()
            .removePrefix("tcp://")
            .removePrefix("http://")
            .removePrefix("https://")
        val colon = clean.lastIndexOf(':')
        if (colon <= 0 || colon >= clean.lastIndex) return null
        val host = clean.substring(0, colon).trim()
        val port = clean.substring(colon + 1).trim().toIntOrNull() ?: return null
        if (host.isEmpty() || port !in 1..65535) return null
        return host to port
    }

    suspend fun testConnection(computer: ConnectedComputer): String {
        val result = sendRpc(
            hostPort = computer.hostPort,
            token = computer.token,
            method = "initialize",
            params = buildJsonObject { put("authToken", computer.token.trim()) },
            timeoutMs = 10_000,
        )
        val version = ((result["agentInfo"] as? JsonObject)?.get("version") as? JsonPrimitive)?.contentOrNull ?: "ACP v1"
        return "Connected · Eigna Bots v$version"
    }

    suspend fun listBots(computer: ConnectedComputer): List<BotProfile> {
        val result = sendRpc(
            hostPort = computer.hostPort,
            token = computer.token,
            method = "bots.list",
            params = buildJsonObject { put("authToken", computer.token.trim()) },
            timeoutMs = 10_000,
        )
        val arr = result["topLevelBots"] as? JsonArray ?: return emptyList()
        return arr.mapNotNull { el ->
            val obj = el as? JsonObject ?: return@mapNotNull null
            val id = (obj["id"] as? JsonPrimitive)?.contentOrNull?.trim().orEmpty()
            val name = (obj["name"] as? JsonPrimitive)?.contentOrNull?.trim().orEmpty()
            if (id.isEmpty() || name.isEmpty()) return@mapNotNull null
            val role = (obj["role"] as? JsonPrimitive)?.contentOrNull?.trim().orEmpty().ifEmpty { "Computer Bot" }
            val status = (obj["status"] as? JsonPrimitive)?.contentOrNull?.trim().orEmpty().ifEmpty { "idle" }
            val modelId = (obj["modelId"] as? JsonPrimitive)?.contentOrNull?.trim().orEmpty().ifEmpty { "eigna-base" }
            val isOrch = (obj["isOrchestrator"] as? JsonPrimitive)?.booleanOrNull ?: false
            BotProfile(
                id = "remote:${computer.id}:$id",
                name = name,
                role = role,
                status = status,
                modelId = modelId,
                isOrchestrator = isOrch,
                pinned = false,
                cloudEnabled = false,
                cloudPowerState = "remote",
                remoteComputerId = computer.id,
                remoteComputerName = computer.name,
                remoteBotId = id,
            )
        }
    }

    suspend fun sendMessage(
        computer: ConnectedComputer,
        remoteBotId: String,
        text: String,
    ): RemoteComputerReply {
        val result = sendRpc(
            hostPort = computer.hostPort,
            token = computer.token,
            method = "chat.send",
            params = buildJsonObject {
                put("authToken", computer.token.trim())
                put("botId", remoteBotId)
                put("text", text)
            },
            timeoutMs = 90_000,
        )
        val reply = (result["reply"] as? JsonPrimitive)?.contentOrNull.orEmpty()
        val thinking = (result["thinking"] as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotBlank() }
        val modelId = (result["modelId"] as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotBlank() }
        return RemoteComputerReply(reply = reply, reasoningContent = thinking, modelId = modelId)
    }

    private suspend fun sendRpc(
        hostPort: String,
        token: String,
        method: String,
        params: JsonObject,
        timeoutMs: Int,
    ): JsonObject = withContext(Dispatchers.IO) {
        val (host, port) = parseHostPort(hostPort)
            ?: throw IllegalArgumentException("Invalid host:port '$hostPort'. Example: 100.64.0.10:17945")
        val cleanToken = token.trim()
        if (cleanToken.isEmpty()) {
            throw IllegalStateException("ACP token is required. Copy it from Desktop Settings.")
        }

        val reqJson = buildJsonObject {
            put("jsonrpc", "2.0")
            put("id", 1)
            put("method", method)
            put("params", params)
        }.toString()

        Socket().use { socket ->
            socket.connect(InetSocketAddress(host, port), minOf(timeoutMs, 10_000))
            socket.soTimeout = timeoutMs
            val writer = OutputStreamWriter(socket.getOutputStream(), Charsets.UTF_8)
            writer.write("X-Eigna-Acp-Token: $cleanToken\n")
            writer.write("$reqJson\n")
            writer.flush()

            val reader = BufferedReader(InputStreamReader(socket.getInputStream(), Charsets.UTF_8))
            while (true) {
                val line = reader.readLine() ?: break
                val trimmed = line.trim()
                if (trimmed.isEmpty()) continue
                val obj = runCatching {
                    EignaApiClient.EignaJson.parseToJsonElement(trimmed).jsonObject
                }.getOrNull() ?: continue
                if (obj.containsKey("method") && !obj.containsKey("result") && !obj.containsKey("error")) {
                    continue
                }
                val errObj = obj["error"] as? JsonObject
                if (errObj != null) {
                    val code = (errObj["code"] as? JsonPrimitive)?.intOrNull ?: -32603
                    val msg = (errObj["message"] as? JsonPrimitive)?.contentOrNull
                        ?: "Remote computer returned an error."
                    if (code == -32001) {
                        throw IllegalStateException("ACP token rejected by your computer. Copy the latest token from Desktop Settings.")
                    }
                    throw IllegalStateException(msg)
                }
                val resultObj = obj["result"] as? JsonObject
                if (resultObj != null) {
                    return@withContext resultObj
                }
            }
            throw IllegalStateException("Connection closed before response.")
        }
    }
}
