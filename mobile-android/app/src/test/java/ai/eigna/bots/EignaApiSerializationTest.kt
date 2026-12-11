package ai.eigna.bots

import ai.eigna.bots.core.AssistantTurnSanitizer
import ai.eigna.bots.core.AuthDeepLinkCallback
import ai.eigna.bots.core.BillingPortalResponse
import ai.eigna.bots.core.BotProfile
import ai.eigna.bots.core.BotTopology
import ai.eigna.bots.core.ChannelActionRequest
import ai.eigna.bots.core.CloudVmChannelsResponse
import ai.eigna.bots.core.EignaApiClient
import ai.eigna.bots.core.EignaViewModel
import ai.eigna.bots.core.HandoffStartRequest
import ai.eigna.bots.core.StartChannelPairRequest
import ai.eigna.bots.ui.components.OAuthProvider
import ai.eigna.bots.ui.components.encodeQrMatrix
import ai.eigna.bots.core.GetBotSyncResponse
import ai.eigna.bots.core.PluginOAuthCallback
import ai.eigna.bots.core.PluginOAuthExchangeResponse
import ai.eigna.bots.core.PluginOAuthProvidersResponse
import ai.eigna.bots.core.PluginSection
import ai.eigna.bots.core.PutBotSyncRequest
import ai.eigna.bots.core.UpsertRoutineRequest
import ai.eigna.bots.core.VoiceAudioController
import kotlinx.serialization.encodeToString
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Offline unit tests verifying all api.eigna.ai JSON contracts using recorded mock fixtures.
 * Zero live network or database calls.
 */
class EignaApiSerializationTest {

    @Test
    fun billingTrialAndPortalFixtures_deserializeAccurately() {
        val recordedTrialJson = """
            {
              "plan": "pro_cloud",
              "status": "trialing",
              "is_trial": true,
              "trial_days_remaining": 11,
              "trial_ends_at": "2026-12-20T00:00:00Z",
              "has_stripe_billing": false,
              "cloud_vms_limit": 3,
              "cloud_vms_active": 1
            }
        """.trimIndent()

        val billing = EignaApiClient.parseBillingStatusJson(recordedTrialJson)
        assertTrue(billing.isTrial)
        assertEquals(11, billing.trialDaysRemaining)
        assertEquals("2026-12-20T00:00:00Z", billing.trialEndsAt)
        assertFalse(billing.hasStripeBilling)
        assertEquals("Trial · 11d left · No card required", billing.trialBadgeCopy)

        val recordedPortalJson = """
            {"url": "https://billing.stripe.com/p/session/test_123"}
        """.trimIndent()
        val portal = EignaApiClient.EignaJson.decodeFromString<BillingPortalResponse>(recordedPortalJson)
        assertEquals("https://billing.stripe.com/p/session/test_123", portal.resolvedUrl)
    }

    @Test
    fun routinesAndRunsFixtures_serializeAndDeserializeCleanly() {
        val recordedRoutinesJson = """
            {
              "data": [
                {
                  "id": "rtn-01",
                  "bot_id": "cw-general",
                  "title": "Morning Gmail Digest",
                  "instruction": "Daily at 9:00 summarize priority inbox threads",
                  "cron": "0 9 * * *",
                  "timezone": "Europe/Madrid",
                  "enabled": true,
                  "run_in_cloud": true,
                  "next_run_at": "2026-12-10T09:00:00Z",
                  "last_status": "succeeded"
                }
              ]
            }
        """.trimIndent()

        val routines = EignaApiClient.parseRoutinesListJson(recordedRoutinesJson)
        assertEquals(1, routines.size)
        assertEquals("rtn-01", routines[0].id)
        assertTrue(routines[0].runInCloud)
        assertEquals("0 9 * * *", routines[0].cron)

        val upsertJson = EignaApiClient.EignaJson.encodeToString(
            UpsertRoutineRequest(
                botId = "cw-general",
                title = "Hourly Check",
                instruction = "Every hour audit open PRs",
                cron = "0 * * * *",
                runInCloud = true,
            ),
        )
        assertTrue(upsertJson.contains("\"run_in_cloud\":true"))
        assertTrue(upsertJson.contains("\"bot_id\":\"cw-general\""))

        val recordedRunsJson = """
            {
              "runs": [
                {
                  "id": "run-77",
                  "routine_id": "rtn-01",
                  "bot_id": "cw-general",
                  "status": "succeeded",
                  "summary": "Summarized 4 unread messages.",
                  "started_at": "2026-12-09T09:00:00Z",
                  "duration_ms": 1420
                }
              ]
            }
        """.trimIndent()
        val runs = EignaApiClient.parseRoutineRunsJson(recordedRunsJson)
        assertEquals(1, runs.size)
        assertEquals("run-77", runs[0].id)
        assertEquals(1420L, runs[0].durationMs)
    }

