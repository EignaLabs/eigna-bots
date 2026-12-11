package ai.eigna.bots.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import okhttp3.CookieJar
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.net.URLEncoder
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64
import java.util.concurrent.TimeUnit

data class PkcePair(
    val verifier: String,
    val challenge: String,
)

data class AuthSessionBundle(
    val account: EignaAccount,
    val sessionCookie: String?,
)

sealed interface PluginOAuthCallback {
    data class Handoff(
        val handoffCode: String,
        val provider: String,
        val account: String?,
    ) : PluginOAuthCallback

    data class Failure(
        val error: String,
        val provider: String?,
    ) : PluginOAuthCallback
}

sealed interface AuthDeepLinkCallback {
    data class Handoff(val handoffId: String?, val token: String?, val sessionCookie: String?) : AuthDeepLinkCallback
    data class Failure(val error: String) : AuthDeepLinkCallback
}

data class StreamChatResult(
    val reply: String,
    val reasoningContent: String?,
    val modelId: String,
    val modelWarming: Boolean = false,
)

class EignaApiException(
    val statusCode: Int,
    val errorCode: String,
    override val message: String,
) : Exception(message)

/**
 * Pure Kotlin + OkHttp 4 + kotlinx.serialization gateway client for `https://api.eigna.ai`.
 * Sends `X-Eigna-Protocol: eigna/1` and `X-Eigna-Origin: eigna-bots-android` on every call.
 */