    @Test
    fun pluginsOAuthAndMcpFixtures_parseAndHandleDeepLinks() {
        val recordedProvidersJson = """
            {
              "providers": [
                {
                  "slug": "google-workspace",
                  "name": "Google Workspace",
                  "configured": true,
                  "callback_url": "https://api.eigna.ai/v1/plugins/oauth/google-workspace/callback",
                  "scopes": ["gmail.readonly", "calendar.readonly", "drive.readonly", "spreadsheets.readonly"]
                },
                {
                  "slug": "github",
                  "name": "GitHub",
                  "configured": true,
                  "callback_url": "https://api.eigna.ai/v1/plugins/oauth/github/callback",
                  "scopes": ["repo", "read:user"]
                }
              ]
            }
        """.trimIndent()
        val providers = EignaApiClient.EignaJson.decodeFromString<PluginOAuthProvidersResponse>(recordedProvidersJson).providers
        assertEquals(2, providers.size)
        assertEquals("google-workspace", providers[0].slug)
        assertTrue(providers[0].configured)

        val exchangeJson = """
            {
              "provider": "gmail",
              "access_token": "tok_mock_only",
              "refresh_token": "ref_mock_only",
              "expires_in_secs": 3600,
              "account_label": "founder@eigna.ai"
            }
        """.trimIndent()
        val exchanged = EignaApiClient.EignaJson.decodeFromString<PluginOAuthExchangeResponse>(exchangeJson)
        assertEquals("founder@eigna.ai", exchanged.accountLabel)

        val pluginCb = EignaApiClient.parsePluginOAuthCallbackUrl(
            "eigna-bots://plugin-oauth/callback?handoff_code=hc_999&provider=gmail&account=founder%40eigna.ai",
        )
        assertTrue(pluginCb is PluginOAuthCallback.Handoff)
        pluginCb as PluginOAuthCallback.Handoff
        assertEquals("hc_999", pluginCb.handoffCode)
        assertEquals("gmail", pluginCb.provider)
        assertEquals("founder@eigna.ai", pluginCb.account)

        val authCb = EignaApiClient.parseAuthDeepLinkUrl("eigna://auth/callback?handoff_id=ho_123")
        assertTrue(authCb is AuthDeepLinkCallback.Handoff)
        assertEquals("ho_123", (authCb as AuthDeepLinkCallback.Handoff).handoffId)

        val recordedMcpSse = """
            event: message
            data: {"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"whatsapp_send_template","description":"Send WhatsApp Business template"},{"name":"markets_quote","description":"Read market quote"}]}}
        """.trimIndent()
        val tools = EignaApiClient.parseMcpToolsResponse(recordedMcpSse)
        assertEquals(2, tools.size)
        assertEquals("whatsapp_send_template", tools[0].name)
    }

    @Test
    fun syncModelsSseAndSanitizerFixtures_workOffline() {
        val syncJson = """
            {
              "object": "bots.sync",
              "exists": true,
              "revision": 42,
              "schema_version": "eigna_bots_sync_v1",
              "ciphertext_b64": "RUdTMQAAAA==",
              "updated_by_device_id": "android-pixel"
            }
        """.trimIndent()
        val sync = EignaApiClient.EignaJson.decodeFromString<GetBotSyncResponse>(syncJson)
        assertTrue(sync.exists)
        assertEquals(42L, sync.revision)

        val putPayload = EignaApiClient.EignaJson.encodeToString(
            PutBotSyncRequest(expectedRevision = 42L, ciphertextB64 = "RUdTMQAAAA==", deviceId = "android-1"),
        )
        assertTrue(putPayload.contains("\"expected_revision\":42"))

        val modelsJson = """
            {
              "data": [
                {"id": "acme-coding-v2", "name": "Acme Coding", "business": "coding", "readiness": "ready", "owned_by": "acme"},
                {"id": "eigna-base", "name": "Eigna Base", "variant": "base", "readiness": "ready"}
              ]
            }
        """.trimIndent()
        val models = EignaApiClient.parseModelsJson(modelsJson)
        assertEquals(2, models.size)
        assertEquals("eigna-base", models[0].id)
        assertEquals("eigna://base/eigna-base", models[0].protocolUri)
        assertEquals("acme-coding-v2", models[1].id)
        assertEquals("eigna://org/acme/model/acme-coding-v2", models[1].protocolUri)

        val sseBody = """
            data: {"choices":[{"delta":{"reasoning_content":"Checking..."}}]}
            data: {"choices":[{"delta":{"content":"Hello "}}]}
            data: {"choices":[{"delta":{"content":"from Eigna!"}}]}
            data: [DONE]
        """.trimIndent()
        val chat = EignaApiClient.parseChatCompletionBody(sseBody)
        assertEquals("Hello from Eigna!", chat.reply)
        assertEquals("Checking...", chat.reasoningContent)

        assertEquals(
            "kernel 6.8-eigna on cloud.eigna.internal",
            EignaApiClient.sanitizeProviderOutput("kernel 6.8-fly on api.machines.dev"),
        )

        val pkce = EignaApiClient.generatePkceS256()
        assertTrue(pkce.verifier.length >= 43)
        assertTrue(pkce.challenge.length >= 43)
        assertFalse(pkce.challenge.contains('='))

        val wav = VoiceAudioController.pcm16ToWav(ByteArray(320))
        assertEquals(364, wav.size)
        assertEquals("RIFF", String(wav.copyOfRange(0, 4)))
        assertEquals("WAVE", String(wav.copyOfRange(8, 12)))
        assertNotNull(EignaApiClient.extractSessionCookie(listOf("__Host-eigna=abc123; Path=/; HttpOnly")))
    }

    @Test
    fun channelPairingContractAndZxingQrMatrix_matchLockedSpec() {
        val raw = """
            {
              "bot_id": "cw-cloud-1",
              "channels": [
                {
                  "channel": "whatsapp",
                  "status": "awaiting_scan",
                  "qr": "2@EignaV0190AndroidQRPayload,key,1",
                  "qr_version": 2,
                  "linked_identity": null,
                  "dm_policy": "pairing",
                  "allow_from": ["+34600112233"],
                  "pairing_requests": [
                    {
                      "code": "K7M4P2",
                      "sender_id": "+34612001442",
                      "sender_label": "Elena Navarro",
                      "requested_at": "2026-12-09T02:30:00Z"
                    }
                  ],
                  "last_error": null,
                  "updated_at": "2026-12-09T02:30:00Z"
                }
              ]
            }
        """.trimIndent()
        val parsed = EignaApiClient.EignaJson.decodeFromString<CloudVmChannelsResponse>(raw)
        assertEquals("cw-cloud-1", parsed.botId)
        assertEquals(1, parsed.channels.size)
        assertEquals("whatsapp", parsed.channels[0].channel)
        assertEquals("awaiting_scan", parsed.channels[0].status)
        assertEquals(2, parsed.channels[0].qrVersion)
        assertEquals("K7M4P2", parsed.channels[0].pairingRequests.first().code)

        val pairReq = EignaApiClient.EignaJson.encodeToString(
            StartChannelPairRequest.serializer(),
            StartChannelPairRequest(forceRefresh = true, deviceName = "Eigna Bots Android"),
        )
        assertTrue(pairReq.contains("\"force_refresh\":true"))
        assertTrue(pairReq.contains("\"device_name\":\"Eigna Bots Android\""))

        val actionReq = EignaApiClient.EignaJson.encodeToString(
            ChannelActionRequest.serializer(),
            ChannelActionRequest(action = "approve", code = "K7M4P2"),
        )
        assertTrue(actionReq.contains("\"action\":\"approve\""))
        assertTrue(actionReq.contains("\"code\":\"K7M4P2\""))

        val matrix = encodeQrMatrix("2@EignaV0190AndroidQRPayload,key,1")
        assertNotNull(matrix)
        assertTrue(matrix!!.size >= 21)
        assertEquals(matrix.size, matrix.first().size)
        // Top-left finder pattern module must be dark
        assertTrue(matrix[0][0])
        assertEquals(null, encodeQrMatrix("   "))

        // Zero WhatsApp Web, TestNet, or legacy Edel Markets MCP labels anywhere in Android plugin catalog or presets
        val catalog = EignaViewModel.defaultPluginsCatalog()
        for (p in catalog) {
            assertFalse(p.name.lowercase().contains("whatsapp web"))
            assertFalse(p.description.lowercase().contains("whatsapp web"))
            assertFalse(p.name.lowercase().contains("edel markets mcp"))
            assertFalse(p.name.lowercase().contains("testnet"))
            assertFalse(p.description.lowercase().contains("testnet"))
        }
        assertTrue(catalog.any { it.slug == "edel-markets" && it.name == "Edel Markets" && it.section == PluginSection.FINANCE_TRADING.name })
        assertTrue(catalog.any { it.slug == "figma" && it.name == "Figma" && it.section == PluginSection.SOCIAL_CREATIVE.name && it.needsYouBadge })
        assertTrue(catalog.any { it.slug == "blender" && it.name == "Blender" && it.section == PluginSection.SOCIAL_CREATIVE.name && it.needsYouBadge })
        assertTrue(EignaViewModel.MCP_PRESETS.any { it.name == "Edel Markets" && it.defaultUrl == "https://mcp.edel-api.xyz/mcp" })
        assertTrue(EignaViewModel.MCP_PRESETS.any { it.slug == "mcp-figma" && it.defaultUrl == "https://mcp.figma.com/mcp" })
        for (preset in EignaViewModel.MCP_PRESETS) {
            assertFalse(preset.name.lowercase().contains("edel markets mcp"))
            assertFalse(preset.name.lowercase().contains("testnet"))
            assertFalse(preset.description.lowercase().contains("testnet"))
            assertFalse(preset.defaultUrl.lowercase().contains("testnet"))
        }
    }