class EignaApiClient(
    val baseUrl: String = DEFAULT_GATEWAY_URL,
    private val httpClient: OkHttpClient = defaultOkHttpClient(),
) {
    private val rootUrl: String = baseUrl.trim().trimEnd('/').removeSuffix("/v1")

    // ========================================================================
    // Auth: Email Code, OAuth / Handoff, Session, Switch Org, Logout
    // ========================================================================

    suspend fun startEmailCode(email: String): EmailAuthStartResponse = withContext(Dispatchers.IO) {
        val body = EignaJson.encodeToString(EmailAuthStartRequest(email = email.trim().lowercase()))
        val req = baseRequestBuilder("$rootUrl/auth/start", authCookie = null, apiKey = null)
            .post(body.toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not send sign-in code.")
            }
            if (raw.isBlank()) EmailAuthStartResponse()
            else EignaJson.decodeFromString<EmailAuthStartResponse>(raw)
        }
    }

    suspend fun verifyEmailCode(challengeId: String, code: String): AuthSessionBundle =
        withContext(Dispatchers.IO) {
            val body = EignaJson.encodeToString(
                EmailAuthVerifyRequest(challengeId = challengeId.trim(), code = code.trim()),
            )
            val req = baseRequestBuilder("$rootUrl/auth/verify", authCookie = null, apiKey = null)
                .post(body.toRequestBody(JSON_MEDIA_TYPE))
                .build()
            httpClient.newCall(req).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw parseApiError(resp.code, raw, "Invalid or expired verification code.")
                }
                val cookie = extractSessionCookie(resp.headers.values("Set-Cookie"))
                val account = parseSessionAccountJson(raw)
                AuthSessionBundle(account = account, sessionCookie = cookie)
            }
        }

    suspend fun startBrowserHandoff(
        pkceChallenge: String,
        provider: String? = null,
        redirectUri: String = ANDROID_AUTH_REDIRECT_URI,
        switchAccount: Boolean = false,
    ): HandoffStartResponse = withContext(Dispatchers.IO) {
        val payload = HandoffStartRequest(
            returnId = MOBILE_AUTH_RETURN_ID,
            codeChallenge = pkceChallenge,
            provider = provider?.trim()?.lowercase()?.takeIf { it.isNotEmpty() },
            redirectUri = redirectUri,
        )
        val req = baseRequestBuilder("$rootUrl/auth/handoffs/start", authCookie = null, apiKey = null)
            .post(EignaJson.encodeToString(payload).toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (resp.code != 201 && !resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Sign-in handoff is unavailable right now.")
            }
            val parsed = EignaJson.decodeFromString<HandoffStartResponse>(raw)
            val authUrl = buildHandoffUrl(
                authorizationUrl = parsed.authorizationUrl,
                provider = provider,
                redirectUri = redirectUri,
                switchAccount = switchAccount,
            )
            parsed.copy(authorizationUrl = authUrl)
        }
    }

    suspend fun exchangeBrowserHandoff(
        handoffId: String,
        codeVerifier: String,
    ): AuthSessionBundle? = withContext(Dispatchers.IO) {
        val payload = HandoffExchangeRequest(
            handoffId = handoffId.trim(),
            codeVerifier = codeVerifier.trim(),
        )
        val req = baseRequestBuilder("$rootUrl/auth/handoffs/exchange", authCookie = null, apiKey = null)
            .post(EignaJson.encodeToString(payload).toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (resp.code == 202) return@withContext null
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Browser sign-in could not be completed.")
            }
            val cookie = extractSessionCookie(resp.headers.values("Set-Cookie"))
            val account = parseSessionAccountJson(raw)
            AuthSessionBundle(account = account, sessionCookie = cookie)
        }
    }

    suspend fun fetchSession(sessionCookie: String?, apiKey: String? = null): EignaAccount =
        withContext(Dispatchers.IO) {
            val req = baseRequestBuilder("$rootUrl/auth/session", sessionCookie, apiKey).get().build()
            httpClient.newCall(req).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw parseApiError(resp.code, raw, "Your Eigna session expired. Sign in again.")
                }
                parseSessionAccountJson(raw)
            }
        }

    fun buildSwitchOrgRequest(sessionCookie: String?, orgSlug: String): Request {
        val payload = EignaJson.encodeToString(SwitchOrgRequest(orgSlug = orgSlug.trim()))
        return baseRequestBuilder("$rootUrl/auth/switch-org", sessionCookie, null)
            .header("Origin", EIGNA_APP_ORIGIN)
            .post(payload.toRequestBody(JSON_MEDIA_TYPE))
            .build()
    }

    suspend fun switchOrg(sessionCookie: String?, orgSlug: String): AuthSessionBundle =
        withContext(Dispatchers.IO) {
            val req = buildSwitchOrgRequest(sessionCookie, orgSlug)
            httpClient.newCall(req).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw parseApiError(resp.code, raw, "Could not switch workspace.")
                }
                val rotated = extractSessionCookie(resp.headers.values("Set-Cookie")) ?: sessionCookie
                AuthSessionBundle(account = parseSessionAccountJson(raw), sessionCookie = rotated)
            }
        }

    suspend fun logout(sessionCookie: String?): Unit = withContext(Dispatchers.IO) {
        val req = baseRequestBuilder("$rootUrl/auth/logout", sessionCookie, null)
            .post("{}".toRequestBody(JSON_MEDIA_TYPE))
            .build()
        runCatching { httpClient.newCall(req).execute().close() }
    }

    // ========================================================================
    // Cloud Billing & Free Trial (B18)
    // ========================================================================

    suspend fun fetchBillingStatus(sessionCookie: String?, apiKey: String? = null): CloudBillingStatus =
        withContext(Dispatchers.IO) {
            val req = baseRequestBuilder("$rootUrl/v1/billing/cloud/status", sessionCookie, apiKey).get().build()
            httpClient.newCall(req).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw parseApiError(resp.code, raw, "Could not load billing status.")
                }
                parseBillingStatusJson(raw)
            }
        }

    suspend fun createBillingPortal(
        sessionCookie: String?,
        apiKey: String? = null,
        returnUrl: String = ANDROID_BILLING_RETURN_URI,
    ): BillingPortalResponse = withContext(Dispatchers.IO) {
        val payload = EignaJson.encodeToString(BillingPortalRequest(returnUrl = returnUrl))
        val req = baseRequestBuilder("$rootUrl/v1/billing/cloud/portal", sessionCookie, apiKey)
            .post(payload.toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not open billing portal.")
            }
            EignaJson.decodeFromString<BillingPortalResponse>(raw)
        }
    }

    // ========================================================================
    // Models & SSE Streaming Chat Completions
    // ========================================================================

    suspend fun fetchModels(sessionCookie: String?, apiKey: String? = null): List<EignaModelItem> =
        withContext(Dispatchers.IO) {
            val req = baseRequestBuilder("$rootUrl/v1/models", sessionCookie, apiKey).get().build()
            httpClient.newCall(req).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw parseApiError(resp.code, raw, "Could not fetch models.")
                }
                parseModelsJson(raw)
            }
        }

    suspend fun streamChatCompletion(
        sessionCookie: String?,
        apiKey: String?,
        modelId: String,
        orgSlug: String?,
        systemPrompt: String?,
        history: List<ChatMessageItem>,
        reasoningEffort: String = "medium",
        onDelta: (contentDelta: String, reasoningDelta: String?) -> Unit,
    ): StreamChatResult = withContext(Dispatchers.IO) {
        val cleanModel = modelId.trim().ifEmpty { DEFAULT_MODEL_ID }
        val payloadJson = buildJsonObject {
            put("model", cleanModel)
            put("stream", true)
            put("reasoning_effort", reasoningEffort)
            put(
                "messages",
                buildJsonArray {
                    if (!systemPrompt.isNullOrBlank()) {
                        add(
                            buildJsonObject {
                                put("role", "system")
                                put("content", systemPrompt.trim())
                            },
                        )
                    }
                    history.takeLast(24).forEach { msg ->
                        if (msg.role == "system") return@forEach
                        if (msg.role == "assistant") {
                            val trimmed = msg.content.trimStart()
                            if (trimmed.startsWith("Error: HTTP ") || trimmed.startsWith("Error: ")) {
                                return@forEach
                            }
                        }
                        val images = msg.attachedImageDataUris.filter { it.startsWith("data:image/") }.take(4)
                        if (msg.content.isBlank() && images.isEmpty()) return@forEach
                        add(
                            buildJsonObject {
                                put("role", msg.role)
                                if (msg.role == "user" && images.isNotEmpty()) {
                                    put(
                                        "content",
                                        buildJsonArray {
                                            add(
                                                buildJsonObject {
                                                    put("type", "text")
                                                    put(
                                                        "text",
                                                        msg.content.ifBlank { "Analyze the attached image." },
                                                    )
                                                },
                                            )
                                            images.forEach { dataUri ->
                                                add(
                                                    buildJsonObject {
                                                        put("type", "image_url")
                                                        put(
                                                            "image_url",
                                                            buildJsonObject { put("url", dataUri) },
                                                        )
                                                    },
                                                )
                                            }
                                        },
                                    )
                                } else {
                                    put("content", msg.content)
                                }
                            },
                        )
                    }
                },
            )
        }

        val reqBuilder = baseRequestBuilder("$rootUrl/v1/chat/completions", sessionCookie, apiKey)
            .header("Accept", "text/event-stream, application/json")
            .post(payloadJson.toString().toRequestBody(JSON_MEDIA_TYPE))
        buildModelProtocolUri(orgSlug, cleanModel)?.let { uri ->
            reqBuilder.header(HEADER_EIGNA_URI, uri)
        }

        httpClient.newCall(reqBuilder.build()).execute().use { resp ->
            val contentType = resp.header("Content-Type").orEmpty().lowercase()
            if (resp.code == 503) {
                val raw = resp.body?.string().orEmpty()
                if (isModelWarmingBody(raw)) {
                    return@withContext StreamChatResult(
                        reply = "Your company model is waking up (~12 min). Switch to Eigna Base to keep working now.",
                        reasoningContent = null,
                        modelId = cleanModel,
                        modelWarming = true,
                    )
                }
                throw parseApiError(resp.code, raw, "Eigna model is temporarily unavailable.")
            }
            if (!resp.isSuccessful) {
                val raw = resp.body?.string().orEmpty()
                throw parseApiError(resp.code, raw, "Chat completion failed.")
            }

            if (contentType.contains("text/event-stream")) {
                val contentBuf = StringBuilder()
                val reasoningBuf = StringBuilder()
                val source = resp.body?.source()
                    ?: throw EignaApiException(500, "empty_stream", "Empty chat stream.")
                while (!source.exhausted()) {
                    val line = source.readUtf8Line() ?: break
                    val trimmed = line.trim()
                    if (!trimmed.startsWith("data:")) continue
                    val data = trimmed.removePrefix("data:").trim()
                    if (data.isEmpty() || data == "[DONE]") continue
                    val parsedDelta = parseSseChunk(data)
                    if (parsedDelta.error != null) {
                        throw EignaApiException(500, "stream_error", parsedDelta.error)
                    }
                    if (parsedDelta.content.isNotEmpty() || !parsedDelta.reasoning.isNullOrEmpty()) {
                        contentBuf.append(parsedDelta.content)
                        parsedDelta.reasoning?.let { reasoningBuf.append(it) }
                        onDelta(parsedDelta.content, parsedDelta.reasoning)
                    }
                }
                val finalReply = contentBuf.toString().trim()
                if (finalReply.isEmpty()) {
                    throw EignaApiException(500, "empty_reply", "Eigna model returned an empty reply.")
                }
                return@withContext StreamChatResult(
                    reply = finalReply,
                    reasoningContent = reasoningBuf.toString().trim().takeIf { it.isNotEmpty() },
                    modelId = cleanModel,
                )
            } else {
                val raw = resp.body?.string().orEmpty()
                val parsed = parseChatCompletionBody(raw)
                onDelta(parsed.reply, parsed.reasoningContent)
                return@withContext parsed.copy(modelId = cleanModel)
            }
        }
    }

    // ========================================================================
    // Bots & Sync (/v1/bots/sync)
    // ========================================================================

    suspend fun getBotSync(sessionCookie: String?, apiKey: String? = null): GetBotSyncResponse =
        withContext(Dispatchers.IO) {
            val req = baseRequestBuilder("$rootUrl/v1/bots/sync", sessionCookie, apiKey).get().build()
            httpClient.newCall(req).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw parseApiError(resp.code, raw, "Could not fetch synced Bots.")
                }
                EignaJson.decodeFromString<GetBotSyncResponse>(raw)
            }
        }

    suspend fun putBotSync(
        sessionCookie: String?,
        apiKey: String? = null,
        payload: PutBotSyncRequest,
    ): PutBotSyncResponse = withContext(Dispatchers.IO) {
        val req = baseRequestBuilder("$rootUrl/v1/bots/sync", sessionCookie, apiKey)
            .put(EignaJson.encodeToString(payload).toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not sync Bots.")
            }
            EignaJson.decodeFromString<PutBotSyncResponse>(raw)
        }
    }

    // ========================================================================
    // 24/7 Cloud Routines (B19: /v1/bots/routines)
    // ========================================================================

    suspend fun listRoutines(sessionCookie: String?, apiKey: String? = null): List<CloudRoutine> =
        withContext(Dispatchers.IO) {
            val req = baseRequestBuilder("$rootUrl/v1/bots/routines", sessionCookie, apiKey).get().build()
            httpClient.newCall(req).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw parseApiError(resp.code, raw, "Could not load 24/7 Cloud Routines.")
                }
                parseRoutinesListJson(raw)
            }
        }

    suspend fun upsertRoutine(
        sessionCookie: String?,
        apiKey: String? = null,
        routineId: String,
        payload: UpsertRoutineRequest,
    ): CloudRoutine = withContext(Dispatchers.IO) {
        val encodedId = urlEncode(routineId.trim())
        val req = baseRequestBuilder("$rootUrl/v1/bots/routines/$encodedId", sessionCookie, apiKey)
            .put(EignaJson.encodeToString(payload).toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not save routine.")
            }
            EignaJson.decodeFromString<CloudRoutine>(raw)
        }
    }

    suspend fun deleteRoutine(
        sessionCookie: String?,
        apiKey: String? = null,
        routineId: String,
    ): Unit = withContext(Dispatchers.IO) {
        val encodedId = urlEncode(routineId.trim())
        val req = baseRequestBuilder("$rootUrl/v1/bots/routines/$encodedId", sessionCookie, apiKey)
            .delete()
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful && resp.code != 404) {
                throw parseApiError(resp.code, raw, "Could not delete routine.")
            }
        }
    }

    suspend fun runRoutineNow(
        sessionCookie: String?,
        apiKey: String? = null,
        routineId: String,
    ): RoutineRunRecord = withContext(Dispatchers.IO) {
        val encodedId = urlEncode(routineId.trim())
        val req = baseRequestBuilder("$rootUrl/v1/bots/routines/$encodedId/run", sessionCookie, apiKey)
            .post("{}".toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not trigger routine run.")
            }
            if (raw.isBlank()) {
                RoutineRunRecord(
                    id = "run-${System.currentTimeMillis()}",
                    routineId = routineId,
                    status = "queued",
                    summary = "Routine dispatched to Eigna Cloud.",
                )
            } else {
                EignaJson.decodeFromString<RoutineRunRecord>(raw)
            }
        }
    }

    suspend fun listRoutineRuns(
        sessionCookie: String?,
        apiKey: String? = null,
        routineId: String? = null,
    ): List<RoutineRunRecord> = withContext(Dispatchers.IO) {
        val query = routineId?.takeIf { it.isNotBlank() }?.let { "?routine_id=${urlEncode(it)}" }.orEmpty()
        val req = baseRequestBuilder("$rootUrl/v1/bots/routines/runs$query", sessionCookie, apiKey).get().build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not load routine run logs.")
            }
            parseRoutineRunsJson(raw)
        }
    }

    // ========================================================================
    // Cloud Bot VMs (/v1/cloud-vms)
    // ========================================================================

    suspend fun listCloudVms(sessionCookie: String?, apiKey: String? = null): List<CloudVmView> =
        withContext(Dispatchers.IO) {
            val req = baseRequestBuilder("$rootUrl/v1/cloud-vms", sessionCookie, apiKey).get().build()
            httpClient.newCall(req).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw parseApiError(resp.code, raw, "Could not load Cloud Bot VMs.")
                }
                EignaJson.decodeFromString<CloudVmsListResponse>(raw).data.map(::sanitizeVmView)
            }
        }

    suspend fun wakeCloudVm(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
    ): CloudVmView = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val req = baseRequestBuilder("$rootUrl/v1/cloud-vms/$botId/wake", sessionCookie, apiKey)
            .post("{}".toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not wake Cloud Bot VM.")
            }
            sanitizeVmView(EignaJson.decodeFromString(raw))
        }
    }

    suspend fun pauseCloudVm(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
    ): CloudVmView = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val req = baseRequestBuilder("$rootUrl/v1/cloud-vms/$botId/pause", sessionCookie, apiKey)
            .post("{}".toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not pause Cloud Bot VM.")
            }
            sanitizeVmView(EignaJson.decodeFromString(raw))
        }
    }

    suspend fun fetchCloudVmScreen(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
    ): CloudVmScreenSnapshot = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val req = baseRequestBuilder("$rootUrl/v1/cloud-vms/$botId/screen", sessionCookie, apiKey).get().build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not capture Cloud VM screen.")
            }
            sanitizeScreenSnapshot(EignaJson.decodeFromString(raw))
        }
    }

    suspend fun sendCloudVmInput(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
        input: CloudVmInputRequest,
    ): CloudVmScreenSnapshot = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val req = baseRequestBuilder("$rootUrl/v1/cloud-vms/$botId/input", sessionCookie, apiKey)
            .post(EignaJson.encodeToString(input).toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not send Cloud VM input.")
            }
            sanitizeScreenSnapshot(EignaJson.decodeFromString(raw))
        }
    }

    suspend fun runCloudVmTerminal(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
        command: String,
        timeoutSecs: Int = 20,
    ): CloudVmTerminalResult = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val body = EignaJson.encodeToString(
            CloudVmTerminalRequest(command = command.trim(), timeoutSecs = timeoutSecs),
        )
        val req = baseRequestBuilder("$rootUrl/v1/cloud-vms/$botId/terminal", sessionCookie, apiKey)
            .post(body.toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Cloud VM command failed.")
            }
            val parsed = EignaJson.decodeFromString<CloudVmTerminalResult>(raw)
            parsed.copy(
                stdout = sanitizeProviderOutput(parsed.stdout),
                stderr = sanitizeProviderOutput(parsed.stderr),
                cwd = sanitizeProviderOutput(parsed.cwd),
                vm = sanitizeVmView(parsed.vm),
            )
        }
    }

    suspend fun openZedInCloudVm(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
    ): CloudVmTerminalResult = runCloudVmTerminal(
        sessionCookie = sessionCookie,
        apiKey = apiKey,
        botId = botId,
        command = OPEN_ZED_VM_COMMAND,
        timeoutSecs = 15,
    )

    suspend fun listCloudVmFiles(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
        subpath: String = "",
    ): CloudVmFilesResult = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val cleanPath = subpath.trim()
        require(!cleanPath.contains("..") && !cleanPath.contains('\\')) { "Invalid workspace path." }
        val query = if (cleanPath.isNotEmpty()) "?path=${urlEncode(cleanPath)}" else ""
        val req = baseRequestBuilder("$rootUrl/v1/cloud-vms/$botId/files$query", sessionCookie, apiKey)
            .get()
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not list Cloud VM files.")
            }
            val parsed = EignaJson.decodeFromString<CloudVmFilesResult>(raw)
            parsed.copy(
                path = sanitizeProviderOutput(parsed.path),
                vm = sanitizeVmView(parsed.vm),
            )
        }
    }

    suspend fun readCloudVmFilePreview(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
        filePath: String,
    ): String {
        val clean = filePath.trim()
        require(clean.isNotEmpty() && !clean.contains("..") && !clean.contains('\'')) {
            "Invalid file path."
        }
        val result = runCloudVmTerminal(
            sessionCookie = sessionCookie,
            apiKey = apiKey,
            botId = botId,
            command = "head -c 16384 '$clean'",
            timeoutSecs = 10,
        )
        return result.stdout.ifBlank { result.stderr.ifBlank { "(empty file)" } }
    }

    // ========================================================================
    // Native QR Channel Pairing (/v1/cloud-vms/{bot_id}/channels/*)
    // ========================================================================

    private fun normalizePairingChannel(channel: String): String {
        val norm = channel.trim().lowercase()
        require(norm == "whatsapp" || norm == "signal" || norm == "telegram") {
            "Unsupported channel: $channel"
        }
        return norm
    }

    suspend fun fetchCloudVmChannels(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
    ): CloudVmChannelsResponse = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val req = baseRequestBuilder("$rootUrl/v1/cloud-vms/$botId/channels", sessionCookie, apiKey)
            .get()
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not load channel pairing states.")
            }
            val parsed = EignaJson.decodeFromString<CloudVmChannelsResponse>(raw)
            parsed.copy(
                channels = parsed.channels.map { ch ->
                    ch.copy(lastError = ch.lastError?.let(::sanitizeProviderOutput))
                },
            )
        }
    }

    suspend fun startCloudVmChannelPair(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
        channel: String,
        forceRefresh: Boolean = true,
        deviceName: String = "Eigna Bots Android",
    ): ChannelState = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val normChannel = normalizePairingChannel(channel)
        val body = EignaJson.encodeToString(
            StartChannelPairRequest(forceRefresh = forceRefresh, deviceName = deviceName),
        )
        val req = baseRequestBuilder(
            "$rootUrl/v1/cloud-vms/$botId/channels/$normChannel/pair",
            sessionCookie,
            apiKey,
        )
            .post(body.toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not start channel pairing.")
            }
            val parsed = EignaJson.decodeFromString<ChannelState>(raw)
            parsed.copy(lastError = parsed.lastError?.let(::sanitizeProviderOutput))
        }
    }

    suspend fun sendCloudVmChannelAction(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
        channel: String,
        request: ChannelActionRequest,
    ): ChannelState = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val normChannel = normalizePairingChannel(channel)
        val body = EignaJson.encodeToString(request)
        val req = baseRequestBuilder(
            "$rootUrl/v1/cloud-vms/$botId/channels/$normChannel/action",
            sessionCookie,
            apiKey,
        )
            .post(body.toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not update channel pairing.")
            }
            val parsed = EignaJson.decodeFromString<ChannelState>(raw)
            parsed.copy(lastError = parsed.lastError?.let(::sanitizeProviderOutput))
        }
    }

    suspend fun wipeCloudVmFiles(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
    ): Unit = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val req = baseRequestBuilder("$rootUrl/v1/cloud-vms/$botId/files", sessionCookie, apiKey)
            .delete()
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not wipe Cloud VM files.")
            }
        }
    }

    suspend fun syncCloudVmVault(
        sessionCookie: String?,
        apiKey: String? = null,
        botId: String,
        secrets: Map<String, String>,
    ): CloudVmVaultPutResult = withContext(Dispatchers.IO) {
        assertValidBotId(botId)
        val body = EignaJson.encodeToString(CloudVmVaultPutRequest(secrets = secrets))
        val req = baseRequestBuilder("$rootUrl/v1/cloud-vms/$botId/vault", sessionCookie, apiKey)
            .put(body.toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not sync Vault secrets to Cloud VM.")
            }
            if (raw.isBlank()) CloudVmVaultPutResult(synced = true, count = secrets.size)
            else EignaJson.decodeFromString(raw)
        }
    }

    // ========================================================================
    // Plugins 1-Click OAuth (B17/B19) & Streamable HTTP MCP (2025-03-26)
    // ========================================================================

    suspend fun fetchPluginOAuthProviders(
        sessionCookie: String?,
        apiKey: String? = null,
    ): List<PluginOAuthProviderInfo> = withContext(Dispatchers.IO) {
        val req = baseRequestBuilder("$rootUrl/v1/plugins/oauth/providers", sessionCookie, apiKey).get().build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not fetch plugin OAuth providers.")
            }
            EignaJson.decodeFromString<PluginOAuthProvidersResponse>(raw).providers
        }
    }

    suspend fun startPluginOAuth(
        sessionCookie: String?,
        apiKey: String? = null,
        providerSlug: String,
        redirectUri: String = ANDROID_PLUGIN_OAUTH_REDIRECT_URI,
    ): PluginOAuthStartResponse = withContext(Dispatchers.IO) {
        val slug = urlEncode(providerSlug.trim().lowercase())
        val body = EignaJson.encodeToString(PluginOAuthStartRequest(redirectUri = redirectUri))
        val req = baseRequestBuilder("$rootUrl/v1/plugins/oauth/$slug/start", sessionCookie, apiKey)
            .post(body.toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not start 1-click OAuth for $providerSlug.")
            }
            EignaJson.decodeFromString(raw)
        }
    }

    suspend fun exchangePluginOAuth(
        sessionCookie: String?,
        apiKey: String? = null,
        handoffCode: String,
    ): PluginOAuthExchangeResponse = withContext(Dispatchers.IO) {
        val body = EignaJson.encodeToString(PluginOAuthExchangeRequest(handoffCode = handoffCode.trim()))
        val req = baseRequestBuilder("$rootUrl/v1/plugins/oauth/exchange", sessionCookie, apiKey)
            .post(body.toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not complete plugin authorization.")
            }
            EignaJson.decodeFromString(raw)
        }
    }

    /**
     * Probes a Streamable HTTP MCP (protocol `2025-03-26`) endpoint with `initialize` + `tools/list`.
     */
    suspend fun probeStreamableHttpMcp(
        endpointUrl: String,
        bearerToken: String? = null,
    ): List<McpToolDescriptor> = withContext(Dispatchers.IO) {
        val cleanUrl = endpointUrl.trim()
        require(cleanUrl.startsWith("https://") || cleanUrl.startsWith("http://")) {
            "MCP endpoint must start with https:// or http://."
        }
        val initPayload = buildJsonObject {
            put("jsonrpc", "2.0")
            put("id", 1)
            put("method", "initialize")
            put(
                "params",
                buildJsonObject {
                    put("protocolVersion", "2025-03-26")
                    put("capabilities", buildJsonObject {})
                    put(
                        "clientInfo",
                        buildJsonObject {
                            put("name", "eigna-bots-android")
                            put("version", WhatsNewStore.CURRENT_APP_VERSION)
                        },
                    )
                },
            )
        }.toString()

        val initReqBuilder = Request.Builder()
            .url(cleanUrl)
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .header("MCP-Protocol-Version", "2025-03-26")
            .post(initPayload.toRequestBody(JSON_MEDIA_TYPE))
        if (!bearerToken.isNullOrBlank()) {
            initReqBuilder.header("Authorization", "Bearer ${bearerToken.trim()}")
        }

        var sessionId: String? = null
        httpClient.newCall(initReqBuilder.build()).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw EignaApiException(resp.code, "mcp_init_failed", "MCP initialize returned HTTP ${resp.code}.")
            }
            sessionId = resp.header("Mcp-Session-Id")
        }

        val listPayload = buildJsonObject {
            put("jsonrpc", "2.0")
            put("id", 2)
            put("method", "tools/list")
            put("params", buildJsonObject {})
        }.toString()

        val listReqBuilder = Request.Builder()
            .url(cleanUrl)
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .header("MCP-Protocol-Version", "2025-03-26")
            .post(listPayload.toRequestBody(JSON_MEDIA_TYPE))
        sessionId?.let { listReqBuilder.header("Mcp-Session-Id", it) }
        if (!bearerToken.isNullOrBlank()) {
            listReqBuilder.header("Authorization", "Bearer ${bearerToken.trim()}")
        }

        httpClient.newCall(listReqBuilder.build()).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw EignaApiException(resp.code, "mcp_tools_failed", "MCP tools/list returned HTTP ${resp.code}.")
            }
            parseMcpToolsResponse(raw)
        }
    }

    // ========================================================================
    // Duplex Voice (kata-voice-duplex-v1) & Voice Cloning
    // ========================================================================

    suspend fun fetchVoices(sessionCookie: String?, apiKey: String? = null): List<BotVoiceProfile> =
        withContext(Dispatchers.IO) {
            val req = baseRequestBuilder("$rootUrl/v1/bots/voices", sessionCookie, apiKey).get().build()
            httpClient.newCall(req).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw parseApiError(resp.code, raw, "Could not load Bot voices.")
                }
                val voices = EignaJson.decodeFromString<BotVoicesResponse>(raw).voices
                voices.ifEmpty { BUILTIN_VOICES }
            }
        }

    suspend fun cloneVoice(
        sessionCookie: String?,
        apiKey: String? = null,
        request: CloneVoiceRequest,
    ): BotVoiceProfile = withContext(Dispatchers.IO) {
        val req = baseRequestBuilder("$rootUrl/v1/bots/voices/clone", sessionCookie, apiKey)
            .post(EignaJson.encodeToString(request).toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not clone voice.")
            }
            EignaJson.decodeFromString(raw)
        }
    }

    suspend fun synthesizeSpeech(
        sessionCookie: String?,
        apiKey: String? = null,
        text: String,
        voiceId: String = "eigna-aria",
    ): BotSpeechResponse = withContext(Dispatchers.IO) {
        val payload = BotSpeechRequest(text = text.trim().take(1200), voiceId = voiceId)
        val req = baseRequestBuilder("$rootUrl/v1/bots/voice/speech", sessionCookie, apiKey)
            .post(EignaJson.encodeToString(payload).toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Voice synthesis failed.")
            }
            EignaJson.decodeFromString(raw)
        }
    }

    suspend fun runDuplexVoiceTurn(
        sessionCookie: String?,
        apiKey: String? = null,
        request: DuplexVoiceRequest,
    ): DuplexVoiceResponse = withContext(Dispatchers.IO) {
        val req = baseRequestBuilder("$rootUrl/v1/bots/voice/duplex", sessionCookie, apiKey)
            .post(EignaJson.encodeToString(request).toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Duplex voice turn failed.")
            }
            EignaJson.decodeFromString(raw)
        }
    }

    // ========================================================================
    // Org Brand Theme (/v1/settings/theme)
    // ========================================================================

    suspend fun fetchOrgTheme(sessionCookie: String?, apiKey: String? = null): OrgThemeState =
        withContext(Dispatchers.IO) {
            val req = baseRequestBuilder("$rootUrl/v1/settings/theme", sessionCookie, apiKey).get().build()
            httpClient.newCall(req).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw parseApiError(resp.code, raw, "Could not load organization theme.")
                }
                EignaJson.decodeFromString(raw)
            }
        }

    suspend fun putOrgTheme(
        sessionCookie: String?,
        apiKey: String? = null,
        palette: BrandThemePalette?,
        expected: BrandThemePalette?,
    ): OrgThemeState = withContext(Dispatchers.IO) {
        val body = EignaJson.encodeToString(PutOrgThemeRequest(theme = palette, expected = expected))
        val req = baseRequestBuilder("$rootUrl/v1/settings/theme", sessionCookie, apiKey)
            .put(body.toRequestBody(JSON_MEDIA_TYPE))
            .build()
        httpClient.newCall(req).execute().use { resp ->
            val raw = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw parseApiError(resp.code, raw, "Could not update organization theme.")
            }
            EignaJson.decodeFromString(raw)
        }
    }

    // ========================================================================
    // Request Building & Pure Helpers
    // ========================================================================

    private fun baseRequestBuilder(
        url: String,
        authCookie: String?,
        apiKey: String?,
    ): Request.Builder {
        val builder = Request.Builder()
            .url(url)
            .header("Accept", "application/json")
            .header(HEADER_EIGNA_PROTOCOL, EIGNA_PROTOCOL_VERSION)
            .header(HEADER_EIGNA_ORIGIN, EIGNA_ORIGIN_ANDROID)
            .header("Origin", EIGNA_APP_ORIGIN)

        val cleanKey = apiKey?.trim().orEmpty()
        val cleanCookie = authCookie?.trim().orEmpty()
        when {
            cleanKey.isNotEmpty() -> builder.header("Authorization", "Bearer $cleanKey")
            cleanCookie.isNotEmpty() -> builder.header("Cookie", cleanCookie)
        }
        return builder
    }

    companion object {
        const val DEFAULT_GATEWAY_URL = "https://api.eigna.ai"
        const val DEFAULT_MODEL_ID = "eigna-base"
        const val OPEN_ZED_VM_COMMAND = "eigna-vm-ctl zed"
        const val HEADER_EIGNA_PROTOCOL = "X-Eigna-Protocol"
        const val EIGNA_PROTOCOL_VERSION = "eigna/1"
        const val HEADER_EIGNA_ORIGIN = "X-Eigna-Origin"
        const val EIGNA_ORIGIN_ANDROID = "eigna-bots-android"
        const val HEADER_EIGNA_URI = "X-Eigna-Uri"
        const val EIGNA_APP_ORIGIN = "https://app.eigna.ai"
        const val MOBILE_AUTH_RETURN_ID = "mobile"
        const val ANDROID_AUTH_REDIRECT_URI = "eigna://auth/callback"
        const val ANDROID_PLUGIN_OAUTH_REDIRECT_URI = "eigna-bots://plugin-oauth/callback"
        const val ANDROID_BILLING_RETURN_URI = "eigna://billing/return"

        fun buildHandoffUrl(
            authorizationUrl: String,
            provider: String? = null,
            redirectUri: String? = null,
            switchAccount: Boolean = false,
        ): String = buildString {
            append(authorizationUrl.trim())
            if (!provider.isNullOrBlank() && !contains("provider=")) {
                append(if (contains('?')) '&' else '?')
                append("provider=")
                append(urlEncode(provider.trim().lowercase()))
            }
            if (!redirectUri.isNullOrBlank() && !contains("redirect_uri=")) {
                append(if (contains('?')) '&' else '?')
                append("redirect_uri=")
                append(urlEncode(redirectUri))
            }
            if (switchAccount && !contains("switch_account=")) {
                append(if (contains('?')) '&' else '?')
                append("switch_account=1")
            }
        }

        private val JSON_MEDIA_TYPE = "application/json; charset=utf-8".toMediaType()

        val EignaJson: Json = Json {
            ignoreUnknownKeys = true
            isLenient = true
            encodeDefaults = true
            explicitNulls = false
        }

        val BUILTIN_VOICES: List<BotVoiceProfile> = listOf(
            BotVoiceProfile(
                id = "eigna-aria",
                name = "Aria",
                origin = "builtin",
                language = "Multilingual",
                description = "Warm, articulate studio voice",
            ),
            BotVoiceProfile(
                id = "eigna-atlas",
                name = "Atlas",
                origin = "builtin",
                language = "Multilingual",
                description = "Calm, grounded studio baritone",
            ),
        )

        fun defaultOkHttpClient(): OkHttpClient = OkHttpClient.Builder()
            .cookieJar(CookieJar.NO_COOKIES)
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(90, TimeUnit.SECONDS)
            .writeTimeout(30, TimeUnit.SECONDS)
            .build()

        fun generatePkceS256(): PkcePair {
            val raw = ByteArray(48)
            SecureRandom().nextBytes(raw)
            val encoder = Base64.getUrlEncoder().withoutPadding()
            val verifier = encoder.encodeToString(raw)
            val digest = MessageDigest.getInstance("SHA-256").digest(verifier.toByteArray(Charsets.UTF_8))
            val challenge = encoder.encodeToString(digest)
            return PkcePair(verifier = verifier, challenge = challenge)
        }

        fun extractSessionCookie(setCookies: List<String>): String? {
            var fallback: String? = null
            for (header in setCookies) {
                val pair = header.substringBefore(';').trim()
                val eq = pair.indexOf('=')
                if (eq <= 0) continue
                val name = pair.substring(0, eq).trim()
                val value = pair.substring(eq + 1).trim()
                if (name.isEmpty() || value.isEmpty()) continue
                if (name == "__Host-eigna" || name == "eigna-local") return pair
                if (fallback == null) fallback = pair
            }
            return fallback
        }

        fun parseSessionAccountJson(raw: String): EignaAccount {
            val root = EignaJson.parseToJsonElement(raw).jsonObject
            val session = root["session"] as? JsonObject ?: root
            val onboarding = root["onboarding"] as? JsonObject
            val user = session["user"] as? JsonObject ?: JsonObject(emptyMap())
            val orgId = session.str("org_id", "orgId")
            val orgSlug = session.str("org_slug", "orgSlug")
            val orgName = session.str("org_display_name", "orgDisplayName").ifEmpty {
                orgSlug.ifEmpty { "Workspace" }
            }
            val orgSector = session.str("org_sector", "orgSector")
            val orgLogoUrl = session.str("org_logo_url", "orgLogoUrl", "logo_url", "logoUrl")
                .takeIf { it.isNotBlank() }
            val email = user.str("email")
            val userId = user.str("id")
            val userName = user.str("name").takeIf { it.isNotEmpty() }
            val role = user.str("role").ifEmpty { "member" }
            val companyId = onboarding?.str("company_id")?.takeIf { it.isNotEmpty() }

            val memberships = (session["memberships"] as? JsonArray).orEmpty().mapNotNull { el ->
                val obj = el as? JsonObject ?: return@mapNotNull null
                val mOrgId = obj.str("org_id", "orgId")
                if (mOrgId.isEmpty()) return@mapNotNull null
                EignaMembership(
                    orgId = mOrgId,
                    orgSlug = obj.str("org_slug", "orgSlug"),
                    orgDisplayName = obj.str("org_display_name", "orgDisplayName").ifEmpty {
                        obj.str("org_slug", "orgSlug")
                    },
                    orgSector = obj.str("org_sector", "orgSector"),
                    role = obj.str("role").ifEmpty { "member" },
                    orgLogoUrl = obj.str("org_logo_url", "orgLogoUrl", "logo_url", "logoUrl")
                        .takeIf { it.isNotBlank() },
                )
            }.ifEmpty {
                if (orgId.isNotEmpty()) {
                    listOf(
                        EignaMembership(
                            orgId = orgId,
                            orgSlug = orgSlug,
                            orgDisplayName = orgName,
                            orgSector = orgSector,
                            role = role,
                            orgLogoUrl = orgLogoUrl,
                        ),
                    )
                } else {
                    emptyList()
                }
            }

            return EignaAccount(
                userId = userId,
                email = email,
                name = userName,
                role = role,
                orgId = orgId,
                orgSlug = orgSlug,
                orgName = orgName,
                orgLogoUrl = orgLogoUrl,
                companyId = companyId,
                approved = true,
                memberships = memberships,
            )
        }

        fun parseBillingStatusJson(raw: String): CloudBillingStatus =
            EignaJson.decodeFromString(raw)

        fun parseRoutinesListJson(raw: String): List<CloudRoutine> {
            val el = EignaJson.parseToJsonElement(raw)
            return when (el) {
                is JsonArray -> EignaJson.decodeFromString<List<CloudRoutine>>(raw)
                else -> EignaJson.decodeFromString<CloudRoutinesListResponse>(raw).items
            }
        }

        fun parseRoutineRunsJson(raw: String): List<RoutineRunRecord> {
            val el = EignaJson.parseToJsonElement(raw)
            return when (el) {
                is JsonArray -> EignaJson.decodeFromString<List<RoutineRunRecord>>(raw)
                else -> EignaJson.decodeFromString<RoutineRunsResponse>(raw).items
            }
        }

        fun parseModelsJson(raw: String): List<EignaModelItem> {
            val root = EignaJson.parseToJsonElement(raw)
            val arr: JsonArray = when (root) {
                is JsonArray -> root
                is JsonObject -> (root["data"] as? JsonArray) ?: (root["models"] as? JsonArray) ?: JsonArray(emptyList())
                else -> JsonArray(emptyList())
            }
            val models = arr.mapNotNull { el ->
                val obj = el as? JsonObject ?: return@mapNotNull null
                val id = obj.str("id", "name")
                if (id.isEmpty()) return@mapNotNull null
                val business = obj.str("business").takeIf { it.isNotEmpty() }
                val variant = obj.str("variant").lowercase()
                val packKind = obj.str("pack_kind").lowercase()
                val kind = obj.str("kind").ifEmpty { business ?: obj.str("owned_by").ifEmpty { "eigna" } }
                val version = obj.str("version").ifEmpty { "v1" }
                val idLower = id.lowercase()
                val tier = when {
                    idLower == DEFAULT_MODEL_ID || variant == "base" || variant == "shared-base" || kind.lowercase() == "base" -> "base"
                    packKind == "custom" -> "custom"
                    else -> "company"
                }
                val readinessStr = when (val r = obj["readiness"]) {
                    is JsonPrimitive -> r.contentOrNull
                    is JsonObject -> r.str("state").takeIf { it.isNotEmpty() }
                    else -> null
                }
                val servingStr = when (val s = obj["serving_state"]) {
                    is JsonPrimitive -> s.contentOrNull
                    is JsonObject -> s.str("state").takeIf { it.isNotEmpty() }
                    else -> null
                }
                val status = when {
                    servingStr?.contains("warm", ignoreCase = true) == true -> "warming"
                    servingStr?.contains("asleep", ignoreCase = true) == true -> "asleep"
                    readinessStr.equals("ready", ignoreCase = true) -> "ready"
                    readinessStr?.contains("warm", ignoreCase = true) == true -> "warming"
                    else -> obj.str("status").lowercase().ifEmpty { "ready" }
                }
                val name = obj.str("name").ifEmpty {
                    if (idLower == DEFAULT_MODEL_ID) "Eigna Base" else id
                }
                val ownedBy = obj.str("owned_by").takeIf { it.isNotEmpty() }
                val hardware = (obj["hardware"] as? JsonObject)?.let { hwObj ->
                    runCatching {
                        EignaJson.decodeFromString<ModelHardwareTelemetry>(hwObj.toString())
                    }.getOrNull()?.takeIf { it.gpuName.isNotBlank() || it.machineId.isNotBlank() }
                }
                val baseModels = extractBaseModels(obj)
                EignaModelItem(
                    id = id,
                    name = name,
                    kind = business ?: kind,
                    status = if (status == "active") "ready" else status,
                    version = version,
                    tier = tier,
                    business = business,
                    readiness = readinessStr,
                    protocolUri = buildModelProtocolUri(ownedBy, id, tier),
                    supportsVision = (obj["capabilities"] as? JsonObject)?.get("image_input")?.jsonPrimitive?.booleanOrNull ?: true,
                    supportsVoice = idLower.contains("voice") || idLower.contains("duplex"),
                    hardware = hardware,
                    baseModels = baseModels,
                )
            }
            return models.sortedWith(
                compareBy<EignaModelItem> {
                    when (it.tier) {
                        "base" -> 0
                        "company" -> 1
                        else -> 2
                    }
                }.thenBy { if (it.id == DEFAULT_MODEL_ID) 0 else 1 },
            )
        }

        fun extractBaseModels(obj: JsonObject): List<String> {
            val out = mutableListOf<String>()
            fun collect(el: JsonElement?) {
                when (el) {
                    is JsonArray -> el.forEach { item ->
                        val s = (item as? JsonPrimitive)?.contentOrNull?.trim()
                        if (!s.isNullOrEmpty() && out.none { it.equals(s, ignoreCase = true) }) {
                            out.add(s)
                        }
                    }
                    is JsonPrimitive -> el.contentOrNull?.split(",")?.forEach { part ->
                        val s = part.trim()
                        if (s.isNotEmpty() && out.none { it.equals(s, ignoreCase = true) }) {
                            out.add(s)
                        }
                    }
                    else -> Unit
                }
            }
            collect(obj["base_models"])
            val hwObj = obj["hardware"] as? JsonObject
            if (out.isEmpty()) collect(hwObj?.get("base_models"))
            if (out.isEmpty()) collect(obj["base_model"])
            if (out.isEmpty()) collect(hwObj?.get("base_model"))
            return out
        }

        data class SseChunkDelta(
            val content: String = "",
            val reasoning: String? = null,
            val error: String? = null,
        )

        fun parseSseChunk(payload: String): SseChunkDelta {
            val obj = runCatching { EignaJson.parseToJsonElement(payload).jsonObject }.getOrNull()
                ?: return SseChunkDelta()
            val errMsg = (obj["error"] as? JsonObject)?.str("message")?.takeIf { it.isNotEmpty() }
            if (errMsg != null) return SseChunkDelta(error = errMsg)
            val firstChoice = (obj["choices"] as? JsonArray)?.firstOrNull() as? JsonObject
                ?: return SseChunkDelta()
            val delta = (firstChoice["delta"] as? JsonObject) ?: (firstChoice["message"] as? JsonObject)
                ?: return SseChunkDelta()
            val content = extractContentText(delta["content"])
            val reasoning = delta.str("reasoning_content").takeIf { it.isNotEmpty() }
            return SseChunkDelta(content = content, reasoning = reasoning)
        }

        fun parseChatCompletionBody(raw: String): StreamChatResult {
            val trimmed = raw.trim()
            if (trimmed.startsWith("data:") || trimmed.startsWith("event:")) {
                val content = StringBuilder()
                val reasoning = StringBuilder()
                trimmed.lines().forEach { line ->
                    val l = line.trim()
                    if (!l.startsWith("data:")) return@forEach
                    val data = l.removePrefix("data:").trim()
                    if (data.isEmpty() || data == "[DONE]") return@forEach
                    val chunk = parseSseChunk(data)
                    if (chunk.error != null) throw EignaApiException(500, "stream_error", chunk.error)
                    content.append(chunk.content)
                    chunk.reasoning?.let { reasoning.append(it) }
                }
                return StreamChatResult(
                    reply = content.toString().trim(),
                    reasoningContent = reasoning.toString().trim().takeIf { it.isNotEmpty() },
                    modelId = DEFAULT_MODEL_ID,
                )
            }
            val obj = EignaJson.parseToJsonElement(trimmed).jsonObject
            val errMsg = (obj["error"] as? JsonObject)?.str("message")?.takeIf { it.isNotEmpty() }
            if (errMsg != null) throw EignaApiException(500, "chat_error", errMsg)
            val msg = ((obj["choices"] as? JsonArray)?.firstOrNull() as? JsonObject)
                ?.get("message") as? JsonObject
            val reply = extractContentText(msg?.get("content")).trim()
            val reasoning = msg?.str("reasoning_content")?.takeIf { it.isNotEmpty() }
            return StreamChatResult(reply = reply, reasoningContent = reasoning, modelId = DEFAULT_MODEL_ID)
        }

        fun parsePluginOAuthCallbackUrl(rawUrl: String): PluginOAuthCallback? {
            val trimmed = rawUrl.trim()
            val lower = trimmed.lowercase()
            val isPluginCallback = lower.startsWith("eigna-bots://plugin-oauth/callback") ||
                lower.startsWith("eigna-bots://oauth/callback") ||
                lower.startsWith("eigna://plugin-oauth/callback") ||
                lower.startsWith("eigna://oauth/callback")
            if (!isPluginCallback) return null
            val query = trimmed.substringAfter('?', missingDelimiterValue = "")
            if (query.isEmpty()) return null
            val params = parseQueryParams(query)
            val err = params["error"]?.takeIf { it.isNotBlank() }
            val provider = params["provider"]?.lowercase()?.takeIf { it.isNotBlank() }
            if (err != null) return PluginOAuthCallback.Failure(error = err, provider = provider)
            val handoffCode = params["handoff_code"]?.takeIf { it.isNotBlank() } ?: return null
            return PluginOAuthCallback.Handoff(
                handoffCode = handoffCode,
                provider = provider ?: "plugin",
                account = params["account"]?.takeIf { it.isNotBlank() },
            )
        }

        fun parseAuthDeepLinkUrl(rawUrl: String): AuthDeepLinkCallback? {
            val trimmed = rawUrl.trim()
            val lower = trimmed.lowercase()
            if (!lower.startsWith("eigna://auth/callback") && !lower.startsWith("eigna-bots://auth/callback")) {
                return null
            }
            val query = trimmed.substringAfter('?', missingDelimiterValue = "")
            val params = parseQueryParams(query)
            val err = params["error"]?.takeIf { it.isNotBlank() }
            if (err != null) return AuthDeepLinkCallback.Failure(err)
            return AuthDeepLinkCallback.Handoff(
                handoffId = params["handoff_id"]?.takeIf { it.isNotBlank() },
                token = params["token"]?.takeIf { it.isNotBlank() },
                sessionCookie = params["session_cookie"]?.takeIf { it.isNotBlank() },
            )
        }

        fun parseMcpToolsResponse(raw: String): List<McpToolDescriptor> {
            val jsonPayload = if (raw.trimStart().startsWith("data:") || raw.trimStart().startsWith("event:")) {
                raw.lines()
                    .map { it.trim() }
                    .filter { it.startsWith("data:") }
                    .map { it.removePrefix("data:").trim() }
                    .lastOrNull { it.startsWith("{") }
                    .orEmpty()
            } else {
                raw
            }
            if (jsonPayload.isBlank()) return emptyList()
            val obj = EignaJson.parseToJsonElement(jsonPayload).jsonObject
            val toolsArr = (obj["result"] as? JsonObject)?.get("tools") as? JsonArray ?: return emptyList()
            return toolsArr.mapNotNull { el ->
                val toolObj = el as? JsonObject ?: return@mapNotNull null
                val name = toolObj.str("name")
                if (name.isEmpty()) return@mapNotNull null
                McpToolDescriptor(name = name, description = toolObj.str("description"))
            }
        }

        /**
         * Scrubs infrastructure host markers so no underlying provider name appears in UI/logs.
         */
        fun sanitizeProviderOutput(raw: String): String {
            if (raw.isEmpty()) return raw
            return raw
                .replace(Regex("-fly(?![a-z0-9])", RegexOption.IGNORE_CASE), "-eigna")
                .replace(Regex("\\b(?:api\\.)?machines\\.dev\\b", RegexOption.IGNORE_CASE), "cloud.eigna.internal")
                .replace(Regex("\\b(?:[a-z0-9-]+\\.)?fly\\.(?:io|dev)\\b", RegexOption.IGNORE_CASE), "cloud.eigna.internal")
                .replace(Regex("\\bflyio\\b", RegexOption.IGNORE_CASE), "eigna")
        }

        fun buildModelProtocolUri(orgSlug: String?, modelId: String, tier: String = "base"): String? {
            val cleanModel = modelId.trim().lowercase().replace(Regex("[^a-z0-9._-]"), "")
            if (cleanModel.isEmpty()) return null
            if (tier == "base" || cleanModel == DEFAULT_MODEL_ID) {
                return "eigna://base/$cleanModel"
            }
            val cleanOrg = orgSlug?.trim()?.lowercase()?.replace(Regex("[^a-z0-9._-]"), "").orEmpty()
            return if (cleanOrg.isNotEmpty()) {
                "eigna://org/$cleanOrg/model/$cleanModel"
            } else {
                "eigna://base/$cleanModel"
            }
        }

        private fun sanitizeVmView(vm: CloudVmView): CloudVmView = vm.copy(
            region = sanitizeProviderOutput(vm.region),
            runtime = sanitizeProviderOutput(vm.runtime),
        )

        private fun sanitizeScreenSnapshot(snap: CloudVmScreenSnapshot): CloudVmScreenSnapshot = snap.copy(
            width = if (snap.width > 0) snap.width else CloudVmPointerMath.DEFAULT_SCREEN_WIDTH,
            height = if (snap.height > 0) snap.height else CloudVmPointerMath.DEFAULT_SCREEN_HEIGHT,
            url = sanitizeProviderOutput(snap.url),
            title = sanitizeProviderOutput(snap.title),
            cwd = sanitizeProviderOutput(snap.cwd),
            vm = sanitizeVmView(snap.vm),
        )

        private fun assertValidBotId(botId: String) {
            require(
                botId.length in 1..128 &&
                    !botId.contains("..") &&
                    Regex("^[A-Za-z0-9][A-Za-z0-9_.:-]*$").matches(botId),
            ) { "Invalid Bot ID." }
        }

        private fun isModelWarmingBody(raw: String): Boolean {
            val lower = raw.lowercase()
            return lower.contains("model_not_ready") ||
                lower.contains("serving_warming") ||
                lower.contains("serving_asleep") ||
                lower.contains("warming") ||
                lower.contains("asleep")
        }

        private fun parseApiError(status: Int, raw: String, fallbackMessage: String): EignaApiException {
            val parsed = runCatching { EignaJson.parseToJsonElement(raw).jsonObject }.getOrNull()
            val errEl = parsed?.get("error")
            val code = when (errEl) {
                is JsonObject -> errEl.str("code")
                is JsonPrimitive -> errEl.contentOrNull.orEmpty()
                else -> "http_$status"
            }.ifEmpty { "http_$status" }
            val msg = when (errEl) {
                is JsonObject -> errEl.str("message")
                else -> parsed?.str("message").orEmpty()
            }.ifEmpty { fallbackMessage }
            return EignaApiException(statusCode = status, errorCode = code, message = sanitizeProviderOutput(msg))
        }

        private fun extractContentText(el: JsonElement?): String = when (el) {
            is JsonPrimitive -> el.contentOrNull.orEmpty()
            is JsonArray -> el.mapNotNull { item ->
                (item as? JsonObject)?.str("text")?.takeIf { it.isNotEmpty() }
            }.joinToString("\n")
            else -> ""
        }

        private fun JsonObject.str(vararg keys: String): String {
            for (k in keys) {
                val v = (this[k] as? JsonPrimitive)?.contentOrNull?.trim()
                if (!v.isNullOrEmpty()) return v
            }
            return ""
        }

        private fun parseQueryParams(query: String): Map<String, String> =
            query.split('&')
                .mapNotNull { pair ->
                    val idx = pair.indexOf('=')
                    if (idx <= 0) return@mapNotNull null
                    val k = java.net.URLDecoder.decode(pair.substring(0, idx), "UTF-8")
                    val v = java.net.URLDecoder.decode(pair.substring(idx + 1), "UTF-8")
                    k to v
                }
                .toMap()

        private fun urlEncode(value: String): String =
            URLEncoder.encode(value, "UTF-8").replace("+", "%20")
    }
}