    @Test
    fun subBotsTopologyAndAssistantTurnSanitizer_enforceSharedVmAndCleanChat() {
        val subJson = """
            {
              "id": "subbot-1",
              "name": "ContratoAnalista",
              "role": "Smart Contract Auditor",
              "modelId": "eigna-base",
              "parent_bot_id": "cw-general",
              "status": "working"
            }
        """.trimIndent()
        val decodedSub = EignaApiClient.EignaJson.decodeFromString<BotProfile>(subJson)
        assertEquals("cw-general", decodedSub.parentBotId)
        assertTrue(decodedSub.isSubBot)
        assertEquals("working", decodedSub.status)

        val group = BotProfile(
            id = "grp-sec",
            name = "Security Group",
            role = "Group",
            modelId = "eigna-base",
            isGroup = true,
            cloudEnabled = true,
            cloudPowerState = "awake",
        )
        val parent = BotProfile(
            id = "cw-general",
            name = "Orchestrator Bot",
            role = "Orchestrator",
            modelId = "eigna-base",
            isOrchestrator = true,
            cloudEnabled = true,
            cloudPowerState = "awake",
        )

        val normalized = BotTopology.normalizeVmTopology(listOf(parent, decodedSub, group))
        val topLevel = BotTopology.topLevelBots(normalized)
        assertEquals(listOf("cw-general", "grp-sec"), topLevel.map { it.id })
        assertEquals(listOf("subbot-1"), BotTopology.subBotsFor(normalized, "cw-general").map { it.id })
        assertEquals("cw-general", BotTopology.vmOwnerBotId(normalized, "subbot-1"))

        val normSub = normalized.first { it.id == "subbot-1" }
        assertTrue(normSub.cloudEnabled)
        assertEquals("awake", normSub.cloudPowerState)
        assertFalse(normSub.isOrchestrator)

        val normGroup = normalized.first { it.id == "grp-sec" }
        assertFalse(normGroup.cloudEnabled)
        assertEquals("none", normGroup.cloudPowerState)

        val raw = """
            <think>Plan parallel Sub-Bots without inventing findings.</think>
            Launching Sub-Bots on shared VM.
            [SPAWN_BOT: {"name": "ContratoAnalista", "role": "Audit", "instructions": "Inspect [ABI]"}]
            [ASK_BOT: {"to": "AuditorHistorico", "message": "Check audits"}]
            Waiting for real output.<think>Trailing thought
        """.trimIndent()
        val sanitized = AssistantTurnSanitizer.sanitize(raw, null)
        assertEquals("Launching Sub-Bots on shared VM.\n\nWaiting for real output.", sanitized.content)
        assertFalse(sanitized.content.contains("<think"))
        assertFalse(sanitized.content.contains("[SPAWN_BOT:"))
        assertTrue(sanitized.reasoningContent?.contains("Plan parallel Sub-Bots") == true)
        assertTrue(sanitized.reasoningContent?.contains("Trailing thought") == true)
    }

    @Test
    fun canvasArtifactParser_extractsCandlesDocumentsAndBuildsChangePrompt() {
        val raw = """
            Live NVDAe 15m tape:

            ```candles
            {
              "symbol": "NVDAe",
              "timeframe": "15m",
              "bid": 137.40,
              "ask": 142.60,
              "spread_pct": 3.71,
              "forecast_p10": 136.4,
              "forecast_p50": 140.9,
              "forecast_p90": 144.6,
              "candles": [
                {"t": "09:30", "o": 138.0, "h": 139.2, "l": 137.5, "c": 138.9, "v": 14200},
                {"time": "09:45", "open": 138.9, "high": 140.5, "low": 138.6, "close": 140.1}
              ]
            }
            ```

            ```canvas:Quoting Policy
            {
              "spread_pct": 3.71,
              "skew_bps": -12.5
            }
            ```
        """.trimIndent()

        val extracted = ai.eigna.bots.core.CanvasArtifactParser.extract(raw)
        assertEquals(1, extracted.candles.size)
        assertEquals(1, extracted.documents.size)
        assertFalse(extracted.displayText.contains("\"candles\""))
        assertTrue(extracted.displayText.contains("Live NVDAe 15m tape:"))

        val spec = extracted.candles.first()
        assertEquals("NVDAe", spec.symbol)
        assertEquals("15m", spec.timeframe)
        assertEquals(2, spec.candles.size)
        assertEquals(true, spec.isWithinSpreadGuard)
        assertTrue(spec.hasForecast)

        val prompt = ai.eigna.bots.core.CanvasArtifactParser.buildChangePrompt(
            artifact = ai.eigna.bots.core.CanvasArtifact.Candles(spec),
            selectedCandle = 0,
            selectedLine = null,
            showBidAsk = true,
            showSpreadGuard = true,
            showForecast = true,
            instruction = "Tighten spread to 1.8%",
        )
        assertTrue(prompt.contains("NVDAe (15m)"))
        assertTrue(prompt.contains("Focused candle #1 (09:30)"))
        assertTrue(prompt.contains("Tighten spread to 1.8%"))
        assertFalse(prompt.contains("--"))
    }

    @Test
    fun modelsHardwareTelemetry_deserializesWithAndWithoutVramUsed() {
        val raw = """
            {
              "object": "list",
              "data": [
                {
                  "id": "eigna-base",
                  "name": "Eigna Base",
                  "kind": "base",
                  "version": "v2.4",
                  "status": "ready",
                  "hardware": {
                    "gpu_name": "NVIDIA GB10 (DGX Spark)",
                    "machine_id": "eigna-node-spark-01",
                    "vram_used_gb": 15.3,
                    "vram_total_gb": 128.0,
                    "precision": "BF16",
                    "bits_per_weight": 16.0,
                    "quantization": "bf16"
                  }
                },
                {
                  "id": "eigna-coding-v1",
                  "name": "Eigna Coding Specialist",
                  "kind": "coding",
                  "version": "v3.1",
                  "status": "ready",
                  "hardware": {
                    "gpu_name": "NVIDIA L40S",
                    "machine_id": "eigna-pool-l40s",
                    "vram_used_gb": null,
                    "vram_total_gb": 48.0,
                    "precision": "Sub-Quant",
                    "bits_per_weight": 0.85,
                    "quantization": "sub-quant"
                  }
                }
              ]
            }
        """.trimIndent()

        val models = EignaApiClient.parseModelsJson(raw)
        assertEquals(2, models.size)

        val baseHw = models[0].hardware
        assertNotNull(baseHw)
        assertEquals("NVIDIA GB10 (DGX Spark)", baseHw!!.gpuName)
        assertEquals("eigna-node-spark-01", baseHw.machineId)
        assertEquals(15.3, baseHw.vramUsedGb!!, 0.001)
        assertEquals(128.0, baseHw.vramTotalGb, 0.001)
        assertEquals("BF16 · 16-bit", baseHw.precisionBadge)
        assertEquals("15.3 / 128 GB (12%)", baseHw.vramReadout)

        val codingHw = models[1].hardware
        assertNotNull(codingHw)
        assertEquals("NVIDIA L40S", codingHw!!.gpuName)
        assertEquals(null, codingHw.vramUsedGb)
        assertEquals(null, codingHw.vramUsageRatio)
        assertEquals("Sub-Quant · 0.85-bit", codingHw.precisionBadge)
        assertEquals("48 GB capacity", codingHw.vramReadout)
    }

    @Test
    fun mobileAuthHandoff_usesMobileReturnIdAndSupportsAllFourProviders() {
        val request = HandoffStartRequest(
            returnId = EignaApiClient.MOBILE_AUTH_RETURN_ID,
            codeChallenge = "android-pkce-challenge",
            provider = "microsoft",
            redirectUri = EignaApiClient.ANDROID_AUTH_REDIRECT_URI,
        )
        val encoded = EignaApiClient.EignaJson.encodeToString(request)
        assertTrue(encoded.contains("\"return_id\":\"mobile\""))
        assertTrue(encoded.contains("\"app_id\":\"corpo_web\""))
        assertTrue(encoded.contains("\"code_challenge_method\":\"S256\""))
        assertTrue(encoded.contains("\"provider\":\"microsoft\""))

        val defaultRequest = HandoffStartRequest(codeChallenge = "default-challenge")
        assertEquals("mobile", defaultRequest.returnId)

        val callback = EignaApiClient.parseAuthDeepLinkUrl("eigna://auth/callback?handoff_id=hnd_android_77")
        assertTrue(callback is AuthDeepLinkCallback.Handoff)
        assertEquals("hnd_android_77", (callback as AuthDeepLinkCallback.Handoff).handoffId)

        assertEquals(
            listOf("google", "apple", "microsoft", "github"),
            OAuthProvider.entries.map { it.id },
        )
        assertEquals(
            listOf(
                "Continue with Google",
                "Continue with Apple",
                "Continue with Microsoft",
                "Continue with GitHub",
            ),
            OAuthProvider.entries.map { it.buttonLabel },
        )
    }

    @Test
    fun parseSessionAccount_parsesOrgLogoUrlsAndDefaultsMissingToNull() {
        val raw = """
            {
              "session": {
                "org_id": "org_acme",
                "org_slug": "acme",
                "org_display_name": "Acme Corp",
                "org_logo_url": "https://cdn.eigna.ai/logos/acme.png",
                "user": { "id": "usr_1", "email": "alex@acme.example", "name": "Alex", "role": "owner" },
                "memberships": [
                  {
                    "org_id": "org_acme",
                    "org_slug": "acme",
                    "org_display_name": "Acme Corp",
                    "logo_url": "https://cdn.eigna.ai/logos/acme-mark.png",
                    "role": "owner"
                  },
                  {
                    "org_id": "org_eigna",
                    "org_slug": "eigna",
                    "org_display_name": "Eigna",
                    "role": "member"
                  }
                ]
              }
            }
        """.trimIndent()
        val account = EignaApiClient.parseSessionAccountJson(raw)
        assertEquals("https://cdn.eigna.ai/logos/acme-mark.png", account.activeOrgLogoUrl)
        assertEquals(2, account.memberships.size)
        assertEquals("https://cdn.eigna.ai/logos/acme-mark.png", account.memberships[0].orgLogoUrl)
        assertEquals(null, account.memberships[1].orgLogoUrl)
    }

    @Test
    fun chatLinkExtractor_extractsSafeWebLinksAndRejectsUnsafeSchemes() {
        val md = "See [docs](https://docs.eigna.ai/start), [GitHub](http://github.com/EignaLabs), " +
            "[bad](javascript:alert(1)), [data](data:text/html,hi), and duplicate [docs](https://docs.eigna.ai/start)."
        val links = ai.eigna.bots.ui.screens.ChatLinkExtractor.extractWebLinks(md)
        assertEquals(2, links.size)
        assertEquals("docs", links[0].label)
        assertEquals("https://docs.eigna.ai/start", links[0].url)
        assertEquals("GitHub", links[1].label)
        assertEquals("http://github.com/EignaLabs", links[1].url)
        assertEquals(null, ai.eigna.bots.ui.screens.ChatLinkExtractor.validateOpenableWebUrl("javascript:alert(1)"))
        assertEquals(null, ai.eigna.bots.ui.screens.ChatLinkExtractor.validateOpenableWebUrl("data:text/html,hi"))
        assertEquals(null, ai.eigna.bots.ui.screens.ChatLinkExtractor.validateOpenableWebUrl("https://example.com/with space"))
    }
}
